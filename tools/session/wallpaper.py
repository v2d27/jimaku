"""Draws a landscape as the background of the pictures: wallpaper.py FILE. Needs Pillow."""
import math
import sys

from PIL import Image, ImageDraw, ImageFilter

W, H = 1600, 900
picture = Image.new("RGB", (W, H))
draw = ImageDraw.Draw(picture)
top, low = (38, 58, 110), (247, 178, 122)
for y in range(H):
    t = min(1, y / 620) ** 1.4
    draw.line([(0, y), (W, y)], tuple(round(a + (b - a) * t) for a, b in zip(top, low)))
draw.ellipse([1040, 300, 1180, 440], fill=(255, 226, 170))
picture = picture.filter(ImageFilter.GaussianBlur(3))
draw = ImageDraw.Draw(picture)
draw.polygon([(330, 640), (760, 235), (830, 235), (1290, 640)], fill=(96, 98, 146))
draw.polygon([(690, 301), (760, 235), (830, 235), (905, 301), (860, 330), (820, 300), (780, 335), (740, 302), (710, 325)], fill=(240, 236, 244))
for base, size, colour in [(610, 26, (74, 82, 122)), (680, 38, (48, 62, 92)), (770, 30, (28, 40, 60))]:
    hills = [(x, base + size * math.sin(x / 170 + base) + size / 2 * math.sin(x / 61 + base)) for x in range(0, W + 9, 8)]
    draw.polygon([(0, H), *hills, (W, H)], fill=colour)
picture.save(sys.argv[1])
