"""Check that every file has the same version: python3 tools/check_version.py [vX.Y.Z]"""

from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent.parent
PLACES = {f"{part}/Cargo.toml": r'^version = "(.+)"$' for part in ("core", "player", "studio")}
found = {name: re.search(pattern, (ROOT / name).read_text(), re.M)[1] for name, pattern in PLACES.items()}
wanted = sys.argv[1].removeprefix("v") if len(sys.argv) > 1 else found["studio/Cargo.toml"]
wrong = [f"{name} has {version}, not {wanted}" for name, version in found.items() if version != wanted]
if not (ROOT / f"docs/releases/v{wanted}.md").exists():
    wrong.append(f"docs/releases/v{wanted}.md is missing")
for name in ("README.md", "docs/getting-started.md"):
    for version in set(re.findall(r"TRscreen-(\d+\.\d+\.\d+)", (ROOT / name).read_text())):
        if version != wanted:
            wrong.append(f"{name} mentions {version}")
print("\n".join(wrong) or wanted)
sys.exit(bool(wrong))
