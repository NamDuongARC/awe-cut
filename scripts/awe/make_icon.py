#!/usr/bin/env python3
"""AWE Cut's icon: scissors cutting a strip of film, in the colours of AWE
Creative Studio's icon (Blue Sapphire, Dark Cyan, Honey Gold).

The drawings are assets/brand/awecut/*.svg, each beside a 1024 px PNG of
itself, square and full-bleed. This script rounds the corners and writes every
size the builds point at, under the names they already use:

    python3 scripts/awe/make_icon.py

awecut-small is the same picture without the film's holes and with heavier
scissors; it is the one used at 32 px and under. After changing an SVG, render
its PNG again at 1024 px first (any SVG renderer with filter support will do).
"""

from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
BRAND = ROOT / "assets" / "brand" / "awecut"
ICONS = ROOT / "assets" / "icons"
SIZES = [512, 256, 128, 64, 32, 16]
SMALL = 32  # the largest size drawn from awecut-small


def framed(source: Image.Image, body: int, radius: int) -> Image.Image:
    """`source` shrunk to a rounded `body` px square centred on 1024 clear px."""
    over = 4  # the corners are drawn large and shrunk, so that they are smooth
    mask = Image.new("L", (body * over, body * over), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        [0, 0, body * over - 1, body * over - 1], radius=radius * over, fill=255
    )
    art = source.convert("RGB").resize((body, body), Image.LANCZOS)
    out = Image.new("RGBA", (1024, 1024), (0, 0, 0, 0))
    pad = (1024 - body) // 2
    out.paste(art, (pad, pad), mask.resize((body, body), Image.LANCZOS))
    return out


def main() -> None:
    full = Image.open(BRAND / "awecut.png")
    small = Image.open(BRAND / "awecut-small.png")

    def drawn(size: int, body: int, radius: int) -> Image.Image:
        source = small if size <= SMALL else full
        return framed(source, body, radius).resize((size, size), Image.LANCZOS)

    # Windows, Linux and the window itself: nearly to the edge.
    edge = {size: drawn(size, 992, 200) for size in [*SIZES, 48, 24]}
    for size in SIZES:
        edge[size].save(ICONS / f"concat_logo_{size}.png", optimize=True)
    edge[512].save(ROOT / "assets" / "concat_logo_512.png", optimize=True)
    ico = [256, 128, 64, 48, 32, 24, 16]
    edge[256].save(
        ICONS / "concat.ico",
        sizes=[(n, n) for n in ico],
        append_images=[edge[n] for n in ico[1:]],
    )

    # macOS: Apple's grid, an 824 px body with room around it for the shadow.
    mac = ICONS / "mac"
    mac.mkdir(exist_ok=True)
    for size in [1024, *SIZES]:
        drawn(size, 824, 185).save(mac / f"awecut_{size}.png", optimize=True)
    print("icons written")


if __name__ == "__main__":
    main()
