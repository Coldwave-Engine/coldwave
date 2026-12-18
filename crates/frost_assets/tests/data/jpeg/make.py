"""Writes the small JPEG files `crates/frost_assets/src/jpeg.rs` is tested with, from a
pattern made here: `python3 make.py` in this folder, with Pillow.

The files are kept, not made by a test: another libjpeg writes other bytes for the same
picture, and the tests hold what the engine reads from these bytes to stored checksums.
Run again only to add a file; then write the new checksums into the test, after looking
at what the engine decodes.
"""

from PIL import Image

W, H = 50, 37  # neither a multiple of 8 nor of 16: the edge blocks are partial


def pattern():
    """Bars of colour, a ramp across and a checker: flat parts, soft parts and edges."""
    image = Image.new("RGB", (W, H))
    for y in range(H):
        for x in range(W):
            if y < 12:
                colour = [(230, 40, 40), (40, 200, 60), (40, 70, 230), (240, 220, 40), (20, 20, 20)][x // 10]
            elif y < 24:
                colour = (x * 5, 255 - x * 5, (x * 3 + y * 7) % 256)
            else:
                on = (x // 3 + y // 3) % 2
                colour = (250, 250, 250) if on else (10, 30, 60)
            image.putpixel((x, y), colour)
    return image


def main():
    rgb = pattern()
    rgb.save("base444.jpg", quality=90, subsampling="4:4:4")
    rgb.save("base422.jpg", quality=85, subsampling="4:2:2")
    rgb.save("base420.jpg", quality=85, subsampling="4:2:0")
    rgb.save("prog420.jpg", quality=85, subsampling="4:2:0", progressive=True)
    rgb.save("prog444.jpg", quality=92, subsampling="4:4:4", progressive=True, optimize=True)
    rgb.save("restart.jpg", quality=80, subsampling="4:2:0", restart_marker_blocks=2)
    rgb.convert("L").save("grey.jpg", quality=90)
    rgb.convert("CMYK").save("cmyk.jpg", quality=90)
    # EXIF says "turn it a quarter" (orientation 6); glTF says a reader must not.
    exif = Image.Exif()
    exif[0x0112] = 6
    rgb.save("turned.jpg", quality=90, subsampling="4:4:4", exif=exif)


main()
