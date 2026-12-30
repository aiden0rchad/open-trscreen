"""Collect the licences of every Rust package inside the Windows programs: python3 tools/rust_licenses.py OUT.txt"""

import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
data = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-gnu"], cwd=ROOT))
packages = {p["id"]: p for p in data["packages"]}
nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
todo, used = [i for i in data["workspace_members"]], set()
while todo:
    here = todo.pop()
    if here not in used:
        used.add(here)
        todo += [d["pkg"] for d in nodes[here]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
out, missing = ["TRscreen contains the Rust packages below. Their licences follow.\n"], []
for p in sorted((packages[i] for i in used - set(data["workspace_members"])), key=lambda p: p["name"]):
    folder = Path(p["manifest_path"]).parent
    texts = sorted(f for f in folder.rglob("*") if f.is_file() and f.suffix not in (".rs", ".toml")
                   and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE", "OFL", "COPYRIGHT", "UFL", "HACK-REGULAR.TXT", "EMOJI-ICON-FONT-MIT")))
    out.append(f'{"=" * 78}\n{p["name"]} {p["version"]}\nLicence: {p["license"]}\n{p["repository"] or ""}\n')
    if not texts:
        if "Apache-2.0" not in p["license"]:
            sys.exit(f'{p["name"]} has no licence file; add its licence by hand')
        missing.append(f'{p["name"]} {p["version"]}')
        out.append("Used under the Apache License 2.0; its text is at the end of this file.\n")
    out += [f.read_text(errors="replace").strip() + "\n" for f in texts]
apache = next(t for t in out if "Apache License" in t[:200] and "END OF TERMS AND CONDITIONS" in t)
out.append(f'{"=" * 78}\nApache License 2.0\n\n{apache}')
out.append(f'{"=" * 78}\nInter font\n\n' + (ROOT / "studio/assets/Inter-LICENSE.txt").read_text())
out.append(f'{"=" * 78}\nChakra Petch font\n\n' + (ROOT / "studio/assets/ChakraPetch-LICENSE.txt").read_text())
out.append(f'{"=" * 78}\nPhosphor Icons\n\n' + (ROOT / "studio/assets/Phosphor-LICENSE.txt").read_text())
for words in ("UBUNTU FONT LICENCE", "Bitstream Vera", "John Slegers", "Phosphor Icons", "The Inter Project", "Chakra Petch Project"):
    if words.lower() not in "\n".join(out).lower():
        sys.exit(f"The licence that mentions {words} is missing")
Path(sys.argv[1]).write_text("\n".join(out))
print(f"{len(used)} packages; no licence file in: {', '.join(missing) or 'none'}")
