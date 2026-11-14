"""Lays the frames of a film of the demo out on one sheet, to judge motion.

A film is what `tools\\look\\demo.ps1 film -Name <name> ...` leaves in
`target\\look\\film\\<name>`: `000.png`, `001.png`..., each a sixtieth of a
second after the one before.

usage:
  python tools/look/film_sheet.py <film folder> [--every N] [--crop x,y,w,h]
                                  [--columns N] [--width W] [--gif]

--every N     every Nth frame only (1: all)
--crop        the part of each frame to show, in the frame's own pixels
              (a film's frames are half the window's size)
--columns     frames in a row (6)
--width       each frame's width on the sheet (320)
--gif         an animated picture too, at the film's own speed

Writes `<folder>/sheet.png` (and `<folder>/film.gif`), each frame marked
with its number and its time in milliseconds.
"""
import argparse
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

STEP_MS = 1000 / 60


def font(size):
    for name in ("segoeui.ttf", "arial.ttf"):
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            continue
    return ImageFont.load_default()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder")
    parser.add_argument("--every", type=int, default=1)
    parser.add_argument("--crop")
    parser.add_argument("--columns", type=int, default=6)
    parser.add_argument("--width", type=int, default=320)
    parser.add_argument("--gif", action="store_true")
    args = parser.parse_args()

    folder = Path(args.folder)
    files = sorted(folder.glob("[0-9][0-9][0-9].png"))
    if not files:
        raise SystemExit(f"no frames in {folder}")
    box = None
    if args.crop:
        x, y, w, h = (int(v) for v in args.crop.split(","))
        box = (x, y, x + w, y + h)

    frames = []
    for i, file in enumerate(files):
        if i % args.every:
            continue
        picture = Image.open(file).convert("RGB")
        if box:
            picture = picture.crop(box)
        frames.append((i, picture))

    first = frames[0][1]
    height = round(first.height * args.width / first.width)
    label, gap = 22, 6
    columns = min(args.columns, len(frames))
    rows = -(-len(frames) // columns)
    sheet = Image.new(
        "RGB",
        (columns * (args.width + gap) + gap, rows * (height + label + gap) + gap),
        (28, 28, 30),
    )
    draw = ImageDraw.Draw(sheet)
    small = font(14)
    for n, (i, picture) in enumerate(frames):
        x = gap + (n % columns) * (args.width + gap)
        y = gap + (n // columns) * (height + label + gap)
        draw.text((x + 2, y + 2), f"{i}  {round(i * STEP_MS)} ms", fill=(235, 235, 235), font=small)
        sheet.paste(picture.resize((args.width, height), Image.LANCZOS), (x, y + label))
    out = folder / "sheet.png"
    sheet.save(out)
    print(out, sheet.size, f"{len(frames)} of {len(files)} frames")

    if args.gif:
        pictures = [picture for _, picture in frames]
        scale = min(1.0, 720 / pictures[0].width)
        if scale < 1.0:
            size = (round(pictures[0].width * scale), round(pictures[0].height * scale))
            pictures = [picture.resize(size, Image.LANCZOS) for picture in pictures]
        gif = folder / "film.gif"
        pictures[0].save(
            gif,
            save_all=True,
            append_images=pictures[1:],
            duration=max(20, round(STEP_MS * args.every)),
            loop=0,
        )
        print(gif)


if __name__ == "__main__":
    main()
