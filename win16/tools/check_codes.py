# Reads the frames e2e-codes-w31.sh took of the Reveal Codes pane on Windows 3.11 and checks what each shows (W16-100).
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: check_codes.py DIR BX BY0   (DIR holds codes-hidden.png, codes-shown.png, codes-left.png, codes-deleted.png, codes-undone.png, codes-menu.png and codes-again.png;
# BX is the x of the vertical scroll bar and BY0 the y of its top, from find_vbar.py)
#
# The vertical bar spans the page only, so where its lower arrow stands says where the page ends; the pane is under it. The checks:
#   1. the toolbars and the ruler are as they were, and the page ended at least three rows higher;
#   2. under the page the frame has white rows, the chips' button face and black text, which a window without the pane does not;
#   3. Delete changed the page (the title is no longer bold) and the pane, and Ctrl+Z gave the page back pixel for pixel;
#   4. View > Reveal Codes (Alt+V, C) hid the pane, and the page area is the one the window opened with;
#   5. Alt+F3 showed it again and the page and the pane are the ones `codes-shown` had.
import sys

from PIL import Image, ImageChops

SILVER = (198, 195, 198)
WHITE = (255, 255, 255)
BLACK = (0, 0, 0)


def load(d, name):
	return Image.open(f"{d}/codes-{name}.png").convert("RGB")


def arrow_top(img, bx, by0):
	"""The y of the top edge of the vertical bar's lower arrow: a black line over a white one, the first below the thumb's track."""
	for y in range(by0 + 60, img.size[1] - 2):
		if img.getpixel((bx, y)) == BLACK and img.getpixel((bx, y + 1)) == WHITE and img.getpixel((bx, y + 3)) == SILVER:
			return y
	return None


def pixels(img):
	"""The pixels of an RGB image as (r, g, b) tuples."""
	raw = img.tobytes()
	return [(raw[i], raw[i + 1], raw[i + 2]) for i in range(0, len(raw), 3)]


def area_differs(a, b, box):
	return sum(1 for p in pixels(ImageChops.difference(a.crop(box), b.crop(box))) if p != BLACK)


def main() -> int:
	d, bx, by0 = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
	hidden, shown, left, deleted, undone, menu, again = (load(d, n) for n in ("hidden", "shown", "left", "deleted", "undone", "menu", "again"))
	fails = []

	def check(ok, what):
		print(("ok:   " if ok else "FAIL: ") + what)
		if not ok:
			fails.append(what)

	x0, x1 = 200, bx - 14
	h_arrow, s_arrow = arrow_top(hidden, bx, by0), arrow_top(shown, bx, by0)
	check(h_arrow is not None and s_arrow is not None, f"the lower arrow of the vertical bar is found (hidden {h_arrow}, shown {s_arrow})")
	if h_arrow is None or s_arrow is None:
		return 1
	shift = h_arrow - s_arrow
	check(shift >= 36, f"the page ends {shift} pixels higher with the pane shown (at least three rows)")
	check(area_differs(hidden, shown, (192, 184, 1000, by0)) == 0, "the title, the toolbars and the ruler are as they were")
	# 2. The pane: from under the horizontal bar to the status bar.
	top, bottom = s_arrow + 34, hidden.size[1] - 8
	pane = shown.crop((x0, top, x1, bottom))
	cells = pixels(pane)
	white = sum(1 for p in cells if p == WHITE) / len(cells)
	silver = sum(1 for p in cells if p == SILVER) / len(cells)
	black = sum(1 for p in cells if sum(p) < 90) / len(cells)
	check(white > 0.25 and silver > 0.04 and black > 0.03, f"the pane has paper ({white:.0%}), chips ({silver:.0%}) and text ({black:.0%})")
	check(area_differs(hidden, shown, (x0, top, x1, bottom)) > 4000, "the area under the page is not what a window without the pane has")
	# The separator band across the top of the pane: a silver row between a white line above and a dark one below, then paper.
	band = [y for y in range(s_arrow, bottom) if all(shown.getpixel((x, y)) == SILVER for x in range(x0 + 40, x0 + 60))]
	check(len(band) >= 8, f"the separator's band is {len(band)} rows of the button face")
	# 3. Delete and Undo.
	page = (x0, by0, x1, s_arrow - 20)
	check(area_differs(shown, left, (x0, by0, x1, s_arrow - 20)) == 0, "Left moves the caret in the pane and leaves the page alone")
	check(area_differs(left, deleted, page) > 150, "Delete took the bold off the title: the page changed")
	check(area_differs(left, deleted, (x0, top, x1, bottom)) > 150, "Delete changed the pane (the code is gone)")
	check(area_differs(shown, undone, page) == 0, "Ctrl+Z gave the page back pixel for pixel")
	# 4 and 5. The menu hid it, Alt+F3 showed it again.
	check(arrow_top(menu, bx, by0) == h_arrow, "View > Reveal Codes hid the pane: the page is as tall as it opened")
	check(area_differs(hidden, menu, (x0, by0, x1, h_arrow - 20)) == 0, "the page area is the one the window opened with")
	check(arrow_top(again, bx, by0) == s_arrow, "Alt+F3 showed the pane again at the same height")
	check(area_differs(shown, again, (x0, by0, x1, bottom - 16)) == 0, "the page and the pane are the ones the first Alt+F3 gave")
	return 1 if fails else 0


if __name__ == "__main__":
	sys.exit(main())
