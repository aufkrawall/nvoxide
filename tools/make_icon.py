#!/usr/bin/env python3
"""Regenerates the icon files in assets/ from the geometry below.

Only needed when the design changes; the results are committed, so a normal build
does not run this script. Requires Pillow and NumPy.
"""
import math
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


# The small icons of the profile and settings lists, drawn on a 64 x 64 canvas.
SMALL = 64
SMALL_SCALE = 16


class Sketch:
    """Draws with antialiasing by rendering larger and scaling down."""

    def __init__(self, colour: str) -> None:
        self.mask = Image.new("L", (SMALL * SMALL_SCALE,) * 2, 0)
        self.draw = ImageDraw.Draw(self.mask)
        self.colour = rgb(colour)

    def ellipse(self, cx: float, cy: float, rx: float, ry: float, fill: int = 255) -> None:
        box = [(cx - rx), (cy - ry), (cx + rx), (cy + ry)]
        self.draw.ellipse([v * SMALL_SCALE for v in box], fill=fill)

    def ring(self, cx: float, cy: float, rx: float, ry: float, width: float) -> None:
        box = [(cx - rx), (cy - ry), (cx + rx), (cy + ry)]
        self.draw.ellipse([v * SMALL_SCALE for v in box], outline=255, width=round(width * SMALL_SCALE))

    def box(self, x0: float, y0: float, x1: float, y1: float, radius: float, fill: int = 255) -> None:
        box = [v * SMALL_SCALE for v in (x0, y0, x1, y1)]
        self.draw.rounded_rectangle(box, radius=radius * SMALL_SCALE, fill=fill)

    def polygon(self, points: list[tuple[float, float]]) -> None:
        self.draw.polygon([(x * SMALL_SCALE, y * SMALL_SCALE) for x, y in points], fill=255)

    def save(self, name: str) -> None:
        image = Image.new("RGBA", (SMALL, SMALL), self.colour + (0,))
        image.putalpha(self.mask.resize((SMALL, SMALL), Image.Resampling.BOX))
        image.save(ASSETS / name, optimize=True)


def small_icons() -> None:
    # Global profile: a globe with its equator, two parallels and a meridian.
    globe = Sketch("#3FA3F5")
    globe.ring(32, 32, 28, 28, 5)
    globe.ring(32, 32, 13, 28, 4.5)
    globe.box(5, 29.75, 59, 34.25, 0)
    globe.box(9, 17, 55, 21, 0)
    globe.box(9, 43, 55, 47, 0)
    globe.save("icon_globe.png")

    # Set by the user: head and shoulders.
    person = Sketch("#FFFFFF")
    person.ellipse(32, 19, 13, 13)
    person.box(8, 37, 56, 80, 21)
    person.save("icon_person.png")

    # Not set: a gear with eight teeth.
    gear = Sketch("#A9B2C3")
    for tooth in range(8):
        angle = tooth * math.pi / 4
        across, along = (-math.sin(angle), math.cos(angle)), (math.cos(angle), math.sin(angle))
        gear.polygon(
            [
                (32 + along[0] * r + across[0] * w, 32 + along[1] * r + across[1] * w)
                for r, w in ((16, -7.5), (29, -5), (29, 5), (16, 7.5))
            ]
        )
    gear.ellipse(32, 32, 21, 21)
    gear.ellipse(32, 32, 10, 10, fill=0)
    gear.save("icon_gear.png")

    # Predefined by the driver: a chip.
    chip = Sketch("#76B900")
    for offset in (22, 32, 42):
        chip.box(offset - 2.5, 4, offset + 2.5, 60, 2)
        chip.box(4, offset - 2.5, 60, offset + 2.5, 2)
    chip.box(11, 11, 53, 53, 6)
    chip.box(18, 18, 46, 46, 3, fill=0)
    chip.box(25, 25, 39, 39, 2)
    chip.save("icon_predefined.png")


def main() -> None:
    small_icons()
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
