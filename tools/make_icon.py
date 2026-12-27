#!/usr/bin/env python3
"""Regenerates the icon files in assets/ from the geometry below.

Only needed when the design changes; the results are committed, so a normal build
does not run this script. Requires Pillow and NumPy.
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ASSETS = Path(__file__).resolve().parent.parent / "assets"
CANVAS = 256
ICO_SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256)

# A ring, the O of "oxide": copper on the left half, patina on the right half.
CENTRE = CANVAS / 2
OUTER = 120
INNER = 62

# Vertical gradients as (offset, colour). The copper turns green towards the bottom,
# where the halves meet.
COPPER = [(0.0, "#F0A576"), (0.42, "#C8703F"), (0.68, "#8F7355"), (1.0, "#2F8576")]
PATINA = [(0.0, "#8CE8D0"), (0.5, "#46BCA3"), (1.0, "#1F7A6C")]


def rgb(value: str) -> tuple[int, int, int]:
    return tuple(int(value[i : i + 2], 16) for i in (1, 3, 5))


def gradient(stops: list[tuple[float, str]], size: int) -> Image.Image:
    """Gradient over the height of the ring, matching the SVG's userSpaceOnUse axis."""
    top, bottom = CENTRE - OUTER, CENTRE + OUTER
    y = ((np.arange(size) + 0.5) * CANVAS / size - top) / (bottom - top)
    offsets = [offset for offset, _ in stops]
    channels = [np.interp(y, offsets, [rgb(c)[i] for _, c in stops]) for i in range(3)]
    column = np.stack(channels, axis=1).round().astype(np.uint8)
    return Image.fromarray(np.repeat(column[:, None, :], size, axis=1), "RGB")


def render(size: int) -> Image.Image:
    big = size * max(4, 2048 // size)
    scale = big / CANVAS
    image = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    ring = Image.new("L", (big, big), 0)
    draw = ImageDraw.Draw(ring)
    for radius, fill in ((OUTER, 255), (INNER, 0)):
        edges = [(CENTRE - radius) * scale] * 2 + [(CENTRE + radius) * scale - 1] * 2
        draw.ellipse(edges, fill=fill)
    for left, stops in ((0, COPPER), (big // 2, PATINA)):
        half = (left, 0, left + big // 2, big)
        image.paste(gradient(stops, big).crop(half), half, ring.crop(half))
    # Resize with premultiplied alpha so transparent black does not darken the edges.
    return image.convert("RGBa").resize((size, size), Image.Resampling.BOX).convert("RGBA")


def svg() -> str:
    def stops(values: list[tuple[float, str]]) -> str:
        return "".join(f'<stop offset="{o}" stop-color="{c}"/>' for o, c in values)

    def half(sweep: int) -> str:
        """Half ring from the top to the bottom; sweep 0 is the left side."""
        c = f"{CENTRE:g}"
        return (
            f"M{c} {CENTRE - OUTER:g}A{OUTER} {OUTER} 0 0 {sweep} {c} {CENTRE + OUTER:g}"
            f"V{CENTRE + INNER:g}A{INNER} {INNER} 0 0 {1 - sweep} {c} {CENTRE - INNER:g}Z"
        )

    axis = f'gradientUnits="userSpaceOnUse" x1="0" x2="0" y1="{CENTRE - OUTER:g}" y2="{CENTRE + OUTER:g}"'
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {CANVAS} {CANVAS}">\n'
        "  <title>nvoxide</title>\n"
        f'  <defs><linearGradient id="c" {axis}>{stops(COPPER)}</linearGradient>\n'
        f'  <linearGradient id="p" {axis}>{stops(PATINA)}</linearGradient></defs>\n'
        f'  <path d="{half(0)}" fill="url(#c)"/>\n'
        f'  <path d="{half(1)}" fill="url(#p)"/>\n'
        "</svg>\n"
    )


def main() -> None:
    frames = [render(size) for size in ICO_SIZES]
    frames[-1].save(ASSETS / "nvoxide.png", optimize=True)
    frames[-1].save(
        ASSETS / "nvoxide.ico",
        sizes=[(size, size) for size in ICO_SIZES],
        append_images=frames[:-1],
    )
    (ASSETS / "nvoxide.svg").write_text(svg(), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
