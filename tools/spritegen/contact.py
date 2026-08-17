"""A contact sheet straight out of the rig, for eyeballing poses before any
sprite conversion happens. Rows are animations, columns are frames."""
import bpy, sys, os, math, zlib, struct, numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rig
from anims import ANIMS

PACK, OUT = sys.argv[-2], sys.argv[-1]
FACING = int(os.environ.get("FACING", "2"))
RES = int(os.environ.get("RES", "160"))
CHAR = int(os.environ.get("CHAR", "94"))
COLS = int(os.environ.get("COLS", "8"))
ONLY = os.environ.get("ONLY", "")

arm, sword, cam = rig.build(PACK, res=RES, char_px=CHAR)
bpy.context.scene.eevee.taa_render_samples = 8
tmp = "/tmp/claude-1000/contact_frame.png"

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
    open(path, "wb").write(
        b"\x89PNG\r\n\x1a\n"
        + ck(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
        + ck(b"IDAT", zlib.compress(raw, 6))
        + ck(b"IEND", b""))

rows = [a for a in ANIMS if not ONLY or a[0] in ONLY.split(",")]
sheet = np.zeros((len(rows) * RES, COLS * RES, 4), dtype=np.float32)
sheet[:, :, :3] = 0.09
sheet[:, :, 3] = 1.0
for ri, (name, clip, f0f, f1f, n, fps, loop) in enumerate(rows):
    act = rig.load_action(PACK, clip, arm)
    r = act.frame_range
    a, b = int(r[0]), int(r[1])
    f0 = a + (b - a) * f0f
    f1 = a + (b - a) * f1f
    for ci in range(COLS):
        k = ci / COLS if loop else (ci / max(COLS - 1, 1))
        fr = round(f0 + (f1 - f0) * k)
        rig.pose_frame(arm, sword, fr, rig.facing_deg(FACING))
        img = render()
        rgb, al = img[:, :, :3], img[:, :, 3:4]
        dst = sheet[ri * RES:(ri + 1) * RES, ci * RES:(ci + 1) * RES]
        dst[:, :, :3] = dst[:, :, :3] * (1 - al) + rgb * al
    print(f"  {name} row done", flush=True)
write_png(OUT, sheet)
print("wrote", OUT, sheet.shape)
