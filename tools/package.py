"""Make the download: python3 tools/package.py OUT_FOLDER LICENCES.txt"""

from pathlib import Path
import re
import sys
import zipfile

ROOT = Path(__file__).resolve().parent.parent
out = Path(sys.argv[1])
version = re.search(r'^version = "(.+)"$', (ROOT / "studio/Cargo.toml").read_text(), re.M)[1]
out.mkdir(parents=True, exist_ok=True)
top = f"Open-TRscreen-{version}-windows-x64"
built = ROOT / "target-win/x86_64-pc-windows-gnu/release"
files = {
    "trscreen.exe": (built / "trscreen.exe").read_bytes(),
    "trscreen-player.exe": (built / "trscreen-player.exe").read_bytes(),
    "install.ps1": (ROOT / "windows/install.ps1").read_bytes(),
    "Install Open TRscreen.cmd": (ROOT / "windows/Install Open TRscreen.cmd").read_bytes(),
    "LICENSE.txt": (ROOT / "LICENSE").read_bytes(),
    "THIRD-PARTY-LICENSES.txt": Path(sys.argv[2]).read_bytes(),
    "README.txt": f"""Open TRscreen {version}

1. Extract the whole ZIP first.
2. Double-click "Install Open TRscreen.cmd" and allow the change.
3. Start Open TRscreen from the Start menu.

Guide, and how to remove it: https://aiden0rchad.github.io/open-trscreen/
""".replace("\n", "\r\n").encode(),
}

path = out / f"{top}.zip"
with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as archive:
    for name, data in sorted(files.items()):
        if re.search(rb"/(?:Users|home)/(?!runner/)", data):
            sys.exit(f"{name} contains a path from a private computer")
        info = zipfile.ZipInfo(f"{top}/{name}", (2026, 1, 1, 0, 0, 0))
        info.compress_type = zipfile.ZIP_DEFLATED
        info.external_attr = 0o100644 << 16
        archive.writestr(info, data)
print(path)
