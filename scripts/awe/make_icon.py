#!/usr/bin/env python3
"""AWE Cut's placeholder icon, until the design team draws the real one.

A teal (#008b88, AWE's colour) rounded square with "AWE" over "CUT" in
white; at 32 px and under, where two lines cannot be read, a single "A".
It overwrites the files the build already points at, so no build script
has to change:

    python3 scripts/awe/make_icon.py

When the real icon exists, put its 512 px PNG at assets/concat_logo_512.png
and run scripts/generate-icons.sh instead (then rebuild concat.ico).
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
TEAL = (0, 139, 136, 255)
WHITE = (255, 255, 255, 255)
FONT = "/System/Library/Fonts/Supplemental/Arial Bold.ttf"
SIZES = [512, 256, 128, 64, 32, 16]


def centred(draw, box_w, y, text, font):
    left, top, right, bottom = draw.textbbox((0, 0), text, font=font)
    draw.text(((box_w - (right - left)) / 2 - left, y - top), text, font=font, fill=WHITE)
    return bottom - top


def icon(size: int) -> Image.Image:
    scale = 4  # draw large, shrink smooth
    s = size * scale
    image = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    inset = round(s * 0.04)
    draw.rounded_rectangle([inset, inset, s - inset, s - inset], radius=round(s * 0.22), fill=TEAL)
    if size <= 32:
        font = ImageFont.truetype(FONT, round(s * 0.62))
        left, top, right, bottom = draw.textbbox((0, 0), "A", font=font)
        centred(draw, s, (s - (bottom - top)) / 2, "A", font)
    else:
        big = ImageFont.truetype(FONT, round(s * 0.30))
        small = ImageFont.truetype(FONT, round(s * 0.17))
        gap = s * 0.06
        h_big = draw.textbbox((0, 0), "AWE", font=big)
        h_small = draw.textbbox((0, 0), "CUT", font=small)
        total = (h_big[3] - h_big[1]) + gap + (h_small[3] - h_small[1])
        y = (s - total) / 2
        y += centred(draw, s, y, "AWE", big) + gap
        centred(draw, s, y, "CUT", small)
    return image.resize((size, size), Image.LANCZOS)


def main() -> None:
    icons = ROOT / "assets" / "icons"
    made = {size: icon(size) for size in SIZES}
    for size, image in made.items():
        image.save(icons / f"concat_logo_{size}.png")
    made[512].save(ROOT / "assets" / "concat_logo_512.png")
    made[256].save(icons / "concat.ico", sizes=[(n, n) for n in (256, 128, 64, 48, 32, 16)])
    print("icons written")


if __name__ == "__main__":
    main()
