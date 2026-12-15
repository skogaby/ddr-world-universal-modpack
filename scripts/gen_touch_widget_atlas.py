#!/usr/bin/env python3
"""Generate the touch-controls widget atlas (design R42, Step 15).

The mod-drawn touch widgets (versus CONTINUE on the results screen, and the
later payment CONFIRM, touch pad, operator pad and BACK widgets) are drawn
from this atlas on the touch-widget topmost emitter
(`src/mods/touch_controls/widgets.rs`):

  bodies  three rounded button bodies drawn 9-sliced to any size:
          primary (bright, the action), secondary (quiet), key (keycap)
  white   a solid white cell (the pressed flash, tinted by vertex alpha)
  labels  every label the planned widgets use, baked in (a TextWidget would
          draw below the topmost button bodies): CONTINUE, CONFIRM, BACK,
          CANCEL, CLEAR, ENTER, INSERT CARD, 0-9, 00, START, the training
          pad's A / B / RESET and four arrows; white
          with a dark outline, each with its width/height aspect

Outputs:
  data_mods/touch_controls/touch_widget_atlas.png  (loaded at runtime)
  src/mods/touch_controls/widget_atlas.rs          (generated UV table)

Deterministic: same inputs => same bytes. Rerun after editing and commit
both outputs; never edit the outputs by hand.

Usage: python3 scripts/gen_touch_widget_atlas.py
"""

from __future__ import annotations

from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

SCRIPT_DIR = Path(__file__).resolve().parent
REPO = SCRIPT_DIR.parent
FONT_PATH = SCRIPT_DIR / "fonts" / "InclusiveSans-Bold.ttf"
# The PNG basename MUST equal the runtime texture stem (the engine's
# loose-PNG loader registers the texture under the file's basename).
ATLAS_PNG = REPO / "data_mods" / "touch_controls" / "touch_widget_atlas.png"
ATLAS_RS = REPO / "src" / "mods" / "touch_controls" / "widget_atlas.rs"

ATLAS_W, ATLAS_H = 1024, 512
SS = 4  # supersampling factor
PAD = 2  # transparent gutter around every cell

BODY = 96  # body cell px (square)
BODY_RADIUS = 30  # corner radius in the cell
BODY_INSET = 36  # 9-slice corner size in the cell (> radius + border)
WHITE = 8

LABEL_H = 64  # label cell height px
FONT_PX = 46
OUTLINE_PX = 4

LABELS = [
    ("CONTINUE", "CONTINUE"),
    ("CONFIRM", "CONFIRM"),
    ("BACK", "BACK"),
    ("CANCEL", "CANCEL"),
    ("CLEAR", "CLEAR"),
    ("ENTER", "ENTER"),
    ("INSERT_CARD", "INSERT CARD"),
    ("DOUBLE_ZERO", "00"),
] + [(f"DIGIT_{d}", str(d)) for d in range(10)] + [
    ("START", "START"),
    ("A", "A"),
    ("B", "B"),
    ("RESET", "RESET"),
]
ARROWS = ["UP", "DOWN", "LEFT", "RIGHT"]
# Labels added later, packed after the arrows (earlier cells keep their place).
EXTRA_LABELS = [
    ("HIDE", "HIDE"),
]

# Body styles: (top colour, bottom colour, border colour, highlight alpha).
BODIES = {
    "PRIMARY": ((255, 196, 64, 255), (226, 112, 24, 255), (70, 30, 6, 255), 110),
    "SECONDARY": ((92, 104, 128, 255), (44, 50, 66, 255), (12, 14, 20, 255), 70),
    "KEY": ((70, 72, 78, 255), (30, 31, 35, 255), (6, 6, 8, 255), 60),
}


def body_cell(top, bottom, border, gloss) -> Image.Image:
    size = BODY * SS
    r = BODY_RADIUS * SS
    bw = 3 * SS
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    # Border (outer rounded rect).
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, size - 1, size - 1], radius=r, fill=255)
    img.paste(Image.new("RGBA", (size, size), border), (0, 0), mask)
    # Gradient face.
    face = Image.new("RGBA", (size, size))
    px = face.load()
    for y in range(size):
        t = y / (size - 1)
        c = tuple(round(top[i] + (bottom[i] - top[i]) * t) for i in range(4))
        for x in range(size):
            px[x, y] = c
    fmask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(fmask).rounded_rectangle(
        [bw, bw, size - 1 - bw, size - 1 - bw], radius=r - bw, fill=255
    )
    img.paste(face, (0, 0), fmask)
    # Gloss on the upper half.
    gl = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    gd = ImageDraw.Draw(gl)
    gd.rounded_rectangle(
        [bw * 2, bw * 2, size - 1 - bw * 2, size // 2],
        radius=r - bw * 2,
        fill=(255, 255, 255, gloss),
    )
    gl = gl.filter(ImageFilter.GaussianBlur(2 * SS))
    img = Image.alpha_composite(img, Image.composite(gl, Image.new("RGBA", gl.size), fmask))
    return img.resize((BODY, BODY), Image.LANCZOS)


def outlined(draw_fn, w: int, h: int) -> Image.Image:
    """Render a white shape with a dark outline: `draw_fn(draw, fill)`."""
    big = (w * SS, h * SS)
    shape = Image.new("L", big, 0)
    draw_fn(ImageDraw.Draw(shape), 255)
    outline = shape.filter(ImageFilter.MaxFilter(2 * OUTLINE_PX * SS + 1))
    outline = outline.filter(ImageFilter.GaussianBlur(SS))
    img = Image.new("RGBA", big, (0, 0, 0, 0))
    img.paste(Image.new("RGBA", big, (12, 12, 16, 235)), (0, 0), outline)
    img.paste(Image.new("RGBA", big, (255, 255, 255, 255)), (0, 0), shape)
    return img.resize((w, h), Image.LANCZOS)


def text_cell(text: str, font: ImageFont.FreeTypeFont) -> Image.Image:
    big_font = font.font_variant(size=FONT_PX * SS)
    l, t, r, b = big_font.getbbox(text)
    margin = (OUTLINE_PX + 4) * SS
    w = (r - l + 2 * margin + SS - 1) // SS
    h = LABEL_H

    def draw(d, fill):
        y = (h * SS - (b - t)) / 2 - t
        d.text((margin - l, y), text, font=big_font, fill=fill)

    return outlined(draw, w, h)


def arrow_cell(direction: str) -> Image.Image:
    s = LABEL_H
    k = SS
    m = (OUTLINE_PX + 10) * k
    full = s * k
    pts = {
        "UP": [(full / 2, m), (full - m, full - m), (m, full - m)],
        "DOWN": [(m, m), (full - m, m), (full / 2, full - m)],
        "LEFT": [(m, full / 2), (full - m, m), (full - m, full - m)],
        "RIGHT": [(m, m), (full - m, full / 2), (m, full - m)],
    }[direction]
    return outlined(lambda d, fill: d.polygon(pts, fill=fill), s, s)


class Packer:
    def __init__(self, atlas: Image.Image):
        self.atlas = atlas
        self.x = PAD
        self.y = PAD
        self.row_h = 0

    def put(self, cell: Image.Image) -> tuple[int, int, int, int]:
        w, h = cell.size
        if self.x + w + PAD > ATLAS_W:
            self.x = PAD
            self.y += self.row_h + PAD
            self.row_h = 0
        if self.y + h + PAD > ATLAS_H:
            raise SystemExit("atlas full")
        self.atlas.paste(cell, (self.x, self.y))
        at = (self.x, self.y, w, h)
        self.x += w + PAD
        self.row_h = max(self.row_h, h)
        return at


def uv(x: int, y: int, w: int, h: int) -> str:
    return (
        f"[{x / ATLAS_W:.6}, {y / ATLAS_H:.6}, "
        f"{(x + w) / ATLAS_W:.6}, {(y + h) / ATLAS_H:.6}]"
    )


def main() -> None:
    font = ImageFont.truetype(str(FONT_PATH), FONT_PX)
    atlas = Image.new("RGBA", (ATLAS_W, ATLAS_H), (0, 0, 0, 0))
    pk = Packer(atlas)
    out = [
        "//! GENERATED by scripts/gen_touch_widget_atlas.py -- do not edit.",
        "//! Normalized UV rects (u0, v0, u1, v1) into the touch widget atlas;",
        "//! labels carry their width / height aspect.",
        "",
        "/// Atlas texture name stem — MUST equal the PNG basename (the",
        "/// engine's PngFileCallback registers textures under it).",
        f'pub const ATLAS_STEM: &str = "{ATLAS_PNG.stem}";',
        "/// Atlas path relative to the game working directory.",
        f'pub const ATLAS_PATH: &str = "./data_mods/touch_controls/{ATLAS_PNG.name}";',
        "",
        "/// The 9-slice corner of a body cell, in UV units (u, v).",
        f"pub const BODY_INSET: (f32, f32) = ({BODY_INSET / ATLAS_W:.6}, {BODY_INSET / ATLAS_H:.6});",
        "",
    ]
    for name, style in BODIES.items():
        x, y, w, h = pk.put(body_cell(*style))
        out.append(f"pub const BODY_{name}: [f32; 4] = {uv(x, y, w, h)};")
    white = Image.new("RGBA", (WHITE, WHITE), (255, 255, 255, 255))
    x, y, w, h = pk.put(white)
    # Sample the middle of the white cell only (no bilinear bleed).
    out.append("/// Solid white (the pressed flash).")
    out.append(f"pub const WHITE: [f32; 4] = {uv(x + 2, y + 2, w - 4, h - 4)};")
    out.append("")
    pk.x = PAD
    pk.y += pk.row_h + PAD
    pk.row_h = 0
    for name, text in LABELS:
        x, y, w, h = pk.put(text_cell(text, font))
        out.append(f"pub const LABEL_{name}: ([f32; 4], f32) = ({uv(x, y, w, h)}, {w / h:.6});")
    for name in ARROWS:
        x, y, w, h = pk.put(arrow_cell(name))
        out.append(f"pub const LABEL_{name}: ([f32; 4], f32) = ({uv(x, y, w, h)}, {w / h:.6});")
    for name, text in EXTRA_LABELS:
        x, y, w, h = pk.put(text_cell(text, font))
        out.append(f"pub const LABEL_{name}: ([f32; 4], f32) = ({uv(x, y, w, h)}, {w / h:.6});")
    out.append("")
    out.append("/// The digit labels by value.")
    out.append("pub const DIGITS: [([f32; 4], f32); 10] = [")
    out.append("    " + ", ".join(f"LABEL_DIGIT_{d}" for d in range(10)) + ",")
    out.append("];")
    out.append("")
    ATLAS_PNG.parent.mkdir(parents=True, exist_ok=True)
    atlas.save(ATLAS_PNG, optimize=False)
    print(f"wrote {ATLAS_PNG.relative_to(REPO)} ({ATLAS_W}x{ATLAS_H})")
    ATLAS_RS.write_text("\n".join(out))
    print(f"wrote {ATLAS_RS.relative_to(REPO)}")


if __name__ == "__main__":
    main()
