//! Only the public binary repository is contacted. Never send account or shop data.
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const API: &str = "https://api.github.com/repos/TheSunGodNikaa/Aster-Releases/releases/latest";
const RELEASES: &str = "https://github.com/TheSunGodNikaa/Aster-Releases/releases";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
type Result<T> = std::result::Result<T, String>;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    body: Option<String>,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
    state: String,
}
#[derive(Clone, Debug)]
struct Update {
    version: String,
    notes: String,
    size: u64,
    hash: String,
}
impl Update {
    fn name(&self) -> String {
        format!("ASTER-{}-x64.msi", self.version)
    }
    fn url(&self) -> String {
        format!("{RELEASES}/download/v{}/{}", self.version, self.name())
    }
}
fn version(s: &str) -> Result<[u32; 3]> {
    let mut parts = s.split('.');
    let mut nums = [0; 3];
    for n in &mut nums {
        let part = parts.next().ok_or("Missing version component.")?;
        *n = part.parse().map_err(|_| "Invalid version number.")?;
        if part != n.to_string() {
            return Err("Expected a stable three-part version.".into());
        }
    }
    if parts.next().is_some() {
        return Err("Invalid release version.".into());
    }
    Ok(nums)
}
fn parse(data: &[u8]) -> Result<Option<Update>> {
    let release: Release =
        serde_json::from_slice(data).map_err(|_| "Unexpected GitHub response.")?;
    if release.draft || release.prerelease {
        return Err("Expected a published stable release.".into());
    }
    let tag = release
        .tag_name
        .strip_prefix('v')
        .ok_or("Expected a tag like v0.2.0.")?;
    if version(tag)? <= version(CURRENT)? {
        return Ok(None);
    }
    let name = format!("ASTER-{tag}-x64.msi");
    let mut assets = release.assets.into_iter().filter(|a| a.name == name);
    let asset = assets
        .next()
        .ok_or("The release has no Windows x64 installer yet.")?;
    if assets.next().is_some()
        || asset.state != "uploaded"
        || !(1..=512 * 1024 * 1024).contains(&asset.size)
    {
        return Err("Unexpected Windows installer details.".into());
    }
    let hash = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("No valid SHA-256 digest. Download blocked.")?;
    Ok(Some(Update {
        version: tag.into(),
        size: asset.size,
        hash: hash.to_ascii_lowercase(),
        notes: release
            .body
            .unwrap_or_default()
            .chars()
            .take(6000)
            .collect(),
    }))
}

fn system(program: &str) -> Command {
    let mut cmd = Command::new(
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()))
            .join("System32")
            .join(program),
    );
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.stdin(Stdio::null()).stderr(Stdio::null());
    cmd
}
fn shell() -> Command {
    let mut ps = system(r"WindowsPowerShell\v1.0\powershell.exe");
    ps.args(["-NoProfile", "-NonInteractive", "-Command"]);
    ps
}
fn curl() -> Command {
    let mut cmd = system("curl.exe");
    cmd.args([
        "-q",
        "--silent",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--connect-timeout",
        "8",
        "--user-agent",
        concat!("ASTER-Billing/", env!("CARGO_PKG_VERSION")),
    ]);
    cmd
}

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Checking,
    Unavailable,
    Current,
    Available(Update),
    Downloading(Update, u64),
    Ready(Update, PathBuf),
    Failed(String),
}
enum Event {
    Progress(u64),
    Done(Result<State>),
}
#[derive(Default)]
pub(crate) struct Updater {
    state: State,
    rx: Option<Receiver<Event>>,
    cancel: Arc<AtomicBool>,
    confirm: bool,
}
impl Drop for Updater {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
fn check() -> Result<State> {
    if crate::storage::test_shop() {
        return Err("Updates are disabled in the test shop.".into());
    }
    let output = curl()
        .args([
            "--max-time",
            "18",
            "--max-filesize",
            "1048576",
            "--write-out",
            "%{http_code}",
            API,
        ])
        .output()
        .map_err(|_| "Windows curl is unavailable.")?;
    if !output.status.success() || output.stdout.len() < 3 {
        return Err("Could not reach GitHub. Check your connection and try again.".into());
    }
    response(&output.stdout)
}
fn response(bytes: &[u8]) -> Result<State> {
    let (data, code) = bytes.split_at(bytes.len().saturating_sub(3));
    match code {
        b"200" => Ok(parse(data)?.map(State::Available).unwrap_or(State::Current)),
        b"404" => Ok(State::Unavailable),
        b"403" | b"429" => Err("GitHub limited update requests. Try later.".into()),
        _ => Err("GitHub could not check for updates. Try later.".into()),
    }
}

fn verify(path: &Path, update: &Update) -> Result<()> {
    if path.metadata().map_err(|e| e.to_string())?.len() != update.size {
        return Err("Incomplete download.".into());
    }
    let result=shell().env("ASTER_MSI",path)
        .arg(r#"$ErrorActionPreference='Stop'
$file=[IO.File]::OpenRead($env:ASTER_MSI)
try {
    [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($file)).Replace('-','')
} finally {$file.Dispose()}"#)
        .output().map_err(|e|e.to_string())?;
    if !result.status.success()
        || !String::from_utf8_lossy(&result.stdout)
            .trim()
            .eq_ignore_ascii_case(&update.hash)
    {
        return Err("SHA-256 verification failed. Installation blocked.".into());
    }
    Ok(())
}
fn download(update: Update, tx: Sender<Event>, cancel: Arc<AtomicBool>) -> Result<State> {
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("Missing Local AppData.")?
        .join("Aster/updates");
    let mut command = curl();
    command.arg(update.url());
    transfer(update, tx, cancel, dir, command)
}
fn transfer(
    update: Update,
    tx: Sender<Event>,
    cancel: Arc<AtomicBool>,
    dir: PathBuf,
    mut command: Command,
) -> Result<State> {
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let part = dir.join(format!("{stamp}.part"));
    let dest = dir.join(update.name());
    let result = (|| {
        if cancel.load(Ordering::Relaxed) {
            return Ok(State::Available(update));
        }
        let mut child = command
            .args([
                "--fail",
                "--location",
                "--max-redirs",
                "4",
                "--max-time",
                "600",
                "--speed-limit",
                "1024",
                "--speed-time",
                "30",
                "--max-filesize",
                &update.size.to_string(),
                "--output",
            ])
            .arg(&part)
            .stdout(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        loop {
            if cancel.load(Ordering::Relaxed)
                || tx
                    .send(Event::Progress(
                        part.metadata().map(|m| m.len()).unwrap_or(0),
                    ))
                    .is_err()
            {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(State::Available(update));
            }
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                if !status.success() {
                    return Err(
                        "Installer download failed. Check the connection and available disk space."
                            .into(),
                    );
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        verify(&part, &update)?;
        if cancel.load(Ordering::Relaxed) {
            return Ok(State::Available(update));
        }
        fs::rename(&part, &dest).map_err(|e| e.to_string())?;
        Ok(State::Ready(update, dest))
    })();
    let _ = fs::remove_file(part);
    result
}

// Keep the verified file locked against changes until Windows Installer exits.
// No release text is interpreted as code. Wait for this ASTER process to close.
fn handoff(path: &Path, update: &Update) -> Result<()> {
    shell().env("ASTER_MSI",path).env("ASTER_DIGEST",&update.hash).env("ASTER_PARENT",std::process::id().to_string())
        .arg(r#"
$ErrorActionPreference='Stop'
try {
    $file=[IO.File]::OpenRead($env:ASTER_MSI)
    $hash=[BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($file)).Replace('-','')
    if ($hash -ne $env:ASTER_DIGEST) {throw 'Installer verification failed.'}
    $app=$null
    try {$app=[Diagnostics.Process]::GetProcessById([int]$env:ASTER_PARENT)} catch [ArgumentException] {}
    if ($app -and !$app.WaitForExit(60000)) {throw 'Close ASTER and try again.'}
    $guard=[IO.File]::Open("$env:LOCALAPPDATA\Aster\.aster.lock",[IO.FileMode]::Open,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    $setup=[Diagnostics.Process]::Start("$env:SystemRoot\System32\msiexec.exe",('/i "'+$env:ASTER_MSI+'" /passive /norestart'))
    $setup.WaitForExit()
    if ($setup.ExitCode -notin 0,3010,1641,1602) {throw "Windows Installer returned $($setup.ExitCode)."}
} catch {
    Add-Type -AssemblyName PresentationFramework
    [System.Windows.MessageBox]::Show($_.Exception.Message,'ASTER update')
} finally {if ($guard) {$guard.Dispose()}; if ($file) {$file.Dispose()}}
"#).stdout(Stdio::null()).spawn().map_err(|e|e.to_string())?;
    Ok(())
}

impl Updater {
    fn start(
        &mut self,
        state: State,
        job: impl FnOnce(Sender<Event>, Arc<AtomicBool>) -> Result<State> + Send + 'static,
    ) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.state = state;
        self.confirm = false;
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        std::thread::spawn(move || {
            let result = job(tx.clone(), cancel);
            let _ = tx.send(Event::Done(result));
        });
    }
    pub(crate) fn check(&mut self) {
        if !self.has_update() {
            self.start(State::Checking, |_, _| check());
        }
    }
    pub(crate) fn has_update(&self) -> bool {
        matches!(
            self.state,
            State::Available(_) | State::Downloading(..) | State::Ready(..)
        )
    }
    pub(crate) fn tick(&mut self, ctx: &eframe::egui::Context) {
        if cfg!(windows) && !cfg!(test) && matches!(self.state, State::Idle) {
            self.check();
        }
        if let Some(rx) = &self.rx {
            ctx.request_repaint_after(Duration::from_millis(150));
            loop {
                match rx.try_recv() {
                    Ok(Event::Progress(n)) => {
                        if let State::Downloading(_, done) = &mut self.state {
                            *done = n;
                        }
                    }
                    Ok(Event::Done(r)) => {
                        self.state = r.unwrap_or_else(State::Failed);
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => return,
                    Err(_) => {
                        self.state = State::Failed("Update task stopped. Try again.".into());
                        break;
                    }
                }
            }
            self.rx = None;
        }
    }
}

impl Updater {
    pub(crate) fn dismiss(&mut self) {
        self.confirm = false;
    }
    pub(crate) fn ui(&mut self, ui: &mut eframe::egui::Ui, exporting: bool) {
        use crate::{
            theme::{self, color as c},
            widgets,
        };
        use eframe::egui::{self, RichText};
        ui.horizontal(|ui| {
            ui.label(RichText::new("Windows updates").font(theme::heading(18.)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                theme::muted_ui(ui, &format!("Installed v{CURRENT}"))
            });
        });
        ui.add_space(6.);
        match &self.state {
            State::Idle => {
                ui.label("Check GitHub for stable releases.");
            }
            State::Checking => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Checking GitHub for updates…");
                });
                return;
            }
            State::Current => {
                ui.label("You have the latest available version.");
            }
            State::Unavailable => {
                ui.label("No public release found. The repository may be empty or unavailable.");
            }
            State::Failed(message) => {
                ui.colored_label(c::ERROR, message);
            }
            State::Downloading(update, bytes) => {
                let ratio = *bytes as f32 / update.size as f32;
                ui.label(format!(
                    "Downloading v{}   ·   {:.1} / {:.1} MB",
                    update.version,
                    *bytes as f64 / 1e6,
                    update.size as f64 / 1e6
                ));
                ui.add(
                    egui::ProgressBar::new(ratio.min(1.))
                        .animate(true)
                        .show_percentage(),
                );
                if ratio >= 1. {
                    ui.label("Verifying SHA-256…");
                }
                if ui.button("Cancel download").clicked() {
                    self.cancel.store(true, Ordering::Relaxed);
                }
                return;
            }
            State::Available(update) => {
                ui.label(
                    RichText::new(format!("Version {} available", update.version))
                        .color(c::PRIMARY)
                        .strong(),
                );
                egui::ScrollArea::vertical()
                    .id_salt("update_notes")
                    .max_height(85.)
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(if update.notes.is_empty() {
                                "No release notes."
                            } else {
                                &update.notes
                            })
                            .wrap()
                            .selectable(true),
                        );
                    });
                let label = format!("Download  ·  {:.1} MB", update.size as f64 / 1e6);
                if widgets::button_primary(ui, &label).clicked() {
                    let update = update.clone();
                    self.start(State::Downloading(update.clone(), 0), move |tx, cancel| {
                        download(update, tx, cancel)
                    });
                    return;
                }
            }
            State::Ready(update, path) => {
                ui.label(format!(
                    "Version {} downloaded. SHA-256 verified.",
                    update.version
                ));
                if exporting {
                    ui.label("Finish the pending invoice export first.");
                    self.confirm = false;
                    return;
                }
                if self.confirm {
                    ui.label("Unsaved drafts will be lost. Save your work and back up your data before closing ASTER.");
                    if widgets::button_warning(ui, "Close ASTER and run installer").clicked() {
                        match handoff(path, update) {
                            Ok(()) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                            Err(e) => self.state = State::Failed(e),
                        }
                        self.confirm = false;
                        return;
                    }
                    if ui.button("Cancel").clicked() {
                        self.confirm = false;
                    }
                } else if widgets::button_primary(ui, "Install update…").clicked() {
                    self.confirm = true;
                }
                return;
            }
        }
        if ui.link("Check again").clicked() {
            self.start(State::Checking, |_, _| check());
        }
        ui.hyperlink_to("View releases on GitHub", RELEASES);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> serde_json::Value {
        serde_json::json!({
            "tag_name":"v2.10.0","draft":false,"prerelease":false,"body":"Fixes",
            "assets":[{"name":"ASTER-2.10.0-x64.msi","size":3,"state":"uploaded",
                "digest":"sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"}]
        })
    }
    fn read(v: &serde_json::Value) -> Result<Option<Update>> {
        parse(v.to_string().as_bytes())
    }
    #[test]
    fn stable_only() {
        assert!(version("2.10.0").unwrap() > version("2.9.0").unwrap());
        let mut v = fixture();
        assert_eq!(
            read(&v).unwrap().unwrap().url(),
            "https://github.com/TheSunGodNikaa/Aster-Releases/releases/download/v2.10.0/ASTER-2.10.0-x64.msi"
        );
        v["tag_name"] = format!("v{CURRENT}").into();
        assert!(read(&v).unwrap().is_none());
        for bad in ["v1.2.3-rc", "v01.2.3", "v3.0.0/../test", "v1.0", "latest"] {
            v["tag_name"] = bad.into();
            assert!(read(&v).is_err());
        }
        for key in ["draft", "prerelease"] {
            let mut v = fixture();
            v[key] = true.into();
            assert!(read(&v).is_err());
        }
        for key in ["name", "digest", "state"] {
            let mut v = fixture();
            v["assets"][0][key] = "unexpected".into();
            assert!(read(&v).is_err());
        }
    }
    #[cfg(windows)]
    #[test]
    fn checks_real_file_digest() {
        let u = read(&fixture()).unwrap().unwrap();
        let path =
            std::env::temp_dir().join(format!("aster hash check {}.part", std::process::id()));
        fs::write(&path, b"abc").unwrap();
        verify(&path, &u).unwrap();
        fs::write(&path, b"abd").unwrap();
        assert!(verify(&path, &u).is_err());
        fs::write(&path, b"ab").unwrap();
        assert!(verify(&path, &u).is_err());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn api_states() {
        assert!(matches!(response(b"{}404"), Ok(State::Unavailable)));
        assert!(response(b"{}403").is_err());
        assert!(response(b"invalid200").is_err());
        assert!(matches!(
            response(format!("{}200", fixture()).as_bytes()),
            Ok(State::Available(_))
        ));
    }
    #[cfg(windows)]
    #[test]
    fn cancel_does_not_publish() {
        let dir = std::env::temp_dir().join(format!("aster-cancel-{}", std::process::id()));
        let (tx, _rx) = mpsc::channel();
        let u = read(&fixture()).unwrap().unwrap();
        let state = transfer(u, tx, Arc::new(AtomicBool::new(true)), dir.clone(), curl()).unwrap();
        assert!(matches!(state, State::Available(_)));
        std::fs::remove_dir(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn offline_transfer_checks_before_publishing() {
        let dir = std::env::temp_dir().join(format!("aster-local-transfer-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let source = dir.join("sample");
        let u = read(&fixture()).unwrap().unwrap();
        let dest = dir.join(u.name());
        let run = || {
            let mut command = system("curl.exe");
            command
                .args(["-q", "--globoff", "--proto", "=file"])
                .arg(format!(
                    "file:///{}",
                    source
                        .to_string_lossy()
                        .replace('\\', "/")
                        .replace('%', "%25")
                        .replace('#', "%23")
                        .replace(' ', "%20")
                ));
            let (tx, rx) = mpsc::channel();
            let result = transfer(
                u.clone(),
                tx,
                Arc::new(AtomicBool::new(false)),
                dir.clone(),
                command,
            );
            assert!(rx.try_iter().any(|e| matches!(e, Event::Progress(_))));
            result
        };
        fs::write(&source, b"abc").unwrap();
        assert!(matches!(run().unwrap(), State::Ready(..)));
        fs::write(&source, b"bad").unwrap();
        assert!(run().is_err());
        assert_eq!(fs::read(&dest).unwrap(), b"abc");
        fs::remove_file(source).unwrap();
        fs::remove_file(dest).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
