"""Draw the sample screens: uv run --with skia-python python tools/make_samples.py [NAME...]

Every picture is made here, from nothing but this file and the Chakra Petch font, and loops without a jump.
Needs img2webp (libwebp). Coordinates are those of the cooler's screen, 320x240. The live readings go into the
places studio/src/samples.rs names, so nothing here pretends to be a reading: what moves is decoration."""

from math import atan2, cos, exp, hypot, pi, sin
from pathlib import Path
import random
import subprocess
import sys
import tempfile

import skia

W, H, SCALE, FPS, TAU = 320, 240, 3, 20, 2 * pi
SIZE = (480, 360)  # Drawn at twice this size, then made smaller.
ASSETS = Path(__file__).resolve().parent.parent / "studio/assets"
PLUS, OVER = skia.BlendMode.kPlus, skia.BlendMode.kSrcOver
FACE = skia.Typeface.MakeFromFile(str(ASSETS / "ChakraPetch-Bold.ttf"))
THIN = skia.Typeface.MakeFromFile(str(ASSETS / "ChakraPetch-SemiBold.ttf"))


def clamp(k, low=0.0, high=1.0):
    return max(low, min(high, k))


def rgb(c, a=1.0):
    return skia.Color(c >> 16, c >> 8 & 255, c & 255, round(clamp(a) * 255))


def blend(a, b, k):
    k = clamp(k)
    return sum(round((a >> s & 255) * (1 - k) + (b >> s & 255) * k) << s for s in (16, 8, 0))


class Pen:
    def __init__(self, canvas):
        self.c = canvas

    def paint(self, color, a=1.0, width=0.0, blur=0.0, mode=PLUS, butt=False, shader=None):
        p = skia.Paint(AntiAlias=True, Color=rgb(color, a), BlendMode=mode, StrokeJoin=skia.Paint.kRound_Join,
                       StrokeCap=skia.Paint.kButt_Cap if butt else skia.Paint.kRound_Cap)
        if width:
            p.setStyle(skia.Paint.kStroke_Style)
            p.setStrokeWidth(width)
        if blur:
            p.setMaskFilter(skia.MaskFilter.MakeBlur(skia.kNormal_BlurStyle, blur))
        if shader:
            p.setShader(shader)
        return p

    @staticmethod
    def shape(points, close=False):
        path = skia.Path()
        path.addPoly([skia.Point(*p) for p in points], close)
        return path

    def line(self, points, color, a=1.0, width=1.2, mode=PLUS, close=False):
        self.c.drawPath(self.shape(points, close), self.paint(color, a, width, mode=mode))

    def fill(self, points, color, a=1.0, mode=OVER, blur=0.0):
        self.c.drawPath(self.shape(points, True), self.paint(color, a, 0, blur, mode))

    def fade(self, points, top, bottom, colors, alphas, mode=OVER):
        """Fill a shape with a gradient between two points."""
        s = skia.GradientShader.MakeLinear([skia.Point(*top), skia.Point(*bottom)], [rgb(c, a) for c, a in zip(colors, alphas)])
        self.c.drawPath(self.shape(points, True), self.paint(0, 1, mode=mode, shader=s))

    def rect(self, x, y, w, h, r, color, a=1.0, width=0.0, blur=0.0, mode=OVER):
        self.c.drawRoundRect(skia.Rect.MakeXYWH(x, y, w, h), r, r, self.paint(color, a, width, blur, mode))

    def rect_fade(self, x, y, w, h, r, colors, across=False, mode=OVER, alphas=None):
        end = skia.Point(x + w, y) if across else skia.Point(x, y + h)
        s = skia.GradientShader.MakeLinear([skia.Point(x, y), end], [rgb(c, a) for c, a in zip(colors, alphas or [1] * len(colors))])
        self.c.drawRoundRect(skia.Rect.MakeXYWH(x, y, w, h), r, r, self.paint(0, 1, mode=mode, shader=s))

    def arc(self, x, y, r, start, sweep, color, a=1.0, width=1.5, mode=PLUS, round_=False, high=None):
        self.c.drawArc(skia.Rect.MakeLTRB(x - r, y - (high or r), x + r, y + (high or r)), start * 360 / TAU, sweep * 360 / TAU, False,
                       self.paint(color, a, width, mode=mode, butt=not round_))

    def dot(self, x, y, r, color, a=1.0, mode=PLUS, blur=0.0):
        self.c.drawCircle(x, y, r, self.paint(color, a, 0, blur, mode))

    def glow(self, x, y, r, color, a, stretch=1.0):
        s = skia.GradientShader.MakeRadial(skia.Point(0, 0), r, [rgb(color, a), rgb(color, a * 0.35), rgb(color, 0)], [0, 0.45, 1])
        self.c.save()
        self.c.translate(x, y)
        self.c.scale(1, stretch)
        self.c.drawCircle(0, 0, r, self.paint(0, 1, shader=s))
        self.c.restore()

    def words(self, x, y, text, size, color, a=1.0, at=0.0, face=None, mode=PLUS):
        font = skia.Font(face or FACE, size)
        font.setEdging(skia.Font.Edging.kAntiAlias)
        self.c.drawString(text, x - font.measureText(text) * at, y, font, self.paint(color, a, mode=mode))


def length_of(points):
    return sum(hypot(b[0] - a[0], b[1] - a[1]) for a, b in zip(points, points[1:]))


def along(points, d):
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        n = hypot(x1 - x0, y1 - y0)
        if d <= n:
            return (x0 + (x1 - x0) * d / n, y0 + (y1 - y0) * d / n) if n else (x0, y0)
        d -= n
    return points[-1]


def part(points, a, b):
    """The piece of a line of points between two distances."""
    a, b, done, out = max(a, 0), min(b, length_of(points)), 0, []
    if a >= b:
        return []
    out.append(along(points, a))
    for p, q in zip(points, points[1:]):
        done += hypot(q[0] - p[0], q[1] - p[1])
        if a < done < b:
            out.append(q)
    return out + [along(points, b)]


def corners(pen, x, y, w, h, n, color, a=1.0, width=1.4):
    for sx, sy, px, py in ((1, 1, x, y), (-1, 1, x + w, y), (1, -1, x, y + h), (-1, -1, x + w, y + h)):
        pen.line([(px + sx * n, py), (px, py), (px, py + sy * n)], color, a, width)


# ---- the screens ---------------------------------------------------------------------------------------------


def circuit():
    """A processor on its board, with data running along the traces."""
    rng, cx, cy, half = random.Random(12), 160, 120, 50
    turns = [lambda x, y: (x, y), lambda x, y: (-y, x), lambda x, y: (-x, -y), lambda x, y: (y, -x)]
    traces = []
    for side, turn in enumerate(turns):
        for i in range(13):
            off = (i - 6) * 6.4
            fan = (i - 6) * (4.4 if side % 2 == 0 else 7.5)
            out = half + 13 + (6 - abs(i - 6)) * 3.2
            line = [(half + 8, off), (out, off), (out + abs(fan), off + fan), (190, off + fan)]
            stop = rng.random() < 0.3
            if stop:
                line[3] = (out + abs(fan) + rng.uniform(6, 34), off + fan)
            traces.append(([(cx + turn(*p)[0], cy + turn(*p)[1]) for p in line], rng.random(), rng.choice([1, 2]), rng.random() < 0.28, stop, rng.random() < 0.6))
    vias = [(rng.uniform(4, 316), rng.uniform(4, 236)) for _ in range(90)]
    vias = [v for v in vias if abs(v[0] - cx) > half + 24 or abs(v[1] - cy) > half + 24]
    chips = [(260, 14, 46, 27, "VRM"), (14, 199, 46, 27, "NVMe"), (260, 199, 46, 27, "PCIe")]
    dim = {i for i in range(len(traces)) if rng.random() < 0.36}
    # From the corners towards the processor, side by side.
    links = [[(cx + sx * (100 + 0.0), cy + sy * (106 - k * 4)), (cx + sx * (90 + k * 1.7), cy + sy * (106 - k * 4)), (cx + sx * (38 + k * 1.7), cy + sy * (54 - k * 4))]
             for sx in (-1, 1) for sy in (-1, 1) for k in range(5)]

    def board(pen):
        pen.rect_fade(0, 0, W, H, 0, [0x0A2230, 0x061621, 0x081C28])
        for k in range(-24, 34):  # The copper under the lacquer.
            pen.line([(k * 10, 0), (k * 10 + 240, 240)], 0x2A6A80, 0.07, 3.2)
        for x, y in vias:
            pen.dot(x, y, 1.9, 0x8A6A35, 0.8, OVER)
            pen.dot(x, y, 0.8, 0x03090E, 1, OVER)
        for line in links:
            pen.line([(x + 0.7, y + 0.9) for x, y in line], 0x000000, 0.5, 2.4, OVER)
            pen.line(line, 0x6E5A3C, 1, 1.6, OVER)
        for i, (line, _, _, warm, stop, _) in enumerate(traces):
            shade = 0.52 if i in dim else 1
            pen.line([(x + 0.7, y + 0.9) for x, y in line], 0x000000, 0.5, 2.6, OVER)
            pen.line(line, blend(0x071A24, 0x2F7F97 if not warm else 0x8C6A3A, shade), 1, 1.9, OVER)
            pen.line(line, 0x9FE6F5 if not warm else 0xFFD9A0, 0.28 * shade ** 2, 0.6)
            if stop:
                pen.dot(*line[-1], 3.4, 0xC79A4E, 1, OVER)
                pen.dot(*line[-1], 1.5, 0x04101A, 1, OVER)

    def parts(pen):
        for x, y, w, h, name in chips:
            for k in range(7):
                for yy in (y - 3, y + h - 0.5):
                    pen.rect(x + 3.4 + k * 6, yy, 2.8, 3.5, 0.6, 0xB9C6CC, 0.95)
            pen.rect(x + 1.5, y + 2, w, h, 2, 0, 0.55, blur=2)
            pen.rect_fade(x, y, w, h, 2, [0x2C343B, 0x14191E])
            pen.rect(x + 0.5, y + 0.5, w - 1, h - 1, 2, 0x5B6A74, 0.8, 0.7)
            pen.dot(x + 5, y + 5, 1.3, 0x0A0D10, 1, OVER)
            pen.words(x + w / 2, y + h / 2 + 3.6, name, 9.5, 0xB4C4CC, 0.95, 0.5, mode=OVER)
        pen.rect(13.5, 17, 50, 22, 1.5, 0, 0.55, blur=2)  # A memory module, chips and gold contacts included.
        pen.rect_fade(12, 14, 50, 22, 1.5, [0x1F5A48, 0x113B2F])
        pen.rect(12.4, 14.4, 49.2, 21.2, 1.5, 0x5FBF9C, 0.5, 0.7)
        for k in range(6):
            pen.rect_fade(15 + k * 7.6, 17, 5.8, 9, 0.6, [0x30383F, 0x12161A])
        for k in range(20):
            if k != 11:
                pen.rect(14 + k * 2.35, 31.6, 1.5, 4, 0, 0xE8B95A, 1)
        pen.words(37, 48, "DDR5", 9.5, 0xB4C4CC, 0.95, 0.5, mode=OVER)
        for x, y, tall in [(78, 20, 1), (90, 20, 1), (102, 20, 1), (218, 20, 1), (230, 20, 1), (242, 20, 1), (78, 208, 1), (90, 208, 1), (230, 208, 1), (242, 208, 1),
                           (22, 60, 0), (22, 70, 0), (290, 56, 0), (290, 66, 0), (22, 172, 0), (22, 182, 0), (290, 172, 0), (290, 182, 0)]:
            w, h = (6, 11) if tall else (11, 6)
            pen.rect(x + 0.8, y + 1, w, h, 1, 0, 0.5)
            pen.rect_fade(x, y, w, h, 1, [0xE6DCC8, 0xB59B72, 0xE6DCC8], not tall)
            pen.rect(*((x, y + 2.6, w, h - 5.2) if tall else (x + 2.6, y, w - 5.2, h)), 0, 0x6B4A2A, 1)

    def draw(pen, t):
        board(pen)
        pen.glow(cx, cy, 120, 0x19B9E6, 0.42 + 0.1 * sin(t * TAU * 2))
        for line, start, speed, warm, _, live in traces:
            whole = length_of(line)
            if live:
                d = ((t * speed + start) % 1) * (whole + 70) - 20
                color = 0xFFB040 if warm else 0x3FE2FF
                for k in range(5):
                    piece = part(line, d - 26 + k * 5, d)
                    if len(piece) > 1:
                        pen.line(piece, color, 0.3, 2.1)
                if 0 < d < whole:
                    pen.dot(*along(line, d), 1.7, 0xFFFFFF, 1)
                    pen.glow(*along(line, d), 8, color, 0.7)
        parts(pen)
        pen.rect(cx - half - 7, cy - half - 5, 2 * half + 16, 2 * half + 16, 5, 0, 0.6, blur=5)
        pen.rect_fade(cx - half - 8, cy - half - 8, 2 * half + 16, 2 * half + 16, 4, [0x1B4B3E, 0x0F3029])
        for i in range(15):
            for turn in turns:
                x, y = turn(half + 4.6, (i - 7) * 6.4)
                pen.rect(cx + x - 1.5, cy + y - 1.5, 3, 3, 0.5, 0xE8B95A, 1)
        pen.rect_fade(cx - half, cy - half, 2 * half, 2 * half, 6, [0xA9B6BF, 0x5D6973, 0x8A97A1])
        pen.rect_fade(cx - half + 2.5, cy - half + 2.5, 2 * half - 5, 2 * half - 5, 4.5, [0x23303A, 0x0C141B, 0x15212A])
        pen.c.save()
        pen.c.clipRect(skia.Rect.MakeXYWH(cx - half + 2.5, cy - half + 2.5, 2 * half - 5, 2 * half - 5))
        x = cx - 150 + 300 * ((t * 1) % 1)
        pen.fade([(x - 26, cy - half), (x + 16, cy - half), (x - 14, cy + half), (x - 56, cy + half)], (x - 40, cy - 8), (x - 0.5, cy + 8), [0x9FEBFF] * 3, [0, 0.2, 0], PLUS)
        pen.c.restore()
        light = 0.75 + 0.25 * sin(t * TAU * 2)
        pen.rect(cx - half + 6, cy - half + 6, 2 * half - 12, 2 * half - 12, 3, 0x3FE2FF, light, 1.3, mode=PLUS)
        pen.fill([(cx - half + 10, cy + half - 10), (cx - half + 17, cy + half - 10), (cx - half + 10, cy + half - 17)], 0xE8B95A, 1)
        pen.words(cx, cy - 18, "CPU", 14, 0x8FF0FF, 1, 0.5)
        pen.line([(cx - 24, cy - 13), (cx + 24, cy - 13)], 0x3FE2FF, 0.6, 0.8)
    return draw, 6


def reactor():
    """Rings that turn at different speeds around one big number."""
    cx, cy, rng = 160, 120, random.Random(6)
    segments = [(rng.random(), rng.choice([1, 2, 3])) for _ in range(48)]

    def draw(pen, t):
        a = t * TAU
        pen.rect_fade(0, 0, W, H, 0, [0x030A16, 0x061427, 0x030912])
        pen.glow(cx, cy, 170, 0x0C62B8, 0.6)
        for x in range(0, W + 1, 16):
            pen.line([(x, 0), (x, H)], 0x2A7BC8, 0.10 if x % 80 else 0.22, 0.6)
        for y in range(-8, H + 9, 16):
            pen.line([(0, y), (W, y)], 0x2A7BC8, 0.10 if (y + 8) % 80 else 0.22, 0.6)
        sweep = skia.GradientShader.MakeSweep(0, 0, [rgb(0x37B6FF, 0), rgb(0x37B6FF, 0), rgb(0x37B6FF, 0.05), rgb(0x37B6FF, 0.2)], [0, 0.55, 0.8, 1])
        pen.c.save()
        pen.c.translate(cx, cy)
        pen.c.rotate(t * 360)
        pen.c.drawCircle(0, 0, 108, pen.paint(0, 1, shader=sweep))
        pen.line([(58, 0), (108, 0)], 0x9BE4FF, 0.7, 0.9)
        pen.c.restore()
        pen.dot(cx, cy, 57, 0x030B17, 0.88, OVER)
        pen.arc(cx, cy, 110, 0, TAU, 0x3FA8FF, 0.7, 0.9)
        for i in range(120):
            q, big = i * TAU / 120 - a / 6, i % 10 == 0
            r = 97 if big else 102 if i % 5 == 0 else 104.5
            pen.line([(cx + cos(q) * r, cy + sin(q) * r), (cx + cos(q) * 107.5, cy + sin(q) * 107.5)], 0x9FD8FF, 0.95 if big else 0.5, 1.4 if big else 0.8)
        for i in range(3):
            pen.arc(cx, cy, 89, a + i * TAU / 3, 1.5, 0x1E86E0, 0.9, 9)
            pen.arc(cx, cy, 91.5, a + i * TAU / 3 + 0.03, 1.44, 0x9BE4FF, 1, 2)
            pen.arc(cx, cy, 82.5, a + i * TAU / 3 + 1.2, 0.3, 0xFFFFFF, 0.95, 2)
        for i, (own, speed) in enumerate(segments):
            k = 0.18 + 0.82 * (0.5 + 0.5 * sin((t * speed + own) * TAU)) ** 3
            pen.arc(cx, cy, 74, -a + i * TAU / 48, TAU / 48 * 0.62, blend(0x1C73C8, 0x8DF4FF, k), k, 8)
        for i in range(2):
            for j in range(16):
                pen.arc(cx, cy, 64.5, 2 * a + i * pi + j * 0.12, 0.125, 0xFFA02E, (j + 1) / 16, 2.4)
            q = 2 * a + i * pi + 16 * 0.12
            pen.dot(cx + cos(q) * 64.5, cy + sin(q) * 64.5, 2.5, 0xFFE2B0, 1)
        pen.arc(cx, cy, 58.5, 0, TAU, 0x5FC2FF, 0.95, 1.1)
        for i in range(4):
            sx, sy = (1, -1)[i % 2], (1, -1)[i // 2]
            pen.line([(cx + sx * 96, cy + sy * 56), (cx + sx * 108, cy + sy * 68), (cx + sx * 150, cy + sy * 68)], 0x5FC2FF, 0.75, 1)
            pen.dot(cx + sx * 150, cy + sy * 68, 1.8, 0x9BE4FF, 1)
        corners(pen, 5, 5, 310, 230, 14, 0x9BE4FF, 1, 1.8)
        pen.words(cx, cy - 25, "CPU LOAD", 11, 0x9BE4FF, 1, 0.5)
        pen.line([(cx - 30, cy + 27), (cx + 30, cy + 27)], 0x5FC2FF, 0.7, 0.9)
        pen.rect(cx - 9, cy + 32, 18, 3, 1.5, 0xFFA02E, 0.65 + 0.35 * sin(a * 3), mode=PLUS)
        for x, name, at in ((13, "GPU", 0), (307, "RAM", 1)):
            pen.words(x, 22, name, 12, 0xFFB45A, 1, at)
        for i in range(17):  # Two scales whose marks wander along.
            for x, way in ((13, 1), (307, -1)):
                k = max(0, cos((i / 17 - t * 2) * TAU)) ** 4
                pen.line([(x + way * i * 3.4, 226), (x + way * i * 3.4, 226 - (13 if i % 4 == 0 else 8))], blend(0x3A8FE0, 0xD8F6FF, k), 0.6 + 0.4 * k, 1.2)
    return draw, 6


def memory():
    """A memory dump that scrolls by, with bytes that light up as they are read."""
    rng, rows, cols, step = random.Random(9), 16, 8, 16  # 128 bytes, and it moves by whole points.
    data = [[rng.choice(["00", "FF"]) if rng.random() < 0.22 else f"{rng.randrange(256):02X}" for _ in range(cols)] for _ in range(rows)]
    hot = {(rng.randrange(rows), rng.randrange(cols)): (rng.random(), rng.choice([0x9FE8FF, 0x9FE8FF, 0xFF9AE0])) for _ in range(46)}
    blocks = [(row, rng.randrange(0, 5), rng.randint(2, 4)) for row in range(1, 16, 3)]

    def draw(pen, t):
        pen.rect_fade(0, 0, W, H, 0, [0x0B0D18, 0x0F1122, 0x080913])
        pen.glow(60, 40, 170, 0x4038B0, 0.32)
        pen.glow(280, 210, 170, 0x1B5FA8, 0.3)
        pen.rect(0, 0, 47, H, 0, 0x7A84FF, 0.07, mode=PLUS)
        pen.line([(47, 0), (47, H)], 0x7A84FF, 0.45, 0.8)
        pen.line([(236, 0), (236, H)], 0x7A84FF, 0.45, 0.8)
        shift = t * rows * step % step
        first = int(t * rows + 1e-6)
        for line in range(-1, H // step + 2):
            row = (first + line) % rows
            y = line * step - shift + 12
            pen.words(42, y, f"{row * 8:04X}", 10, 0x8A94FF, 0.85, 1, THIN)
            for col in range(cols):
                text, x = data[row][col], 64 + col * 22.4
                color, light = (0x5F6AA8, 0.42) if text in ("00", "FF") else (0x9DAAE8, 0.72)
                if (row, col) in hot:
                    start, warm = hot[row, col]
                    k = max(0, cos((t * 2 + start) * TAU)) ** 5
                    color, light = blend(color, blend(warm, 0xFFFFFF, 0.35), k), light + (1 - light) * k
                    if k > 0.05:
                        pen.rect(x - 9.5, y - 10, 19, 13, 2, warm, 0.24 * k, mode=PLUS)
                pen.words(x, y, text, 12, color, light, 0.5)
                sign = chr(int(text, 16)) if 32 < int(text, 16) < 127 else "."
                pen.words(246 + col * 9, y, sign, 10, blend(color, 0x7FD8FF, 0.5), light * 0.8, 0.5, THIN)
            for at, col, wide in blocks:
                if at == row:
                    pen.rect(53.3 + col * 22.4, y - 10.7, wide * 22.4 - 1, 14.4, 2.5, 0x6FD8FF, 0.65, 0.9, mode=PLUS)
        y = 240 * t
        for at in (y, y - 240):
            seen = clamp(min(at + 60, H - at - 60) / 24)
            pen.rect_fade(0, at, W, 60, 0, [0x7AB8FF, 0x7AB8FF], mode=PLUS, alphas=[0, 0.1 * seen])
            pen.line([(0, at + 60), (W, at + 60)], 0xBFE4FF, 0.5 * seen, 0.8)
        pen.rect(50, 73, 220, 96, 8, 0, 0.8, blur=7)
        pen.rect_fade(50, 73, 220, 94, 8, [0x1A1D38, 0x0C0E1C])
        pen.rect(50.5, 73.5, 219, 93, 8, 0x9AA6FF, 0.9, 1.1, mode=PLUS)
        for i in range(16):
            k = max(0, cos((i / 16 - t * 2) * TAU)) ** 6
            pen.rect(96 + i * 8, 158.5, 6, 2, 0.6, blend(0x4048A0, 0xCFEFFF, k), 0.5 + 0.5 * k, mode=PLUS)
    return draw, 6.4


def monitor():
    """Three instrument panels, one for each live reading."""
    rows = [("CPU", 0x27C8FF, 0x2A6BFF, 1), ("GPU", 0xC07BFF, 0xFF4FB8, 2), ("RAM", 0x38F0B0, 0x1FB4E8, 3)]

    def draw(pen, t):
        pen.rect_fade(0, 0, W, H, 0, [0x0C101C, 0x06080F])
        for i, (name, color, other, seed) in enumerate(rows):
            y = 7 + i * 77
            pen.rect(9, y + 3, 304, 70, 9, 0, 0.7, blur=3)
            pen.rect_fade(8, y, 304, 71, 9, [0x1C2436, 0x111726, 0x0C111D])
            pen.rect(8.5, y + 0.5, 303, 70, 9, 0x56688E, 0.55, 0.9)
            pen.rect_fade(18, y + 0.3, 284, 1, 0.5, [0xFFFFFF] * 3, True, PLUS, [0.05, 0.45, 0.05])
            pen.rect_fade(8, y, 304, 71, 9, [color, color], True, PLUS, [0.24, 0.0])
            pen.rect_fade(14, y + 11, 3, 49, 1.5, [color, other], mode=PLUS)
            pen.words(25, y + 20, name, 13, blend(color, 0xFFFFFF, 0.25), 1)
            x0, x1, mid = 128, 311, y + 35.5
            pen.c.save()
            pen.c.clipRRect(skia.RRect.MakeRectXY(skia.Rect.MakeXYWH(9, y + 1, 302, 69), 8, 8), True)
            pen.c.saveLayer(None, skia.Paint(BlendMode=PLUS))
            for layer in reversed(range(7)):
                points = []
                for x in range(x0, x1 + 1, 2):
                    u = (x - x0) / (x1 - x0)
                    q = u * TAU * (1.3, 0.75, 1.0)[i] * (1 + 0.07 * layer) - t * TAU + seed * 1.9 + layer * 0.34
                    points.append((x, mid + (25 - layer * 2.4) * (0.78 * sin(q) + 0.22 * sin(q * 2.0 + seed))))
                shade = blend(color, other, layer / 6)
                pen.fade(points + [(x1, y + 72), (x0, y + 72)], (0, mid - 26), (0, y + 70), [shade, shade], [0.15, 0.0], PLUS)
                pen.line(points, shade, 0.8 - layer * 0.09, 1.5)
            ends = skia.GradientShader.MakeLinear([skia.Point(x0, 0), skia.Point(x1, 0)], [rgb(0xFFFFFF, 0), rgb(0xFFFFFF, 1), rgb(0xFFFFFF, 1), rgb(0xFFFFFF, 0)], [0.03, 0.42, 0.72, 0.99])
            pen.c.drawRect(skia.Rect.MakeXYWH(x0 - 2, y, x1 - x0 + 4, 72), skia.Paint(Shader=ends, BlendMode=skia.BlendMode.kDstIn))
            pen.c.restore()
            pen.c.restore()
    return draw, 6


def data_core():
    """A turning globe of linked points around a bright core."""
    rng, cx, cy, r = random.Random(2), 160, 92, 72
    g = (1 + 5 ** 0.5) / 2
    points = [tuple(c / hypot(1, g) for c in p) for a in (-1, 1) for b in (-g, g) for p in ((0, a, b), (a, b, 0), (b, 0, a))]
    near = lambda i, j, far: sum((a - b) ** 2 for a, b in zip(points[i], points[j])) < far
    edges = [(i, j) for i in range(12) for j in range(i) if near(i, j, 1.2)]
    faces = [(i, j, k) for i, j in edges for k in range(j) if (j, k) in edges and (i, k) in edges]
    fine = {}
    for face in faces:
        for a in range(5):
            for b in range(5 - a):
                p = [sum(w * points[v][axis] for w, v in zip((a, b, 4 - a - b), face)) / 4 for axis in range(3)]
                size = sum(c * c for c in p) ** 0.5
                fine[tuple(round(c / size, 4) for c in p)] = None
    inner = (points, edges)
    points = list(fine)
    links = [(i, j) for i in range(len(points)) for j in range(i) if near(i, j, 0.128)]
    busy = {link: rng.random() for link in links if rng.random() < 0.22}
    lands = [rng.random() < 0.3 for _ in points]
    lanes = [(k * 18, rng.random(), rng.choice([1, 2])) for k in range(-1, 18) if rng.random() < 0.75]
    wires = [[(cx + (k - 1) * 20, cy + 70 + (k == 1) * 4), (cx + (k - 1) * 20, 180), (x, 180), (x, 190)] for k, x in enumerate((56, 160, 264))]

    def see(x, y, z):
        y, z = y * cos(0.42) - z * sin(0.42), y * sin(0.42) + z * cos(0.42)
        k = 3.2 / (3.2 - z)
        return cx + x * r * k, cy + y * r * k, z

    def draw(pen, t):
        pen.rect_fade(0, 0, W, H, 0, [0x0A0620, 0x120A33, 0x05030F])
        for k in range(-3, 20):  # Faint lanes, as on the inside of a chip.
            pen.line([(k * 18, -4), (k * 18 + 26, 40), (k * 18 + 26, 184)], 0x7A5CFF, 0.2, 0.9)
        for x, start, speed in lanes:
            lane = [(x, -4), (x + 26, 40), (x + 26, 184)]
            d = ((t * speed + start) % 1) * (length_of(lane) + 40)
            for tail, light in ((26, 0.3), (12, 0.6), (4, 1)):
                piece = part(lane, d - tail, d)
                if len(piece) > 1:
                    pen.line(piece, 0x9B7CFF, light, 1.3)
        for i, wire in enumerate(wires):
            pen.line(wire, 0x8A6CFF, 0.6, 1.3)
            whole = length_of(wire)
            for k in range(1 if i == 1 else 3):
                size = 8 if i == 1 else 13
                d = ((t * (8 if i == 1 else 3) + k / 3 + i * 0.1) % 1) * (whole + size)
                piece = part(wire, d - size, d)
                if len(piece) > 1:
                    pen.line(piece, 0x7CF4FF, 0.9, 1.7)
        pen.glow(cx, cy, 165, 0x5B2BE0, 0.62)
        pen.glow(cx, cy, 40, 0x7A4CFF, 0.6 + 0.1 * sin(t * TAU * 2))
        a = t * TAU

        seen = [see(x * cos(a) - z * sin(a), y, x * sin(a) + z * cos(a)) for x, y, z in points]
        turn = [see(0.44 * (x * cos(a) + z * sin(a)), 0.44 * y, 0.44 * (z * cos(a) - x * sin(a))) for x, y, z in inner[0]]
        for i, j in inner[1]:
            pen.line([turn[i][:2], turn[j][:2]], 0x58E8FF, 0.55 + 0.7 * (turn[i][2] + turn[j][2]) / 2, 1.1)
        for x, y, d in turn:
            pen.dot(x, y, 1.7, 0xE8FCFF, 0.75 + 0.5 * d)
        for i, j in links:
            (x0, y0, d0), (x1, y1, d1) = seen[i], seen[j]
            d = ((d0 + d1) / 2 + 1) / 2
            pen.line([(x0, y0), (x1, y1)], blend(0x5A34D8, 0xB79BFF, d), 0.26 + 0.6 * d ** 2.4, 0.5 + 0.6 * d)
            if (i, j) in busy and d > 0.45:
                k = (t * 4 + busy[i, j]) % 1
                pen.dot(x0 + (x1 - x0) * k, y0 + (y1 - y0) * k, 1.5, 0x7CF4FF, d)
        for (x, y, d), land in zip(seen, lands):
            d = (d + 1) / 2
            pen.dot(x, y, (0.6 + 1.1 * d) * (1.5 if land else 1), 0x7CF4FF if land else 0xF0E8FF, 0.1 + 0.9 * d ** 2)
        pen.arc(cx, cy, r * 1.06, 0, TAU, 0xA98CFF, 0.5, 0.9)
        for x, name in ((12, "CPU"), (116, "GPU"), (220, "RAM")):
            pen.rect_fade(x, 189, 88, 46, 5, [0x2A1B5C, 0x120B2E])
            pen.rect(x + 0.5, 189.5, 87, 45, 5, 0xA98CFF, 0.85, 1, mode=PLUS)
            pen.words(x + 44, 203, name, 11.5, 0x7CF4FF, 1, 0.5)
    return draw, 8


def hex_grid():
    """Armour of cells that light up in waves."""
    size, rng = 13.2, random.Random(5)
    cells = [(col * size * 3 ** 0.5 + (row % 2) * size * 3 ** 0.5 / 2, row * size * 1.5 + 3, rng.random(), rng.random())
             for row in range(-1, 14) for col in range(-1, 16)]
    shape = [(cos(pi / 6 + k * pi / 3), sin(pi / 6 + k * pi / 3)) for k in range(6)]
    plate = [(54, 120), (82, 72), (238, 72), (266, 120), (238, 168), (82, 168)]
    inner = [(62, 120), (86.5, 78), (233.5, 78), (258, 120), (233.5, 162), (86.5, 162)]

    def draw(pen, t):
        pen.rect_fade(0, 0, W, H, 0, [0x1A0A04, 0x0A0402])
        for x, y, own, tone in cells:
            far = hypot(x - 160, y - 120) / 200
            light = clamp(0.1 + (0.5 + 0.5 * cos((t * 2 - far * 1.5) * TAU)) ** 5 * 0.62 + (0.5 + 0.5 * cos((t + own) * TAU)) ** 14 * 0.45)
            at = lambda s, dy=0.0: [(x + px * s, y + py * s + dy) for px, py in shape]
            pen.fill(at(size - 0.6), 0x000000, 1)
            base = blend(0x2B1710, 0x3A2118, tone)
            pen.fade(at(size - 1.4), (x, y - size), (x, y + size), [blend(base, 0xFFFFFF, 0.2), base, 0x0E0705], [1, 1, 1])
            pen.fade(at(size - 3.8), (x, y - size), (x, y + size), [0x160B07, base], [1, 1])
            hot = blend(0x8A2208, blend(0xD84E16, 0xF09234, light * 1.5 - 0.5), light * 1.6)
            pen.fade(at(size - 3.2), (x, y - size), (x, y + size), [blend(hot, 0xFFC890, 0.18), hot, blend(hot, 0x5A1404, 0.55)], [light, light, light])
            pen.line(at(size - 2.8), 0xFFC98A, 0.1 + 0.75 * light ** 1.5, 0.9, OVER, True)
            if tone > 0.86:  # Some cells carry a small circuit.
                ink = blend(0x6B4632, 0xFFF0D8, light)
                pen.rect(x - 3, y - 3, 6, 6, 0.8, ink, 0.9, 0.9)
                for q in (-1.6, 1.6):
                    pen.line([(x + q, y - 3), (x + q, y - 6)], ink, 0.8, 0.8, OVER)
                    pen.line([(x + q, y + 3), (x + q, y + 6)], ink, 0.8, 0.8, OVER)
        pen.fill([(x, y + 4) for x, y in plate], 0, 0.8, blur=6)
        pen.fade(plate, (0, 72), (0, 168), [0x6B5548, 0x2A1E18, 0x4A382E], [1, 1, 1])
        pen.fade(inner, (0, 78), (0, 162), [0x1C100A, 0x0B0604, 0x140A06], [1, 1, 1])
        pen.line(inner, 0xFF8A2A, 0.9, 1.3, close=True)
        loop = inner + [inner[0]]
        whole = length_of(loop)
        for start in (0, 0.5):
            d = ((t * 1 + start) % 1) * whole
            for k in range(8):
                tail = d - 60 + k * 7
                for piece in [part(loop, tail, d)] if tail >= 0 else [part(loop, tail + whole, whole), part(loop, 0, d)]:
                    if len(piece) > 1:
                        pen.line(piece, 0xFFC46A, 0.16, 2.2)
            pen.glow(*along(loop, d), 10, 0xFFE0A8, 0.9)
        for side in (-1, 1):
            for k in range(3):
                x = 160 + side * 96
                pen.line([(x + side * (-6 - k * 5), 111), (x + side * (-1 - k * 5), 120), (x + side * (-6 - k * 5), 129)], 0xFF8A2A, 0.35 + 0.65 * max(0, cos((t * 2 - k / 4) * TAU)) ** 2, 1.8)
    return draw, 6


def radar():
    """A sweep over a scope, with contacts that light up and fade."""
    cx, cy, r, rng = 113, 120, 103, random.Random(21)
    spots = [(150, 72, "A17", 1), (66, 62, "K84", 1), (147, 174, "T32", 1), (52, 128, "", 0), (92, 176, "", 0), (84, 96, "", 0), (178, 104, "", 0), (120, 44, "", 0), (74, 160, "", 0), (134, 140, "", 0)]
    contacts = [(atan2(y - cy, x - cx) % TAU, hypot(x - cx, y - cy), name, marked) for x, y, name, marked in spots]
    wires = []  # The network it watches: hosts and the lines between them.
    for x, y, _, _ in spots:
        for _ in range(3):
            q, far = rng.randrange(8) * TAU / 8, rng.uniform(16, 46)
            knee = (x + cos(q) * far * 0.45, y + sin(q) * far * 0.45)
            q += rng.choice((-1, 1)) * TAU / 8
            wires.append([(x, y), knee, (knee[0] + cos(q) * far, knee[1] + sin(q) * far)])

    def draw(pen, t):
        a = t * TAU
        pen.rect_fade(0, 0, W, H, 0, [0x04211C, 0x02110F, 0x010A09])
        for x in range(0, W, 12):
            for y in range(0, H, 12):
                pen.dot(x + 2, y + 2, 0.5, 0x3FCFA8, 0.3)
        pen.dot(cx, cy, r + 5, 0x01100D, 0.9, OVER)
        pen.c.save()
        clip = skia.Path()
        clip.addCircle(cx, cy, r)
        pen.c.clipPath(clip, True)
        pen.glow(cx, cy, r * 1.2, 0x0A8A6A, 0.45)
        for line in wires:
            pen.line(line, 0x2FBF96, 0.42, 1.1)
            pen.dot(*line[-1], 1.7, 0x2FBF96, 0.7)
            pen.dot(*line[-1], 0.7, 0x01100D, 1, OVER)
        sweep = skia.GradientShader.MakeSweep(0, 0, [rgb(0x2BFFC0, 0), rgb(0x2BFFC0, 0), rgb(0x2BFFC0, 0.08), rgb(0x4CFFD0, 0.34)], [0, 0.6, 0.86, 1])
        pen.c.save()
        pen.c.translate(cx, cy)
        pen.c.rotate(a * 360 / TAU)
        pen.c.drawCircle(0, 0, r, pen.paint(0, 1, shader=sweep))
        pen.c.restore()
        pen.c.restore()
        for k in range(1, 5):
            pen.arc(cx, cy, r * k / 4, 0, TAU, 0x35E8B4, 0.95 if k == 4 else 0.45, 1.7 if k == 4 else 0.8)
        pen.line([(cx - r, cy), (cx + r, cy)], 0x35E8B4, 0.4, 0.7)
        pen.line([(cx, cy - r), (cx, cy + r)], 0x35E8B4, 0.4, 0.7)
        for k in range(72):
            q, deep = k * TAU / 72, 8 if k % 6 == 0 else 3.5
            pen.line([(cx + cos(q) * (r - deep), cy + sin(q) * (r - deep)), (cx + cos(q) * r, cy + sin(q) * r)], 0x8CFFE0, 0.9 if deep > 5 else 0.5, 1)
        pen.line([(cx, cy), (cx + cos(a) * r, cy + sin(a) * r)], 0xB8FFEA, 0.95, 1.2)
        for q, d, name, marked in contacts:
            age = ((a - q) % TAU) / TAU
            k, x, y = (1 - age) ** 1.6, cx + cos(q) * d, cy + sin(q) * d
            color = 0xFFC15A if marked else 0xC8FFEC
            pen.dot(x, y, 2.3, color, 0.35 + 0.65 * k)
            pen.glow(x, y, 10, color, 0.7 * k)
            if age < 0.12:
                pen.arc(x, y, 3 + age * 80, 0, TAU, color, 1 - age / 0.12, 1)
            if marked:
                corners(pen, x - 6, y - 6, 12, 12, 3.4, color, 0.25 + 0.75 * k, 1.1)
                pen.words(x, y - 9, name, 9.5, color, 0.45 + 0.55 * k, 0.5)
        for i, name in enumerate(("CPU", "GPU", "RAM")):
            y = 10 + i * 75
            pen.rect_fade(228, y, 84, 69, 5, [0x0B3B31, 0x04201A], alphas=[0.95, 0.95])
            pen.rect(228.5, y + 0.5, 83, 68, 5, 0x35E8B4, 0.75, 1, mode=PLUS)
            pen.words(237, y + 18, name, 12, 0x6CFFDA, 1)
            for k in range(4):
                on = max(0, cos((t * 2 - k / 5 + i / 3) * TAU)) ** 3
                pen.rect(290 + k * 4.4, y + 10, 2.8, 7, 0.5, 0x6CFFDA, 0.3 + 0.7 * on, mode=PLUS)
    return draw, 8


def wafer():
    """A silicon wafer under inspection: every die shimmers, one at a time is measured."""
    rng, cx, cy, r, w, h = random.Random(23), 160, 120, 152, 19.5, 17.5
    plans = []
    for _ in range(4):
        plan = [(0.05, 0.06, 0.42, 0.4, 0), (0.53, 0.06, 0.42, 0.4, 0), (0.05, 0.54, 0.26, 0.4, 1), (0.36, 0.54, 0.28, 0.18, 2), (0.36, 0.76, 0.28, 0.18, 2), (0.69, 0.54, 0.26, 0.4, 1)]
        plans.append(plan)
    dies = []
    for row in range(-9, 10):
        for col in range(-9, 10):
            x, y = cx + col * w - w / 2, cy + row * h - h / 2
            if all(hypot(px - cx, py - cy) < r - 3 for px in (x, x + w) for py in (y, y + h)):
                dies.append((x, y, rng.random()))
    free = [d for d in dies if 14 < d[0] < 286 and 14 < d[1] < 208 and not (24 < d[0] < 276 and 44 < d[1] < 178)]
    marked = rng.sample(free, 8)
    colors = [0xFF3E9A, 0xFF8A3C, 0xFFD84A, 0x57E08A, 0x2FD0E8, 0x5A6CFF, 0xC04CFF, 0xFF3E9A]

    def sheen(k):
        k = k % 1 * 7
        return blend(colors[int(k)], colors[int(k) + 1], k % 1)

    def draw(pen, t):
        pen.rect_fade(0, 0, W, H, 0, [0x0C0E14, 0x06070A])
        pen.dot(cx, cy, r + 2, 0x6C7684, 1, OVER)
        pen.dot(cx, cy, r, 0x171B22, 1, OVER)
        for x, y, own in dies:
            u, v = (x - cx) / r, (y - cy) / r
            hue = hypot(u, v) * 0.55 + atan2(v, u) / TAU * 2 - t
            band = 0.5 + 0.5 * cos((atan2(v, u) * 2 - t * TAU * 2 + own * 0.35))
            tone = sheen(hue + own * 0.05)
            light = 0.24 + 0.5 * band ** 2
            pen.rect(x + 0.6, y + 0.6, w - 1.2, h - 1.2, 0.8, blend(0x232A34, tone, light * 0.72), 1)
            for px, py, pw, ph, kind in plans[int(own * 4)]:
                pen.rect(x + 0.6 + px * (w - 1.2), y + 0.6 + py * (h - 1.2), pw * (w - 1.2), ph * (h - 1.2), 0.3,
                         blend((0x2C3440, 0x3A4350, 0x4A5564)[kind], blend(tone, 0xFFFFFF, (0.1, 0.25, 0.42)[kind]), light), 1)
        for k in range(2):  # Light that glides over the polished surface.
            q = t * TAU + k * pi
            pen.c.save()
            clip = skia.Path()
            clip.addCircle(cx, cy, r)
            pen.c.clipPath(clip, True)
            pen.fill([(cx, cy), (cx + cos(q - 0.2) * 240, cy + sin(q - 0.2) * 240), (cx + cos(q + 0.2) * 240, cy + sin(q + 0.2) * 240)], 0xFFFFFF, 0.13, PLUS, 14)
            pen.c.restore()
        k = (t * 8) % 1
        x, y, _ = marked[int(t * 8 + 1e-6) % 8]
        show = clamp(k * 6) * clamp((1 - k) * 6)
        pen.rect(x, y, w, h, 1, 0xFFFFFF, 0.42 * show * (0.6 + 0.4 * cos(k * TAU * 2)), mode=PLUS)
        grow = 3 + 9 * (1 - clamp(k * 4)) ** 2
        corners(pen, x - grow, y - grow, w + 2 * grow, h + 2 * grow, 6, 0xFFFFFF, show, 1.6)
        pen.line([(x + w / 2, 0), (x + w / 2, y - grow)], 0xFFFFFF, 0.35 * show, 0.8)
        pen.line([(0, y + h / 2), (x - grow, y + h / 2)], 0xFFFFFF, 0.35 * show, 0.8)
        scan = -20 + 280 * t
        seen = clamp(min(scan, H - scan) / 24)
        pen.rect_fade(0, scan - 26, W, 26, 0, [0xCFF6FF, 0xCFF6FF], mode=PLUS, alphas=[0, 0.16 * seen])
        pen.line([(0, scan), (W, scan)], 0xE8FCFF, 0.85 * seen, 1)
        pen.rect(56, 76, 208, 92, 8, 0, 0.9, blur=8)
        pen.rect_fade(56, 74, 208, 92, 8, [0x20242D, 0x0B0D11])
        pen.rect_fade(64, 74, 192, 1.6, 0.8, [sheen(k / 7 - t) for k in range(8)], True)
        pen.rect_fade(64, 164.4, 192, 1.6, 0.8, [sheen(k / 7 - t + 0.5) for k in range(8)], True)
        pen.rect(56.5, 74.5, 207, 91, 8, 0xC8D0DC, 0.45, 0.9)
    return draw, 8


def spectrum():
    """Bars of light over a mirror, with peaks that hang in the air."""
    n, rng, floor = 30, random.Random(3), 188
    parts = [[(rng.randint(1, 6), rng.uniform(0, TAU), rng.uniform(0.2, 0.5)) for _ in range(4)] for _ in range(n)]

    def level(i, t):  # Neighbours pull at each other, as in real sound.
        return 0.25 * bar(max(i - 1, 0), t) + 0.5 * bar(i, t) + 0.25 * bar(min(i + 1, n - 1), t)

    def bar(i, t):
        shape = 0.66 + 0.34 * sin((i + 2) / (n + 3) * pi) ** 1.2
        return clamp(shape * (0.5 + sum(a * sin(t * TAU * f + p) for f, p, a in parts[i]) * 0.56), 0.07)

    def draw(pen, t):
        pen.rect_fade(0, 0, W, H, 0, [0x0A0B22, 0x0C0A26, 0x04040E])
        pen.glow(70, floor, 150, 0x0A78E0, 0.42, 0.8)
        pen.glow(250, floor, 150, 0xD02AA8, 0.42, 0.8)
        for y in range(68, floor, 20):
            pen.line([(8, y), (312, y)], 0x8FA4FF, 0.13, 0.6)
        for i in range(n):
            x, now, k = 9.5 + i * 10.1, level(i, t), i / (n - 1)
            low = blend(0x00C8FF, 0xB02CFF, k * 1.4) if k < 0.7 else blend(0xB02CFF, 0xFF3C8C, (k - 0.7) / 0.3)
            top, high = blend(low, 0xFFFFFF, 0.45), now * 116
            for step in range(int(116 / 5.6)):
                pen.rect(x, floor - 4 - step * 5.6, 7.6, 3.8, 1, low, 0.09, mode=PLUS)
            for step in range(max(1, int(high / 5.6))):
                q = step / 21
                pen.rect(x, floor - 4 - step * 5.6, 7.6, 3.8, 1, blend(blend(low, 0x05040F, 0.42 * (1 - q)), top, q * 1.5 - 0.35), 1)
                if step < 9:
                    pen.rect(x, floor + 3.4 + step * 4.4, 7.6, 2.9, 0.8, low, 0.4 * (1 - step / 9) ** 1.4, mode=PLUS)
            pen.rect_fade(x - 2.5, floor - high, 12.6, high, 2, [low, low], mode=PLUS, alphas=[0.13, 0.0])
            peak = max(level(i, (t - d / 80) % 1) - d * d * 0.0011 for d in range(22))
            pen.rect(x, floor - 4.5 - peak * 116, 7.6, 2, 0.8, 0xFFFFFF, 0.95, mode=PLUS)
        pen.rect_fade(0, floor + 0.4, W, 1.4, 0, [0x3FD8FF, 0xFFFFFF, 0xFF5CB8], True, PLUS, [0.7, 0.9, 0.7])
        pen.rect_fade(105, 7, 110, 50, 6, [0x1B1D40, 0x0E0F26])
        pen.rect_fade(111, 7, 98, 1.4, 0.7, [0x4FDCFF, 0xFF72C0], True)
        pen.rect_fade(111, 55.6, 98, 1.4, 0.7, [0x4FDCFF, 0xFF72C0], True)
        for x, w, name, color, at in ((7, 92, "CPU LOAD", 0x4FDCFF, 0), (221, 92, "GPU LOAD", 0xFF72C0, 1)):
            pen.rect_fade(x, 7, w, 50, 6, [0x20254C, 0x11132C], alphas=[0.9, 0.9])
            pen.rect(x + 0.5, 7.5, w - 1, 49, 6, color, 0.8, 1, mode=PLUS)
            pen.words(x + (9 if at == 0 else w - 9), 20.5, name, 11, color, 1, at)
    return draw, 6


def tunnel():
    """A flight through a tube of glowing panels."""
    rng, sides, rings = random.Random(8), 16, 32
    lit = [[rng.random() for _ in range(sides)] for _ in range(rings)]
    streaks = [(rng.uniform(0, TAU), rng.random(), rng.choice([1, 2]), rng.uniform(0.78, 0.96), rng.random() < 0.3) for _ in range(26)]

    def draw(pen, t):
        a = t * TAU
        pen.rect(0, 0, W, H, 0, 0x020510, 1)

        def spot(q, z, far=1.0):
            size = far * 13.5 / (z + 0.052)
            bend = z * z
            x, y = 160 + 20 * sin(a) * bend, 96 + 9 * sin(a + 1.3) * bend
            q += 0.2 * sin(a) + z * 1.1
            return x + cos(q) * size, y + sin(q) * size * 0.92

        for i in sorted(range(rings), key=lambda i: -((i - t * 8) % rings)):
            z0 = ((i - t * 8) % rings - 1) / rings  # One ring is already behind the viewer.
            z1 = min(1, z0 + 1 / rings * 0.93)
            fog, near = min(1, exp(-z0 * 2.6)), clamp(z0 * 14)
            for k in range(sides):
                q0, q1 = (k + 0.05) * TAU / sides, (k + 0.95) * TAU / sides
                quad = [spot(q0, z0), spot(q1, z0), spot(q1, z1), spot(q0, z1)]
                face = 0.5 + 0.5 * sin(q0 + 0.6)
                own = lit[i % 8][k]  # Eight rings go by in one loop.
                tone = blend(0x0D3C78, blend(0x050B18, 0x16335E, face * 0.7 + own * 0.3), fog)
                pen.fade(quad, quad[0], quad[2], [blend(tone, 0x7FC4FF, 0.16 * fog), tone, blend(tone, 0, 0.45)], [1, 1, 1])
                if z0 < 0.42:  # The panels close by have a frame, bolts and a groove.
                    zz, dq, dz = (z0 + z1) / 2, (q1 - q0) * 0.1, (z1 - z0) * 0.14
                    frame = [spot(q0 + dq, z0 + dz), spot(q1 - dq, z0 + dz), spot(q1 - dq, z1 - dz), spot(q0 + dq, z1 - dz)]
                    pen.line(frame, 0x5FA8F0, 0.42 * fog * near, 0.8, close=True)
                    for corner in frame:
                        pen.dot(*corner, 0.5 + 0.9 * fog, 0xBFE4FF, 0.6 * fog * near)
                if own > 0.8:
                    color = 0xE0409A if own > 0.93 else 0x25D0FF
                    pulse = 0.6 + 0.4 * sin(a + own * 40)
                    pen.fill(quad, color, (0.35 + 0.6 * pulse) * near * (0.35 + 0.65 * fog), PLUS)
                elif own > 0.45:
                    pen.line([spot(q0 + 0.08, (z0 + z1) / 2), spot(q1 - 0.08, (z0 + z1) / 2)], 0x55C8FF, 0.45 * near, 0.5 + 1.2 * fog)
            if i % 4 == 0:
                loop = [spot(k * TAU / 48, z0, 0.985) for k in range(48)]
                pen.line(loop, 0x8CECFF, near * (0.3 + 0.7 * fog), 0.6 + 2.6 * fog ** 2, close=True)
        for k in range(4):
            q = (k + 0.5) * TAU / 4
            for z in range(40):
                pen.line([spot(q, z / 40, 0.97), spot(q, (z + 1) / 40, 0.97)], 0xBFF4FF, clamp(z / 6) * 0.85, 0.5 + 2.2 * exp(-z / 9))
        x, y = spot(0, 1, 0)
        pen.glow(x, y, 64, 0x2FA8FF, 0.9)
        pen.glow(x, y, 15, 0xEFFBFF, 0.9)
        for q, start, speed, far, warm in streaks:
            z = 1 - (t * speed + start) % 1
            tail = min(1, z + 0.05 + 0.05 * (1 - z))
            pen.line([spot(q, z, far), spot(q, tail, far)], 0xFF9AD0 if warm else 0xE0FAFF, clamp(z * 10) * (1 - z) ** 0.8, 0.6 + 1.8 * exp(-z * 5))
        # Smoked glass for the clock, below where everything comes from.
        pen.rect(52, 168, 216, 66, 10, 0x02060F, 0.7, blur=8)
        pen.rect(52, 168, 216, 66, 10, 0x030814, 0.86)
        pen.rect_fade(52, 168, 216, 66, 10, [0x9BDCFF, 0x9BDCFF], mode=PLUS, alphas=[0.16, 0.0])
        pen.rect(52.5, 168.5, 215, 65, 10, 0x8CECFF, 0.8, 1.1, mode=PLUS)
        pen.line([(171, 180), (171, 222)], 0x8CECFF, 0.4, 0.9)
    return draw, 8


SCREENS = {"Circuit": circuit, "Reactor": reactor, "Memory": memory, "Monitor": monitor, "Data core": data_core,
           "Hex grid": hex_grid, "Radar": radar, "Wafer": wafer, "Spectrum": spectrum, "Tunnel": tunnel}


def picture(draw, t):
    """One moment, with the light spilling over as it does in a lens."""
    surface = skia.Surface(W * SCALE, H * SCALE)
    with surface as canvas:
        canvas.scale(SCALE, SCALE)
        draw(Pen(canvas), t)
        canvas.resetMatrix()
        sharp = surface.makeImageSnapshot()
        # Only what is bright spills, so that black stays black.
        bright = skia.ColorFilters.Matrix([1.5, 0, 0, 0, -0.5, 0, 1.5, 0, 0, -0.5, 0, 0, 1.5, 0, -0.5, 0, 0, 0, 1, 0])
        for sigma, alpha in ((4, 0.5), (16, 0.42)):
            blur = skia.ImageFilters.Blur(sigma, sigma, skia.TileMode.kClamp, skia.ImageFilters.ColorFilter(bright))
            canvas.drawImage(sharp, 0, 0, skia.SamplingOptions(), skia.Paint(ImageFilter=blur, BlendMode=PLUS, Alphaf=alpha))
        edge = skia.GradientShader.MakeRadial(skia.Point(W * SCALE / 2, H * SCALE / 2), W * SCALE * 0.66, [skia.Color(0, 0, 0, 0), skia.Color(0, 0, 0, 0), skia.Color(0, 0, 0, 120)], [0, 0.62, 1])
        canvas.drawRect(skia.Rect.MakeWH(W * SCALE, H * SCALE), skia.Paint(Shader=edge))
    return surface.makeImageSnapshot().resize(*SIZE, skia.SamplingOptions(skia.CubicResampler.Mitchell()))


def make(name, quality=44):
    draw, seconds = SCREENS[name]()
    n = round(seconds * FPS)
    with tempfile.TemporaryDirectory() as folder:
        files = [f"{folder}/{i:04}.png" for i in range(n)]
        for i, file in enumerate(files):
            picture(draw, i / n).save(file, skia.kPNG)
        out = ASSETS / f"samples/{name}.webp"
        subprocess.run(["img2webp", "-loop", "0", "-kmin", "0", "-kmax", "1", "-lossy", "-q", str(quality), "-m", "4",
                        "-d", str(1000 // FPS), *files, "-o", str(out)], check=True, capture_output=True)
        print(f"{name}: {n} pictures, {out.stat().st_size // 1024} KB")


if __name__ == "__main__":
    for name in sys.argv[1:] or SCREENS:
        make(name)
