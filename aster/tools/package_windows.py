"""Build the per-user x64 MSI with Windows' MSI engine and Python 3.10-3.12."""
import ctypes as ct
import hashlib
import json
import msilib as m
import re
import subprocess
import tempfile
import uuid
import zipfile
from msilib import schema, sequence
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
UPGRADE = "{08698A13-2988-4C00-9FE1-371CDEB4B613}"
COMPONENT = "{A31232FA-A1B8-433D-B15A-E2A508796014}"


def extract_cabinet(path, destination):
    api = ct.WinDLL("msi")
    db, view, record = ct.c_uint(), ct.c_uint(), ct.c_uint()

    def check(result):
        if result:
            raise ct.WinError(result)

    try:
        check(api.MsiOpenDatabaseW(str(path), None, ct.byref(db)))
        query = "SELECT `Data` FROM `_Streams` WHERE `Name`='payload.cab'"
        check(api.MsiDatabaseOpenViewW(db, query, ct.byref(view)))
        check(api.MsiViewExecute(view, 0))
        check(api.MsiViewFetch(view, ct.byref(record)))
        chunk = ct.create_string_buffer(65536)
        with destination.open("wb") as out:
            while True:
                size = ct.c_uint(len(chunk))
                check(api.MsiRecordReadStream(record, 1, chunk, ct.byref(size)))
                if size.value == 0:
                    break
                out.write(chunk.raw[:size.value])
    finally:
        for handle in (record, view, db):
            if handle.value:
                api.MsiCloseHandle(handle)


SETUP_KEY = r"Software\ASTER Billing\Setup"
SHORTCUTS = (
    ("Start", "ProgramMenuFolder", "STARTSHORTCUT", "{14940908-4FB9-46A0-975E-7B6D82ECDFFB}"),
    ("Desktop", "DesktopFolder", "DESKTOPSHORTCUT", "{87FE1D7F-9445-49AA-82A1-1B34BC004419}"),
)


def add_install_options(db):
    """Read per-user preferences before costing, including in passive upgrades."""
    def add(table, *rows):
        m.add_data(db, table, list(rows))

    add("Directory", ("DesktopFolder", "TARGETDIR", "."))
    add("Registry", ("SavedFolder", 1, SETUP_KEY, "InstallFolder", "[INSTALLDIR]", "App"))
    for label, folder, prop, guid in SHORTCUTS:
        component = label + "Link"
        key = label + "LinkKey"
        add("CheckBox", (prop, "1"))
        # A prefix distinguishes an unchecked box from a missing legacy setting.
        add("Registry", ("Saved" + label, 1, SETUP_KEY, label, "v[" + prop + "]", "App"),
            (key, 1, SETUP_KEY, component, "1", component))
        add("Component", (component, guid, folder, 260, prop + ' = "1"', key))
        add("FeatureComponents", ("Billing", component))
        add("Shortcut", (label + "Aster", folder, "ASTER|ASTER Billing", component,
                         "[#AsterExe]", None, "ASTER Billing", None, "Aster.ico", 0, 1, "INSTALLDIR"))

    for prop, name in [("PREVFOLDER", "InstallFolder"), ("PREVSTART", "Start"),
                       ("PREVDESKTOP", "Desktop")]:
        add("RegLocator", (prop, 1, SETUP_KEY, name, 18))  # 64-bit HKCU, raw string
        add("AppSearch", (prop, prop))

    # Do not reapply stored values after a user clears a box in full UI.
    for seq, (action, prop, value, condition) in enumerate([
        ("RecallFolder", "INSTALLDIR", "[PREVFOLDER]", "PREVFOLDER AND NOT INSTALLDIR"),
        ("RecallStart", "STARTSHORTCUT", "1", 'NOT PREVSTART OR PREVSTART = "v1"'),
        ("RecallDesktop", "DESKTOPSHORTCUT", "1", 'PREVDESKTOP = "v1"'),
    ], 410):
        add("CustomAction", (action, 51, prop, value))
        for table in ("InstallUISequence", "InstallExecuteSequence"):
            add(table, (action, "NOT OPTIONSSET AND (" + condition + ")", seq))

    add("UIText", ("VolumeCostVolume", "Drive"), ("VolumeCostSize", "Capacity"),
        ("VolumeCostAvailable", "Available"), ("VolumeCostRequired", "Required"),
        ("VolumeCostDifference", "Remaining"), ("Bytes", "bytes"), ("KB", "KB"),
        ("MB", "MB"), ("GB", "GB"))


def add_setup_ui(db):
    """Full UI only. Basic/passive installs are handled by Windows Installer."""
    def rows(table, *values):
        m.add_data(db, table, list(values))

    rows("TextStyle", ("Body", "Segoe UI", 9, None, 0),
         ("Heading", "Segoe UI", 15, 0x57391C, 1))
    rows("Property", ("DefaultUIFont", "Body"))
    rows("InstallUISequence",
         ("Welcome", "NOT Installed AND NOT REMOVE AND UILevel = 5", 1210),
         ("Progress", "UILevel = 5", 1250),
         ("ExitDialog", "NOT Installed AND NOT REMOVE AND UILevel = 5", -1),
         ("UserExit", "UILevel = 5", -2), ("FatalError", "UILevel = 5", -3))
    # Installed executable, asynchronous, no wait. Invoked only by Finish.
    rows("CustomAction", ("LaunchAster", 18 | 64 | 128, "AsterExe", None))
    rows("CheckBox", ("LAUNCHASTER", "1"))

    def page(name, title, body, first, default, cancel, flags=3):
        d = m.Dialog(db, name, 50, 50, 390, 235, flags,
                     "ASTER Billing Setup", first, default, cancel)
        d.text("Title", 20, 17, 350, 27, 3, "{\\Heading}" + title)
        d.line("Top", 20, 51, 350, 1)
        d.text("Message", 20, 65, 350, 43, 3, body)
        d.line("Bottom", 0, 191, 390, 1)
        return d

    def button(d, name, x, caption, following, event, argument):
        b = d.pushbutton(name, x, 202, 70, 21, 3, caption, following)
        b.event(event, argument, "1", 1)
        return b

    def cancel(d, following):
        button(d, "Cancel", 300, "Cancel", following, "SpawnDialog", "ConfirmCancel")

    welcome = page("Welcome", "Welcome to ASTER Billing",
                   "Setup will install version [ProductVersion] for your Windows account. "
                   "Save your work and close ASTER before continuing.",
                   "Next", "Next", "Cancel")
    button(welcome, "Next", 222, "&Next >", "Cancel", "NewDialog", "Options")
    cancel(welcome, "Next")

    options = m.Dialog(db, "Options", 50, 50, 390, 308, 3,
                       "ASTER Billing Setup", "Path", "Next", "Cancel")
    options.text("Title", 20, 15, 350, 26, 3, "{\\Heading}Installation options")
    options.line("Top", 20, 45, 350, 1)
    options.text("Label", 20, 54, 350, 16, 3, "Application folder for this Windows account")
    options.control("Path", "PathEdit", 20, 72, 270, 19, 3, "INSTALLDIR", None, "Browse", None)
    browse = options.pushbutton("Browse", 300, 71, 70, 21, 3, "&Browse...", "Desktop")
    browse.event("[PREBROWSE]", "[INSTALLDIR]", "1", 1)
    browse.event("SpawnDialog", "ChooseFolder", "1", 2)
    options.checkbox("Desktop", 20, 103, 163, 18, 3, "DESKTOPSHORTCUT",
                     "&Desktop shortcut", "Start")
    options.checkbox("Start", 195, 103, 175, 18, 3, "STARTSHORTCUT",
                     "&Start menu shortcut", "Defaults")
    options.text("Hint", 20, 133, 350, 18, 3, "Shop records and backups stay in their existing location.")
    options.control("Space", "VolumeCostList", 20, 155, 350, 66, 3 | 0x20000,
                    None, "{50}{65}{72}{72}{72}", "Back", None)
    reset = options.pushbutton("Defaults", 20, 231, 110, 21, 3, "&Restore defaults", "Space")
    reset.event("[INSTALLDIR]", "[LocalAppDataFolder]Programs\\ASTER Billing", "1", 1)
    reset.event("SetTargetPath", "INSTALLDIR", "1", 2)
    reset.event("[DESKTOPSHORTCUT]", "{}", "1", 3)
    reset.event("[STARTSHORTCUT]", "1", "1", 4)
    options.line("Bottom", 0, 264, 390, 1)
    options.pushbutton("Back", 144, 275, 70, 21, 3, "< &Back", "Next").event("NewDialog", "Welcome")
    advance = options.pushbutton("Next", 222, 275, 70, 21, 3, "&Next >", "Cancel")
    advance.event("SetTargetPath", "INSTALLDIR", "1", 1)
    advance.event("[OPTIONSSET]", "1", "1", 2)
    advance.event("NewDialog", "Confirm", "1", 3)
    options.pushbutton("Cancel", 300, 275, 70, 21, 3, "Cancel", "Path").event(
        "SpawnDialog", "ConfirmCancel")

    picker = m.Dialog(db, "ChooseFolder", 50, 50, 340, 268, 3,
                      "Choose application folder", "Folders", "Select", "Cancel")
    picker.control("Drive", "DirectoryCombo", 14, 12, 225, 85, 3 | 0x20000,
                   "INSTALLDIR", None, "Up", None)
    picker.pushbutton("Up", 246, 11, 80, 20, 3, "&Up one level", "Folders").event("DirectoryListUp", "0")
    picker.control("Folders", "DirectoryList", 14, 39, 312, 142, 3,
                   "INSTALLDIR", None, "Path", None)
    picker.control("Path", "PathEdit", 14, 189, 312, 19, 3,
                   "INSTALLDIR", None, "New", None)
    picker.pushbutton("New", 14, 226, 84, 21, 3, "&New folder", "Select").event("DirectoryListNew", "0")
    select = picker.pushbutton("Select", 178, 226, 70, 21, 3, "&Select", "Cancel")
    select.event("SetTargetPath", "INSTALLDIR", "1", 1)
    select.event("EndDialog", "Return", "1", 2)
    dismiss = picker.pushbutton("Cancel", 256, 226, 70, 21, 3, "Cancel", "Drive")
    dismiss.event("[INSTALLDIR]", "[PREBROWSE]", "1", 1)
    dismiss.event("SetTargetPath", "INSTALLDIR", "1", 2)
    dismiss.event("EndDialog", "Return", "1", 3)

    confirm = page("Confirm", "Ready to install",
                   "Install ASTER Billing [ProductVersion] in the folder below. "
                   "Your shop data stays in its existing location.",
                   "Install", "Install", "Cancel")
    confirm.text("Folder", 20, 114, 350, 36, 3, "[INSTALLDIR]")
    button(confirm, "Back", 144, "< &Back", "Install", "NewDialog", "Options")
    button(confirm, "Install", 222, "&Install", "Cancel", "EndDialog", "Return")
    cancel(confirm, "Back")

    # Modeless so ExecuteAction can run while MSI sends progress messages.
    progress = page("Progress", "Updating ASTER Billing",
                    "Please wait while Windows Installer applies your changes.",
                    "Cancel", None, "Cancel", flags=1)
    progress.control("Bar", "ProgressBar", 20, 114, 350, 13, 3, None, None,
                     None, None).mapping("SetProgress", "Progress")
    progress.text("Status", 20, 139, 350, 34, 3, "Preparing files...").mapping(
        "ActionText", "Text")
    cancel(progress, "Cancel")

    prompt = m.Dialog(db, "ConfirmCancel", 50, 50, 278, 102, 3,
                      "Cancel setup?", "Resume", "Resume", "Resume")
    prompt.text("Message", 14, 13, 250, 36, 3,
                "Stop setup? Windows Installer will undo any unfinished changes.")
    prompt.pushbutton("Resume", 76, 66, 89, 22, 3, "&Continue setup", "Stop").event(
        "EndDialog", "Return")
    prompt.pushbutton("Stop", 172, 66, 89, 22, 3, "Cancel &setup", "Resume").event(
        "EndDialog", "Exit")

    done = page("ExitDialog", "ASTER Billing is installed",
                "Version [ProductVersion] is ready. Choose Finish to close setup.",
                "Finish", "Finish", "Finish")
    done.checkbox("Launch", 20, 115, 290, 18, 3, "LAUNCHASTER", "&Launch ASTER", "Finish")
    finish = done.pushbutton("Finish", 300, 202, 70, 21, 3, "&Finish", "Launch")
    finish.event("DoAction", "LaunchAster", "LAUNCHASTER AND NOT REMOVE", 1)
    finish.event("EndDialog", "Return", "1", 2)

    for name, title, message in [
        ("UserExit", "Setup cancelled", "Setup stopped before it finished. Run setup again to try again."),
        ("FatalError", "Setup could not finish",
         "Close ASTER and retry. If the error continues, keep the Windows Installer error details for support."),
    ]:
        d = page(name, title, message, "Close", "Close", "Close")
        button(d, "Close", 300, "&Close", "Close", "EndDialog", "Return")


def package(exe, version, output):
    """Build in isolation. Publish only after unpacking and comparing the payload."""
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise ValueError("Set a three-part Cargo release version")
    product = "{" + str(uuid.uuid5(uuid.UUID(UPGRADE), version)).upper() + "}"
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as temp:
        work = Path(temp)
        path = work / "setup.msi"
        db = m.init_database(str(path), schema, "ASTER Billing", product, version, "Aditya Ramachandran")
        summary = db.GetSummaryInformation(4)
        summary.SetProperty(m.PID_TEMPLATE, "x64;1033")
        summary.SetProperty(m.PID_PAGECOUNT, 500)
        summary.SetProperty(m.PID_WORDCOUNT, 10)  # Compressed, no elevated privileges.
        summary.Persist()
        del summary

        def table(name, *rows):
            m.add_data(db, name, list(rows))

        table("Property", ("UpgradeCode", UPGRADE), ("INSTALLLEVEL", "1"),
              ("SecureCustomProperties", "OLDVERSION;NEWERVERSION;INSTALLDIR;OPTIONSSET;STARTSHORTCUT;DESKTOPSHORTCUT"),
              ("ARPPRODUCTICON", "Aster.ico"), ("ARPNOMODIFY", "1"),
              ("ARPNOREPAIR", "1"))
        table("Icon", ("Aster.ico", m.Binary(str(ROOT / "assets/aster.ico"))))
        table("Directory", ("TARGETDIR", None, "SourceDir"),
              ("LocalAppDataFolder", "TARGETDIR", "."),
              ("Programs", "LocalAppDataFolder", "Programs"),
              ("INSTALLDIR", "Programs", "ASTER|ASTER Billing"),
              ("ProgramMenuFolder", "TARGETDIR", "."))
        table("Feature", ("Billing", None, "ASTER Billing", None, 1, 1, "INSTALLDIR", 0))
        table("Component", ("App", COMPONENT, "INSTALLDIR", 260, None, "InstalledVersion"))
        table("Registry", ("InstalledVersion", 1, r"Software\ASTER Billing\Setup", "Version", version, "App"))
        table("FeatureComponents", ("Billing", "App"))
        table("File", ("AsterExe", "App", "aster.exe", exe.stat().st_size, version + ".0", "1033", 512, 1))
        add_install_options(db)
        table("Upgrade", (UPGRADE, None, version, None, 1, None, "OLDVERSION"),
              (UPGRADE, version, None, None, 2, None, "NEWERVERSION"))
        table("LaunchCondition", ("Installed OR NOT NEWERVERSION", "A newer version of ASTER is already installed."),
              ("Installed OR (VersionNT64 AND NOT ALLUSERS)", "Install ASTER for the current user on 64-bit Windows."))
        # Detect newer versions before LaunchConditions. Remove the old program
        # inside the installation transaction to allow Windows Installer rollback.
        for name, source in [("InstallExecuteSequence", sequence.InstallExecuteSequence),
                             ("InstallUISequence", sequence.InstallUISequence)]:
            rows = [(action, condition, {"FindRelatedProducts": 50, "RemoveExistingProducts": 1510}.get(action, number))
                    for action, condition, number in source if number > 0]
            m.add_data(db, name, rows)
        add_setup_ui(db)
        cabinet = work / "payload.cab"
        m.FCICreate(str(cabinet), [(str(exe), "AsterExe")])
        table("Media", (1, 1, None, "#payload.cab", None, None))
        m.add_stream(db, "payload.cab", str(cabinet))
        db.Commit()
        db.Close()
        # Read back the embedded stream from the final MSI, not the loose cabinet.
        extract_cabinet(path, cabinet)
        work = work / "unpacked"
        work.mkdir()
        subprocess.run(["expand.exe", "-R", str(cabinet), str(work)], check=True)
        print(list(work.iterdir()), cabinet.stat().st_size,cabinet.read_bytes()[:8])
        if (work / "AsterExe").read_bytes() != exe.read_bytes():
            raise RuntimeError("Installer payload verification failed")
        path.replace(output)
    print(output, hashlib.sha256(output.read_bytes()).hexdigest())


if __name__ == "__main__":
    with zipfile.ZipFile(ROOT / "docs/third-party.zip") as archive:
        if archive.testzip() or not json.loads(archive.read("index.json")):
            raise ValueError("Regenerate the notices with python tools/notices.py")
    subprocess.run(["cargo", "build", "--release", "--locked", "--offline"], cwd=ROOT, check=True)
    binary = ROOT / "target/release/aster.exe"
    version = re.search(r'^version = "([^"]+)"', (ROOT / "Cargo.toml").read_text(), re.M)[1]
    package(binary, version, ROOT / "target/installer" / f"ASTER-{version}-x64.msi")
