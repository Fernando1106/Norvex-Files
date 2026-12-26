"""Writes the program's logo files from tools/norvex/logo.png (the dragon, about 1200 px, transparent):
rustyfiles.ico, rustyfiles.png, rustyfiles.svg and rustyfiles-small.svg in crates/rf-app/assets, and the wordmark.
The files keep the original's names, so that taking a new version of it touches less. Used instead of tools/make_icon.py,
which draws the icon from a vector logo; ours is a picture, so the SVG files only carry it.

    python tools/norvex/make_logo.py      (needs Pillow, numpy and fonttools)
"""
import base64
import io
import pathlib
import subprocess
import sys

import numpy as np
from PIL import Image, ImageFilter

HERE = pathlib.Path(__file__).resolve().parent
ASSETS = HERE.parents[1] / "crates" / "rf-app" / "assets"
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]


def scaled(logo, size):
    """The logo at `size`, a little sharpened where the detail gets lost."""
    a = np.asarray(logo).astype(np.float32) / 255
    # the colours weighted by the alpha, or the transparent pixels' colour would leak into the edge
    parts = [Image.fromarray(a[..., c] * a[..., 3]) for c in range(3)] + [Image.fromarray(a[..., 3])]
    r, g, b, alpha = (np.asarray(p.resize((size, size), Image.LANCZOS)) for p in parts)
    alpha = alpha.clip(0, 1)
    rgb = np.dstack([r, g, b]) / np.maximum(alpha, 1e-3)[..., None]
    out = Image.fromarray((np.dstack([rgb, alpha]).clip(0, 1) * 255).round().astype("uint8"), "RGBA")
    if size <= 48:
        strength = 90 if size <= 24 else 60
        sharp = out.convert("RGB").filter(ImageFilter.UnsharpMask(radius=0.8, percent=strength, threshold=0))
        out = Image.merge("RGBA", (*sharp.split(), out.getchannel("A")))
    return out


def svg(logo, size, what):
    data = io.BytesIO()
    scaled(logo, size).save(data, "PNG", optimize=True)
    picture = base64.b64encode(data.getvalue()).decode()
    return (
        f"<!-- Norvex Files logo{what}. Made by tools/norvex/make_logo.py from tools/norvex/logo.png -->\n"
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1000">'
        f'<image width="1000" height="1000" href="data:image/png;base64,{picture}"/></svg>\n'
    )


def main():
    logo = Image.open(HERE / "logo.png").convert("RGBA")
    images = [scaled(logo, s) for s in SIZES]
    # plain BMP frames, as tools/make_icon.py: every Windows API and tool reads them
    images[-1].save(ASSETS / "rustyfiles.ico", sizes=[(s, s) for s in SIZES], append_images=images[:-1], bitmap_format="bmp")
    images[-1].save(ASSETS / "rustyfiles.png", optimize=True)
    (ASSETS / "rustyfiles.svg").write_text(svg(logo, 256, ""), encoding="utf-8", newline="\n")
    (ASSETS / "rustyfiles-small.svg").write_text(svg(logo, 128, ", for small badges"), encoding="utf-8", newline="\n")
    subprocess.run([sys.executable, str(HERE.parent / "make_wordmark.py")], check=True)


if __name__ == "__main__":
    main()
