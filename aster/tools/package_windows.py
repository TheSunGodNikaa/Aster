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
              ("SecureCustomProperties", "OLDVERSION;NEWERVERSION"),
              ("ARPPRODUCTICON", "Aster.ico"), ("ARPNOMODIFY", "1"),
              ("ARPNOREPAIR", "1"))
        table("Icon", ("Aster.ico", m.Binary(str(ROOT / "assets/aster.ico"))))
        table("Directory", ("TARGETDIR", None, "SourceDir"),
              ("LocalAppDataFolder", "TARGETDIR", "."),
              ("Programs", "LocalAppDataFolder", "Programs"),
              ("AppDir", "Programs", "ASTER|ASTER Billing"),
              ("ProgramMenuFolder", "TARGETDIR", "."))
        table("Feature", ("Billing", None, "ASTER Billing", None, 1, 1, "AppDir", 0))
        table("Component", ("App", COMPONENT, "AppDir", 260, None, "InstalledVersion"))
        table("Registry", ("InstalledVersion", 1, r"Software\ASTER Billing\Setup", "Version", version, "App"))
        table("FeatureComponents", ("Billing", "App"))
        table("File", ("AsterExe", "App", "aster.exe", exe.stat().st_size, version + ".0", "1033", 512, 1))
        table("Shortcut", ("StartAster", "ProgramMenuFolder", "ASTER|ASTER Billing", "App",
                           "[#AsterExe]", None, "ASTER Billing", None, "Aster.ico", 0, 1, "AppDir"))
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
