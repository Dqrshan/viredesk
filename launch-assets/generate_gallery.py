#!/usr/bin/env python3
"""Build Product Hunt gallery images from genuine VireDesk screenshots.

Install Pillow, capture the app's preview states in screenshots/, then run
    python3 launch-assets/generate_gallery.py

The three cards share one background and layout; screenshot contents are not
redrawn. Preview states contain sample session data, not real session codes.
"""

from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent
SIZE = (1620, 970)
SCREEN_SIZE = (1320, 864)
SCREENSHOTS = (
    ("home.png", "01-home.png"),
    ("waiting.png", "02-invite.png"),
    ("approval.png", "03-access.png"),
)


def background() -> Image.Image:
    # Draw the same low-frequency colour fields for every gallery card.
    layer = Image.new("RGB", (405, 243), "#f8f3ee")
    draw = ImageDraw.Draw(layer)
    draw.ellipse((-110, -105, 235, 190), fill="#f6c7ae")
    draw.ellipse((185, -95, 510, 190), fill="#e0d5f2")
    draw.ellipse((110, 125, 500, 340), fill="#eadff3")
    draw.ellipse((-70, 140, 220, 340), fill="#f8ded1")
    return layer.filter(ImageFilter.GaussianBlur(42)).resize(SIZE, Image.Resampling.LANCZOS).convert("RGBA")


def make_card(screen_path: Path, destination: Path, backdrop: Image.Image) -> None:
    screen = Image.open(screen_path).convert("RGBA")
    scale = min(SCREEN_SIZE[0] / screen.width, SCREEN_SIZE[1] / screen.height)
    screen = screen.resize((round(screen.width * scale), round(screen.height * scale)), Image.Resampling.LANCZOS)
    x = (SIZE[0] - screen.width) // 2
    y = (SIZE[1] - screen.height) // 2
    radius = 16

    shadow = Image.new("RGBA", SIZE, (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle(
        (x, y + 12, x + screen.width, y + screen.height + 12),
        radius=radius, fill=(37, 30, 45, 60),
    )
    shadow = shadow.filter(ImageFilter.GaussianBlur(22))
    canvas = Image.alpha_composite(backdrop.copy(), shadow)

    mask = Image.new("L", screen.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, screen.width - 1, screen.height - 1), radius, fill=255)
    screen.putalpha(mask)
    canvas.alpha_composite(screen, (x, y))
    canvas.convert("RGB").save(destination, optimize=True)


def main() -> None:
    output = ROOT / "gallery-scripted"
    output.mkdir(parents=True, exist_ok=True)
    backdrop = background()
    for source, target in SCREENSHOTS:
        make_card(ROOT / "screenshots" / source, output / target, backdrop)
        print(output / target)


if __name__ == "__main__":
    main()
