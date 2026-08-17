"""Blow a slice of the spritesheet up so it can actually be looked at.
   preview.py <sheet.png> <out.png> <anim> [--dirs] """
import sys, os, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from sheet import read_png, write_png

sheet_path, out_path, anim = sys.argv[1], sys.argv[2], sys.argv[3]
mode = sys.argv[4] if len(sys.argv) > 4 else "--frames"
S = int(os.environ.get("SCALE", "4"))
man = json.load(open(os.path.join(os.path.dirname(sheet_path), "player.json")))
FW, FH, DIRS = man["fw"], man["fh"], man["dirs"]
a = next(x for x in man["anims"] if x["id"] == anim)
img = read_png(sheet_path)

if mode == "--dirs":      # every facing, one column each, frames down the page
    cols, rows = DIRS, a["frames"]
    pick = lambda c, r: (a["row"] + c, r)
else:                     # one facing across, frames left to right
    d = int(os.environ.get("DIR", "2"))
    cols, rows = a["frames"], 1
    pick = lambda c, r: (a["row"] + d, c)

out = np.zeros((rows * FH * S, cols * FW * S, 4), dtype=np.uint8)
out[:, :, :3] = 24
out[:, :, 3] = 255
for r in range(rows):
    for c in range(cols):
        row, fi = pick(c, r)
        cell = img[row * FH:(row + 1) * FH, fi * FW:(fi + 1) * FW]
        big = np.repeat(np.repeat(cell, S, axis=0), S, axis=1)
        al = big[:, :, 3:4].astype(np.float32) / 255.0
        dst = out[r * FH * S:(r + 1) * FH * S, c * FW * S:(c + 1) * FW * S]
        dst[:, :, :3] = (dst[:, :, :3] * (1 - al) + big[:, :, :3] * al).astype(np.uint8)
write_png(out_path, out)
print("wrote", out_path, out.shape)
