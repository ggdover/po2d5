"""The 3D isometric demo: eight facings against four directions of travel.

Every row is one of the eight directions the exile can face; every block of
columns is one of the four ways they can be walking while facing it — forward,
backward, and a side-step either way. This is the thing the sprite sheet is a
rasterisation of.
"""
import bpy, sys, os, math, zlib, struct
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rig
from anims import ANIMS

PACK, OUT = sys.argv[-2], sys.argv[-1]
RES = int(os.environ.get("RES", "128"))
CHAR = int(os.environ.get("CHAR", "74"))
COLS = int(os.environ.get("COLS", "4"))     # frames sampled per gait

GAITS = [("run", "forward"), ("run_side_l", "left"),
         ("run_back", "back"), ("run_side_r", "right")]
FACINGS = ["E", "SE", "S", "SW", "W", "NW", "N", "NE"]

arm, sword, cam = rig.build(PACK, res=RES, char_px=CHAR)
bpy.context.scene.eevee.taa_render_samples = 12
tmp = "/tmp/claude-1000/demo3d_frame.png"

def render():
    bpy.context.scene.render.filepath = tmp
    bpy.ops.render.render(write_still=True)
    img = bpy.data.images.load(tmp)
    a = np.array(img.pixels[:], dtype=np.float32).reshape(img.size[1], img.size[0], 4)
    bpy.data.images.remove(img)
    return a[::-1]

def write_png(path, arr):
    h, w, _ = arr.shape
    b = (np.clip(arr, 0, 1) * 255).astype(np.uint8)
    raw = b"".join(b"\x00" + b[y].tobytes() for y in range(h))
    def ck(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
    open(path, "wb").write(b"\x89PNG\r\n\x1a\n"
        + ck(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
        + ck(b"IDAT", zlib.compress(raw, 6)) + ck(b"IEND", b""))

W = len(GAITS) * COLS * RES
H = 8 * RES
sheet = np.zeros((H, W, 4), dtype=np.float32)
sheet[:, :, :3] = 0.07
sheet[:, :, 3] = 1.0
# a divider between the four gaits
for g in range(1, len(GAITS)):
    sheet[:, g * COLS * RES - 1:g * COLS * RES + 1, :3] = 0.22

for gi, (gait, _label) in enumerate(GAITS):
    spec = next(a for a in ANIMS if a[0] == gait)
    act = rig.load_action(PACK, spec[1], arm)
    r = act.frame_range
    a0, b0 = int(r[0]), int(r[1])
    for d in range(8):
        for c in range(COLS):
            fr = round(a0 + (b0 - a0) * c / COLS)
            rig.pose_frame(arm, sword, fr, rig.facing_deg(d))
            img = render()
            al = img[:, :, 3:4]
            x = (gi * COLS + c) * RES
            dst = sheet[d * RES:(d + 1) * RES, x:x + RES]
            dst[:, :, :3] = dst[:, :, :3] * (1 - al) + img[:, :, :3] * al
    print(f"  {gait} done", flush=True)
write_png(OUT, sheet)
print("wrote", OUT, sheet.shape, "gaits:", [g[1] for g in GAITS], "facings:", FACINGS)
