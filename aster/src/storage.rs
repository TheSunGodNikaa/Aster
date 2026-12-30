use std::path::PathBuf;

pub(crate) fn test_shop() -> bool {
    static TEST: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TEST.get_or_init(|| std::env::args_os().skip(1).any(|a| a == "--test-shop"))
}

pub(crate) fn folder() -> &'static str {
    if test_shop() { "Aster-Test" } else { "Aster" }
}

pub(crate) fn title(text: &str) -> String {
    if test_shop() {
        format!("[TEST SHOP] {text}")
    } else {
        text.into()
    }
}

/// User documents must survive an upgrade, a change of working directory or uninstall.
static WORKSPACE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

pub(crate) fn select_workspace(path: &std::path::Path) -> Result<(), String> {
    WORKSPACE
        .set(path.to_owned())
        .map_err(|_| "Restart ASTER to change accounts.".to_owned())
}

pub(crate) fn isolated() -> bool {
    WORKSPACE.get().is_some()
}

pub(crate) fn documents() -> Result<PathBuf, String> {
    Ok(root()?.join("documents"))
}

pub(crate) fn root() -> Result<PathBuf, String> {
    if let Some(dir) = WORKSPACE.get() {
        return Ok(dir.clone());
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("Windows Local AppData is unavailable.")?;
    Ok(base.join(crate::storage::folder()))
}
