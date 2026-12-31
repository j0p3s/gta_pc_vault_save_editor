# SPDX-License-Identifier: GPL-3.0-only
# Draws the app icon (original art): python assets/icon.py
from pathlib import Path
from PIL import Image, ImageDraw

S = 1024
here = Path(__file__).parent

def lerp(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))

img = Image.new("RGBA", (S, S))
d = ImageDraw.Draw(img)
for y in range(S):  # dusk sky
    t = y / S
    c = lerp((38, 14, 74), (255, 70, 150), t / 0.6) if t < 0.6 else lerp((255, 70, 150), (255, 170, 70), (t - 0.6) / 0.4)
    d.line([(0, y), (S, y)], fill=c)
d.ellipse([212, 250, 812, 850], fill=(255, 214, 110))  # sun
for i, y in enumerate(range(600, 760, 46)):  # sun stripes
    d.rectangle([150, y, 874, y + 10 + i * 5], fill=lerp((255, 90, 140), (255, 160, 80), i / 3))
night = (24, 16, 46)
d.rectangle([0, 760, S, S], fill=night)

# palm: tapered curved trunk and drooping fronds
for i in range(61):
    t = i / 60
    x, y, r = 170 + 110 * t * t, 800 - 540 * t, 34 - 18 * t
    d.ellipse([x - r, y - r, x + r, y + r], fill=night)
cx, cy = 280, 260
for dx, dy, lift in [(-250, 70, 150), (-190, -130, 90), (30, -200, 40), (230, -110, 100), (270, 110, 160), (-120, 170, 120)]:
    pts = [(cx + dx * t, cy + dy * t - lift * 4 * t * (1 - t), 46 * (1 - t) ** 0.6) for t in (i / 30 for i in range(31))]
    d.polygon([(x, y - w * 0.4) for x, y, w in pts] + [(x, y + w) for x, y, w in reversed(pts)], fill=night)

# vault dial
def ring(cx, cy, r, fill):
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=fill)

vx, vy = 680, 690
ring(vx, vy, 240, night)
ring(vx, vy, 210, (80, 230, 220))
ring(vx, vy, 168, night)
for dx, dy in [(1, 0), (0, 1), (0.707, 0.707), (0.707, -0.707)]:
    d.line([(vx - dx * 150, vy - dy * 150), (vx + dx * 150, vy + dy * 150)], fill=(255, 79, 163), width=34)
ring(vx, vy, 66, (255, 214, 110))
ring(vx, vy, 26, night)

mask = Image.new("L", (S, S))
ImageDraw.Draw(mask).rounded_rectangle([0, 0, S - 1, S - 1], radius=220, fill=255)
img.putalpha(mask)
big = img.resize((256, 256), Image.LANCZOS)
big.save(here / "icon.png")
big.save(here / "icon.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
