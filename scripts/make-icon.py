#!/usr/bin/env python3
"""Draws the app icon: a sound wave with its quiet middle cut out. Then: npx tauri icon <out> -o src-tauri/icons"""
import sys
from PIL import Image, ImageDraw

S = 4096
image = Image.new('RGBA', (S, S), (0, 0, 0, 0))
draw = ImageDraw.Draw(image)
pad = S * 100 // 1024
draw.rounded_rectangle([pad, pad, S - pad, S - pad], radius=S * 185 // 1024, fill=(11, 94, 90, 255))
bar = S * 58 // 1024
heights = {-3: 190, -2: 390, -1: 250, 1: 330, 2: 460, 3: 220}
for at, height in heights.items():
    x = S // 2 + (at * 100 + (12 if at > 0 else -12)) * S // 1024
    h = height * S // 1024
    draw.rounded_rectangle([x - bar // 2, S // 2 - h // 2, x + bar // 2, S // 2 + h // 2], radius=bar // 2, fill='white')
for y in range(-290, 291, 68):
    c = S // 2 + y * S // 1024
    half = S * 9 // 1024
    draw.rounded_rectangle([S // 2 - half, c - half * 2, S // 2 + half, c + half * 2], radius=half, fill=(255, 205, 92, 255))
image.resize((1024, 1024), Image.LANCZOS).save(sys.argv[1])
