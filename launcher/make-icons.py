# Draws every Open Catbox icon, and the README's name, from the Cinzel font the launcher ships.
# Run from the repo root: python launcher/make-icons.py  (needs: pip install pillow fonttools brotli)
import io
from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
BG = (36, 24, 26)  # the menu panel's dark maroon
BLUE = (62, 123, 255)  # blue truth
RED = (255, 46, 46)  # the menu's selected row, red truth

# Cinzel is a variable woff2: take its bold as a plain font PIL can draw
var = TTFont(ROOT / "launcher/ui/fonts/Cinzel.woff2")
var.flavor = None
bold = io.BytesIO()
instancer.instantiateVariableFont(var, {"wght": 700}).save(bold)


def font(size):
    bold.seek(0)
    return ImageFont.truetype(bold, size)


def letters(n, bg):
    """The blue O and the red C, centred on an n×n square (transparent when bg is None)."""
    s = n * 4  # drawn at 4x and shrunk, for smooth edges
    im = Image.new("RGBA", (s, s), (bg or BG) + ((255,) if bg else (0,)))
    d = ImageDraw.Draw(im)
    f = font(round(s * 0.5))
    wo = d.textlength("O", font=f)
    tuck = s * 0.04  # the C sits a little into the O's space
    w = wo + d.textlength("C", font=f) - tuck
    top, bottom = d.textbbox((0, 0), "OC", font=f)[1::2]
    x, y = (s - w) / 2, (s - (bottom - top)) / 2 - top
    d.text((x, y), "O", font=f, fill=BLUE)
    d.text((x + wo - tuck, y), "C", font=f, fill=RED)
    return im.resize((n, n), Image.LANCZOS)


def masked(im, shape):
    n = im.width
    m = Image.new("L", (n * 4, n * 4), 0)
    d = ImageDraw.Draw(m)
    box = (0, 0, n * 4 - 1, n * 4 - 1)
    if shape == "circle":
        d.ellipse(box, fill=255)
    else:
        d.rounded_rectangle(box, round(n * 0.18) * 4, fill=255)
    im = im.copy()
    im.putalpha(m.resize((n, n), Image.LANCZOS))
    return im


# Desktop (Tauri bundle)
icons = ROOT / "launcher/icons"
for name, n in [("32x32.png", 32), ("128x128.png", 128), ("128x128@2x.png", 256), ("icon.png", 512)]:
    masked(letters(n, BG), "round").save(icons / name)
big = masked(letters(1024, BG), "round")
big.save(icons / "icon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
big.save(icons / "icon.icns")

# iOS: square (iOS rounds it), the dark one on nothing, the tinted one that in grey, and the launch logo
app = ROOT / "ios/Assets.xcassets/AppIcon.appiconset"
letters(1024, BG).convert("RGB").save(app / "icon.png")
bare = letters(1024, None)
bare.save(app / "icon-dark.png")
bare.convert("LA").convert("RGBA").save(app / "icon-tinted.png")
launch = ROOT / "ios/Assets.xcassets/LaunchLogo.imageset"
letters(600, None).save(launch / "logo@3x.png")
letters(400, None).save(launch / "logo@2x.png")

# Android: square and round, and the adaptive foreground (the 72 dp a launcher shows of 108)
res = ROOT / "launcher/gen/android/app/src/main/res"
for d, n in [("mdpi", 48), ("hdpi", 72), ("xhdpi", 96), ("xxhdpi", 144), ("xxxhdpi", 192)]:
    masked(letters(n, BG), "round").save(res / f"mipmap-{d}/ic_launcher.png")
    masked(letters(n, BG), "circle").save(res / f"mipmap-{d}/ic_launcher_round.png")
    f = n * 9 // 4
    fg = Image.new("RGBA", (f, f), BG + (255,))
    inner = round(f * 72 / 108)
    fg.paste(letters(inner, BG), ((f - inner) // 2, (f - inner) // 2))
    fg.save(res / f"mipmap-{d}/ic_launcher_foreground.png")

# The README's name: "Open" in blue, "Catbox" in red, on nothing
f = font(160)
probe = ImageDraw.Draw(Image.new("RGBA", (1, 1)))
wo, wc = probe.textlength("Open", font=f), probe.textlength("Catbox", font=f)
top, bottom = probe.textbbox((0, 0), "OpenCatbox", font=f)[1::2]
pad = 24
name = Image.new("RGBA", (round(wo + wc) + pad * 2, bottom - top + pad * 2), (0, 0, 0, 0))
d = ImageDraw.Draw(name)
d.text((pad, pad - top), "Open", font=f, fill=BLUE)
d.text((pad + wo, pad - top), "Catbox", font=f, fill=RED)
name.save(ROOT / "site/name.png", optimize=True)

print("ok")
