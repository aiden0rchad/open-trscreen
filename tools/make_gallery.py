"""Put the ten samples side by side in one moving picture, after SAVE_THUMBS=1 cargo test -p trscreen --test samples"""

from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
W, H, GAP = 256, 192, 10
frames = []
for k in range(60):
    sheet = Image.new("RGB", (5 * W + 6 * GAP, 2 * H + 3 * GAP), (13, 17, 23))
    for i in range(10):
        shot = Image.open(ROOT / f"target/shots/moving-{i}-{k:02}.png").convert("RGB").resize((W, H), Image.LANCZOS)
        sheet.paste(shot, (GAP + i % 5 * (W + GAP), GAP + i // 5 * (H + GAP)))
    frames.append(sheet)
out = ROOT / "docs/public/samples.webp"
frames[0].save(out, save_all=True, append_images=frames[1:], duration=100, loop=0, quality=62, method=4, kmin=0, kmax=1)
print(out, out.stat().st_size // 1024, "KB")
