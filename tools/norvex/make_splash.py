"""Makes the picture the installer and the updater show, in crates/rf-app/assets: splash.gif (Velopack's Setup.exe, 520 x 300,
15 frames a second) and splash.webp (the update window, twice the size, 30 a second). The original's composition (dots, a line
of light, the logo beside the name) with our logo and colours. The loop is seamless: everything moves by whole turns.

    python tools/norvex/make_splash.py      (needs Pillow and numpy)
"""
import math
import pathlib

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = pathlib.Path(__file__).resolve().parent
ASSETS = HERE.parents[1] / "crates" / "rf-app" / "assets"
W, H, FRAMES, FPS = 1040, 600, 108, 30
BLUE = np.array([0x12, 0xB5, 0xF0], np.float32) / 255
LOGO, LOGO_AT = 372, (82, 114)


def light(mask, radius):
    return np.asarray(mask.filter(ImageFilter.GaussianBlur(radius)), np.float32) / 255


def main():
    yy, xx = np.mgrid[:H, :W].astype(np.float32)
    base = np.zeros((H, W, 3), np.float32) + np.array([5, 7, 10], np.float32) / 255
    dots = Image.new("L", (W, H))
    d = ImageDraw.Draw(dots)
    for y in range(20, H, 40):
        for x in range(20, W, 40):
            d.ellipse((x - 1, y - 1, x + 1, y + 1), fill=255)
    base += (np.asarray(dots, np.float32) / 255 * 0.13)[..., None]

    # the line of light, behind the logo and the name
    curve = [(x, 300 - 165 * math.tanh((x - 620) / 330) + 14 * math.sin(x / 95)) for x in range(-20, W + 21, 4)]
    line = Image.new("L", (W, H))
    ImageDraw.Draw(line).line(curve, fill=255, width=3, joint="curve")
    line_core, line_glow = light(line, 0.8), light(line, 9)

    logo = Image.open(HERE / "logo.png").convert("RGBA").resize((LOGO, LOGO), Image.LANCZOS)
    full = Image.new("RGBA", (W, H))
    full.paste(logo, LOGO_AT)
    logo_rgb, logo_a = np.asarray(full, np.float32)[..., :3] / 255, np.asarray(full, np.float32)[..., 3:] / 255
    halo = light(full.getchannel("A"), 42)[..., None] * BLUE

    text = Image.new("RGBA", (W, H))
    d = ImageDraw.Draw(text)
    font = ImageFont.truetype(str(ASSETS / "fonts" / "BricolageGrotesque96pt-SemiBold.otf"), 94)
    x = 506
    for word, colour in (("Norvex", "#f2f0ec"), ("Files", "#12b5f0")):
        d.text((x, 300), word, font=font, fill=colour, anchor="lm")
        x += font.getlength(word) + 15
    assert x < W - 10, x
    text_rgb, text_a = np.asarray(text, np.float32)[..., :3] / 255, np.asarray(text, np.float32)[..., 3:] / 255
    # the line fades where the name stands, so that the letters stay clear
    clear = 1 - 0.75 * np.clip(light(text.getchannel("A"), 26) * 2.2, 0, 1)

    frames = []
    for i in range(FRAMES):
        t = i / FRAMES
        breath = 0.5 - 0.5 * math.cos(2 * math.pi * t)
        # two sparks along the line, half a turn apart and off screen at both ends: one is always on its way, so that no two frames
        # are the same (WebP would join them into one long one, and the window would stand still)
        run = sum(np.exp(-(((xx / W - (u % 1 * 1.6 - 0.3)) / 0.10) ** 2)) for u in (t, t + 0.5))
        f = base + ((line_core * (0.35 + 0.65 * run) + line_glow * (0.5 + 1.6 * run)) * clear)[..., None] * BLUE
        f = f + halo * (0.28 + 0.30 * breath)
        f = f * (1 - logo_a) + logo_rgb * logo_a * (0.94 + 0.08 * breath)
        across = (xx - LOGO_AT[0] + (yy - LOGO_AT[1]) * 0.45) / LOGO  # a sheen over the logo in the loop's middle
        sheen = np.exp(-(((across - (t * 3.4 - 0.95)) / 0.11) ** 2))[..., None]
        f = f + sheen * logo_a * logo_rgb * 0.75
        f = f * (1 - text_a) + text_rgb * text_a
        frames.append(Image.fromarray((f.clip(0, 1) * 255).round().astype("uint8")))

    frames[0].save(ASSETS / "splash.webp", save_all=True, append_images=frames[1:], duration=[33, 33, 34] * (FRAMES // 3), loop=0, quality=82, method=4)
    small = [f.resize((W // 2, H // 2), Image.LANCZOS) for f in frames[::2]]
    # one palette for all, made from frames across the loop, or the colours would flicker
    sheet = Image.new("RGB", (W // 2, H // 2 * 6))
    for k in range(6):
        sheet.paste(small[k * len(small) // 6], (0, k * H // 2))
    palette = sheet.quantize(128, method=Image.Quantize.MEDIANCUT)
    gif = [f.quantize(palette=palette, dither=Image.Dither.NONE) for f in small]
    gif[0].save(ASSETS / "splash.gif", save_all=True, append_images=gif[1:], duration=70, loop=0, optimize=False)
    for name in ("splash.webp", "splash.gif"):
        print(name, (ASSETS / name).stat().st_size)


if __name__ == "__main__":
    main()
