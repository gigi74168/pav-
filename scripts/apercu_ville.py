#!/usr/bin/env python3
"""Dessine l'aperçu produit par `cargo run -p pave-ville --example apercu` (outil de mise au point).
usage : apercu_ville.py ville.txt ville.png [pixels_par_metre]"""
import sys
from PIL import Image, ImageDraw

src, dst = sys.argv[1], sys.argv[2]
k = float(sys.argv[3]) if len(sys.argv) > 3 else 0.35
lignes = open(src, encoding="utf-8").read().splitlines()
_, x0, y0, x1, y1 = lignes[0].split()
x0, y0, x1, y1 = map(float, (x0, y0, x1, y1))
im = Image.new("RGB", (int((x1 - x0) * k), int((y1 - y0) * k)), (200, 200, 200))
d = ImageDraw.Draw(im)
f = lambda x, y: ((float(x) - x0) * k, (y1 - float(y)) * k)
for l in lignes[1:]:
    p = l.split()
    if p[0] == "P":
        c = tuple(int(v) for v in p[1:4])
        pts = [f(p[i], p[i + 1]) for i in range(4, len(p), 2)]
        d.polygon(pts, fill=c)
    elif p[0] == "T":
        d.text(f(p[1], p[2]), " ".join(p[3:]), fill=(0, 0, 0))
im.save(dst)
print(im.size)
