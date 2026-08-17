"""How much room a swinging greatsword actually needs, measured rather than
guessed: render the extremes of every clip in every facing at a generous frame
and report the tightest box that holds them all."""
import bpy, sys, os, math, numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rig
from anims import ANIMS, DIRS

PACK = sys.argv[-2]
TMP = sys.argv[-1]
RES = int(os.environ.get("RES", "256"))
os.makedirs(TMP, exist_ok=True)

CHAR = int(os.environ.get("CHAR", "150"))
arm, sword, cam = rig.build(PACK, res=RES, char_px=CHAR)
bpy.context.scene.eevee.taa_render_samples = 4

def render_to(path):
    bpy.context.scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
    img = bpy.data.images.load(path)
    px = np.array(img.pixels[:], dtype=np.float32).reshape(img.size[1], img.size[0], 4)
    bpy.data.images.remove(img)
    return px[::-1]  # blender hands back bottom-up

lo = [RES, RES]; hi = [0, 0]
foot_y = None
for name, clip, f0f, f1f, n, fps, loop in ANIMS:
    act = rig.load_action(PACK, clip, arm)
    r = act.frame_range
    a, b = int(r[0]), int(r[1])
    span = b - a
    f0 = a + int(span * f0f)
    f1 = a + int(span * f1f)
    # a handful of frames across the clip is enough to find the extremes
    probes = sorted(set(int(round(f0 + (f1 - f0) * k / 4)) for k in range(5)))
    for fr in probes:
        for d in range(8):
            rig.pose_frame(arm, sword, fr, rig.facing_deg(d))
            a_ = render_to(os.path.join(TMP, "probe.png"))[:, :, 3]
            ys, xs = np.nonzero(a_ > 0.05)
            if len(xs) == 0:
                continue
            lo[0] = min(lo[0], xs.min()); hi[0] = max(hi[0], xs.max())
            lo[1] = min(lo[1], ys.min()); hi[1] = max(hi[1], ys.max())
    print(f"  {name:12s} box so far x={lo[0]}..{hi[0]} y={lo[1]}..{hi[1]}", flush=True)

print(f"BOUNDS at res={RES} char_px={CHAR}: x={lo[0]}..{hi[0]} ({hi[0]-lo[0]+1}px)"
      f" y={lo[1]}..{hi[1]} ({hi[1]-lo[1]+1}px)")
print(f"  centre offset from frame centre: dx={(lo[0]+hi[0])/2 - RES/2:.1f}"
      f" dy={(lo[1]+hi[1])/2 - RES/2:.1f}")
w = hi[0] - lo[0] + 1
h = hi[1] - lo[1] + 1
print(f"  content is {w/CHAR:.3f} x {h/CHAR:.3f} of the character's height")
# where the character's feet (world origin) land, for the sprite anchor
import mathutils
co = bpy.context.scene.camera
mw = co.matrix_world.inverted() @ mathutils.Vector((0, 0, 0))
sc = co.data.ortho_scale
print(f"  ground point at frame y = {RES/2 - mw.y / sc * RES:.1f}, x = {RES/2 + mw.x / sc * RES:.1f}")
