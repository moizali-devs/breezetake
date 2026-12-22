#!/usr/bin/env python3
"""Draws the app icon: sound bars that together make a play button, with one pause marked for cutting.
Then: npx tauri icon <out> -o src-tauri/icons"""
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

S = 2048
U = S / 1024
top, bottom, light = (98, 205, 190), (8, 84, 92), (255, 233, 190)

# The shape of a Mac icon: 824 of 1024 wide, with corners that ease into the sides.
y, x = np.mgrid[0:S, 0:S] / U - 512
inside = (np.abs(x / 412) ** 5 + np.abs(y / 412) ** 5) ** 0.2
mask = Image.fromarray((np.clip((1 - inside) * 412 * U + 0.5, 0, 1) * 255).astype('uint8'))

# Teal like the window, lit from the upper right.
down = np.clip((y + 0.3 * -x + 412) / 824, 0, 1)[..., None]
lamp = np.clip(1 - np.hypot(x - 330, y + 380) / 620, 0, 1)[..., None] ** 1.7 * 0.62
colour = np.array(top) * (1 - down) + np.array(bottom) * down
colour = colour * (1 - lamp) + np.array(light) * lamp
rim = np.clip((inside - 0.982) / 0.018, 0, 1)[..., None] * np.clip(-y / 500 + 0.25, 0, 1)[..., None] * 0.5
colour = colour * (1 - rim) + 255 * rim
face = Image.fromarray(colour.astype('uint8')).convert('RGBA')

bars = Image.new('RGBA', (S, S))
draw = ImageDraw.Draw(bars)


def bar(cx, height, wide, fill):
    box = [(512 + cx - wide / 2) * U, (512 - height / 2) * U, (512 + cx + wide / 2) * U, (512 + height / 2) * U]
    draw.rounded_rectangle(box, radius=wide / 2 * U, fill=fill)


for cx, height in ((-206, 520), (-102, 404), (106, 218), (210, 112)):
    bar(cx, height, 72, 'white')
for at in (-1, 0, 1):
    draw.ellipse([(512 + 2 - 21) * U, (512 + at * 70 - 21) * U, (512 + 2 + 21) * U, (512 + at * 70 + 21) * U], fill=(255, 190, 73))
shade = Image.new('RGBA', (S, S), (2, 48, 54, 0))
shade.putalpha(bars.getchannel('A').filter(ImageFilter.GaussianBlur(20 * U)).point(lambda a: a * 0.5))
face.alpha_composite(shade, (0, round(14 * U)))
face.alpha_composite(bars)
face.putalpha(mask)

image = Image.new('RGBA', (S, S))
drop = Image.new('RGBA', (S, S), (0, 0, 0, 0))
drop.putalpha(mask.filter(ImageFilter.GaussianBlur(14 * U)).point(lambda a: a * 0.32))
image.alpha_composite(drop, (0, round(10 * U)))
image.alpha_composite(face)
image.resize((1024, 1024), Image.LANCZOS).save(sys.argv[1])
