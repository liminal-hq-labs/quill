#!/usr/bin/env python3
# Writes the site's link previews under site/social/: a home card, a Quill on ReactOS card and a Try Quill (DOS) card, each 1200 by 630.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: python3 -I tools/make_social_cards.py [SERIF_BOLD.ttf SANS.ttf SANS_BOLD.ttf]   (needs Pillow)
#
# The fonts only draw pixels into the PNGs; no font file is shipped. The defaults are the Noto faces most Linux systems carry.
# Colours are D70's: ink #0a1230 to #16275a, parchment #fff4d6, amber #f0a830. Pictures come from site/img/shots (the real
# screenshots the pages already show) and assets/icon; nothing is drawn that the program does not show. scripts/check-site.py
# checks that each card exists, is 1200 by 630 and is the one a page's og:image names.

import os
import sys

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
NOTO = "/usr/share/fonts/noto"
fonts = sys.argv[1:4] or [os.path.join(NOTO, f) for f in ("NotoSerif-Bold.ttf", "NotoSans-Regular.ttf", "NotoSans-Bold.ttf")]

W, H = 1200, 630
INK_A, INK_B = (0x0a, 0x12, 0x30), (0x16, 0x27, 0x5a)
PARCHMENT, MUTED, AMBER = (0xFF, 0xF4, 0xD6), (0xE9, 0xDC, 0xB0), (0xF0, 0xA8, 0x30)

serif = lambda n: ImageFont.truetype(fonts[0], n)
sans = lambda n: ImageFont.truetype(fonts[1], n)
bold = lambda n: ImageFont.truetype(fonts[2], n)


def ground():
	card = Image.new("RGB", (W, H))
	px = card.load()
	for y in range(H):
		for x in range(W):
			t = min(1.0, (x / W) * 0.6 + (1 - y / H) * 0.4)
			px[x, y] = tuple(round(a + (b - a) * t) for a, b in zip(INK_A, INK_B))
	return card


def icon(card, size, xy):
	art = Image.open(os.path.join(ROOT, "assets", "icon", "quill-512.png")).convert("RGBA").resize((size, size), Image.LANCZOS)
	card.paste(art, xy, art)


def chip(card, xy, label):
	draw = ImageDraw.Draw(card)
	l, t, r, b = draw.textbbox((0, 0), label, font=bold(26))
	x, y = xy
	draw.rounded_rectangle((x, y, x + (r - l) + 36, y + (b - t) + 22), radius=22, fill=AMBER)
	draw.text((x + 18 - l, y + 11 - t), label, font=bold(26), fill=INK_A)


def lines(card, x, y, rows, font, fill, gap):
	draw = ImageDraw.Draw(card)
	for row in rows:
		draw.text((x, y), row, font=font, fill=fill)
		y += gap


def shot(card, name, width, xy, crop=None):
	"""Pastes a real screenshot with a thin amber-tinted edge and a soft shadow."""
	img = Image.open(os.path.join(ROOT, "site", "img", "shots", name)).convert("RGB")
	if crop:
		img = img.crop(crop)
	img = img.resize((width, round(img.height * width / img.width)), Image.LANCZOS)
	x, y = xy
	shadow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
	ImageDraw.Draw(shadow).rounded_rectangle((x - 2, y + 10, x + img.width + 2, y + img.height + 14), radius=12, fill=(0, 0, 0, 150))
	shadow = shadow.filter(ImageFilter.GaussianBlur(14))
	card.paste(shadow, (0, 0), shadow)
	mask = Image.new("L", img.size, 0)
	ImageDraw.Draw(mask).rounded_rectangle((0, 0, img.width - 1, img.height - 1), radius=10, fill=255)
	card.paste(img, xy, mask)
	ImageDraw.Draw(card).rounded_rectangle((x, y, x + img.width - 1, y + img.height - 1), radius=10, outline=(0xF0, 0xA8, 0x30), width=2)


def home():
	card = ground()
	icon(card, 320, (90, (H - 320) // 2))
	draw = ImageDraw.Draw(card)
	draw.text((480, 100), "Quill", font=serif(150), fill=PARCHMENT)
	lines(card, 480, 310, ["A small word processor in Rust", "for DOS and Windows"], sans(40), MUTED, 54)
	chip(card, (480, 450), "Experimental")
	return card


def reactos():
	card = ground()
	icon(card, 84, (60, 60))
	draw = ImageDraw.Draw(card)
	draw.text((160, 76), "Quill", font=serif(60), fill=PARCHMENT)
	lines(card, 60, 180, ["Quill on", "ReactOS"], serif(84), PARCHMENT, 100)
	lines(card, 60, 408, ["A word processor in Rust, in", "an emulated PC in your browser"], sans(30), MUTED, 40)
	chip(card, (60, 548), "Unofficial, experimental")
	shot(card, "try-reactos.jpg", 520, (620, 120))
	return card


def dos():
	card = ground()
	icon(card, 84, (60, 60))
	draw = ImageDraw.Draw(card)
	draw.text((160, 76), "Quill", font=serif(60), fill=PARCHMENT)
	lines(card, 60, 170, ["Try Quill", "in your", "browser"], serif(80), PARCHMENT, 96)
	lines(card, 60, 482, ["The DOS build, on FreeDOS."], sans(30), MUTED, 40)
	chip(card, (60, 548), "Experimental")
	shot(card, "try-graphics.png", 520, (620, 120))
	return card


os.makedirs(os.path.join(ROOT, "site", "social"), exist_ok=True)
for name, make in (("quill-home.png", home), ("quill-reactos.png", reactos), ("quill-dos.png", dos)):
	card = make()
	assert card.size == (W, H)
	card.save(os.path.join(ROOT, "site", "social", name), optimize=True)
