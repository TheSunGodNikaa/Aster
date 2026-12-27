"""Rebuild the Windows About catalogue from installed, locked Cargo packages."""
from pathlib import Path
import json
import os
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parents[1]
registry = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/src"
target = next(line.split(": ", 1)[1] for line in subprocess.check_output(
    ["rustc", "-vV"], text=True).splitlines() if line.startswith("host: "))
if "windows" not in target:
    raise SystemExit("Generate notices on the Windows build host.")
tree = subprocess.check_output([
    "cargo", "tree", "--locked", "--offline", "--target", target,
    "--edges", "normal", "--prefix", "none", "--format", "{p}|{l}"
], cwd=ROOT, text=True)
rows = sorted({line.removesuffix(" (*)") for line in tree.splitlines()[1:]})
notices = {}
for row in rows:
    package, licence = row.split("|", 1)
    package = package.removesuffix(" (proc-macro)")
    name, version = package.split(" v")
    folders = list(registry.glob("index.crates.io-*/" + name + "-" + version))
    if not folders: raise SystemExit(f"Missing {package}")
    folder, = folders
    files = sorted(p for p in folder.iterdir() if p.is_file() and
                   p.name.upper().startswith(("LICENCE", "LICENSE", "COPYING", "NOTICE", "COPYRIGHT")))
    notices[package] = (licence or "See package notices", "\n\n".join(
        p.name + "\n" + p.read_text(encoding="utf-8", errors="replace") for p in files))
# Include the names, copyright and licence records from the five embedded fonts.
from fontTools.ttLib import TTFont
for path in sorted((ROOT / "assets/fonts").glob("*.ttf")):
    if "[" in path.name:
        continue
    with TTFont(path) as font:
        names = font["name"]
        notices[names.getDebugName(1)] = ("Font licence", "\n\n".join(
            names.getDebugName(i) or "" for i in (0, 13, 14)).strip())
with zipfile.ZipFile(ROOT / "docs/third-party.zip", "w") as archive:
    def write(name, data):
        archive.writestr(zipfile.ZipInfo(name), data, compress_type=zipfile.ZIP_DEFLATED)
    write("index.json", json.dumps([(k, v[0]) for k, v in notices.items()]))
    for name, (_, body) in notices.items():
        write(name + ".txt", body)
print(target, len(notices), "entries. Metadata only:", [k for k,v in notices.items() if not v[1]])
