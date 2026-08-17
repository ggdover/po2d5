"""Render the Great Sword Pack into ASHEN EXILE's player spritesheet.

Two sweeps over every frame: one lit, for the shading, and one with every
material swapped for a flat identifying colour. Matching them up means a pixel's
group is known exactly rather than guessed at from its hue, so a dark fold of
cloth cannot quantise into the leather ramp.

    python3 tools/spritegen/render.py "Great Sword Pack" assets/player
"""
import bpy, sys, os, math, json, zlib, struct
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rig
from anims import ANIMS, DIRS
from palette import GROUPS, ORDER, OUTLINE, hex_to_rgb, flat_table

PACK, OUTDIR = sys.argv[-2], sys.argv[-1]
SS = 4                                   # supersampling
CHAR_PX = int(os.environ.get("CHAR_PX", "36"))
FW = int(os.environ.get("FW", "72"))
FH = int(os.environ.get("FH", "66"))
AX, AY = FW // 2, int(os.environ.get("AY", "54"))
QUICK = os.environ.get("QUICK", "") == "1"

TMP = "/tmp/claude-1000/spriterender"
os.makedirs(TMP, exist_ok=True)
os.makedirs(OUTDIR, exist_ok=True)

# --- head/neck vertices get their own material, so a helm can tint them ------
HEAD_BONES = {"mixamorig:Head", "mixamorig:HeadTop_End", "mixamorig:Neck"}


def split_head(obj, cloth_mat, hood_mat):
    """Give the head its own material slot by asking the skinning which bone
    owns each vertex."""
    if hood_mat.name not in [m.name for m in obj.data.materials]:
        obj.data.materials.append(hood_mat)
    hood_idx = [m.name for m in obj.data.materials].index(hood_mat.name)
    groups = {g.index: g.name for g in obj.vertex_groups}
    head_v = set()
    for v in obj.data.vertices:
        best, bestw = None, 0.0
        for g in v.groups:
            if g.weight > bestw:
                bestw, best = g.weight, groups.get(g.group, "")
        if best in HEAD_BONES:
            head_v.add(v.index)
    n = 0
    for p in obj.data.polygons:
        if sum(1 for vi in p.vertices if vi in head_v) * 2 >= len(p.vertices):
            p.material_index = hood_idx
            n += 1
    return n


def set_material_colour(mat, rgb, emission=False):
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    if emission:
        bsdf.inputs["Base Color"].default_value = (0, 0, 0, 1)
        bsdf.inputs["Emission Color"].default_value = (*rgb, 1.0)
        bsdf.inputs["Emission Strength"].default_value = 1.0
        bsdf.inputs["Metallic"].default_value = 0.0
        bsdf.inputs["Roughness"].default_value = 1.0
    else:
        bsdf.inputs["Base Color"].default_value = (*rgb, 1.0)
        bsdf.inputs["Emission Strength"].default_value = 0.0


def srgb_to_linear(c):
    c = np.asarray(c, dtype=np.float64) / 255.0
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def build_scene():
    arm, sword, cam = rig.build(PACK, res=FW * SS, char_px=CHAR_PX * SS)
    sc = bpy.context.scene
    sc.render.resolution_x = FW * SS
    sc.render.resolution_y = FH * SS
    # ortho_scale spans the longer edge; frame the character to CHAR_PX and put
    # the ground where the sprite's anchor is
    long_px = max(FW, FH) * SS
    world_h = rig.CHAR_HEIGHT * math.cos(rig.ELEVATION)
    px_per_unit = CHAR_PX * SS / world_h
    cam.data.ortho_scale = long_px / px_per_unit
    ground_below_centre = (AY - FH / 2.0) * SS / px_per_unit
    focus_z = ground_below_centre / math.cos(rig.ELEVATION)
    d = 14.0
    cam.location = (
        d * math.cos(rig.ELEVATION) * math.sin(rig.AZIMUTH),
        -d * math.cos(rig.ELEVATION) * math.cos(rig.AZIMUTH),
        focus_z + d * math.sin(rig.ELEVATION),
    )
    sc.eevee.taa_render_samples = 8 if QUICK else 32

    # materials, one per palette group
    mats = {}
    for name in ORDER:
        m = bpy.data.materials.get({"cloth": "ExileBody", "leather": "ExileJoints",
                                    "steel": "SwordSteel", "gold": "SwordTrim",
                                    "grip": "SwordGrip"}.get(name, ""))
        if m is None:
            m = rig.flat_material("Exile" + name.title(), (0.5, 0.5, 0.5))
        mats[name] = m
    # the blade edge shares the steel group
    edge = bpy.data.materials.get("SwordEdge")
    if edge is not None:
        mats["steel_edge"] = edge

    hood = rig.flat_material("ExileHood", (0.5, 0.5, 0.5))
    mats["hood"] = hood
    for o in bpy.data.objects:
        if o.type == 'MESH' and "Surface" in o.name:
            split_head(o, mats["cloth"], hood)
    return arm, sword, cam, mats


def apply_palette(mats, emission):
    """Point every material either at its palette's mid tone (for the lit pass)
    or at its flat identifying colour (for the ID pass)."""
    for name in ORDER:
        idc, ramp = GROUPS[name]
        mid = hex_to_rgb(ramp[len(ramp) // 2 + (1 if len(ramp) > 3 else 0)])
        lin = tuple(srgb_to_linear(mid))
        set_material_colour(mats[name], idc if emission else lin, emission)
    if "steel_edge" in mats:
        idc, ramp = GROUPS["steel"]
        lin = tuple(srgb_to_linear(hex_to_rgb(ramp[-1])))
        set_material_colour(mats["steel_edge"], idc if emission else lin, emission)
    bpy.context.scene.render.film_transparent = True
    if emission:
        bpy.context.scene.world.node_tree.nodes["Background"].inputs[1].default_value = 0.0
    else:
        bpy.context.scene.world.node_tree.nodes["Background"].inputs[1].default_value = 0.42


def render_np(path):
    bpy.context.scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
    img = bpy.data.images.load(path)
    a = np.array(img.pixels[:], dtype=np.float32).reshape(img.size[1], img.size[0], 4)
    bpy.data.images.remove(img)
    return a[::-1]


def frames_of(act, f0f, f1f, n, loop):
    r = act.frame_range
    a, b = int(r[0]), int(r[1])
    f0 = a + (b - a) * f0f
    f1 = a + (b - a) * f1f
    # a loop must not repeat its first pose at the end, a one-shot must reach it
    return [round(f0 + (f1 - f0) * (i / n if loop else i / max(n - 1, 1)))
            for i in range(n)]


def main():
    arm, sword, cam, mats = build_scene()
    only = os.environ.get("ONLY", "")
    dirs = int(os.environ.get("DIRS", str(DIRS)))
    anims = [a for a in ANIMS if not only or a[0] in only.split(",")]
    jobs = []
    for name, clip, f0f, f1f, n, fps, loop in anims:
        act = rig.load_action(PACK, clip, arm)
        for fi, fr in enumerate(frames_of(act, f0f, f1f, n, loop)):
            for d in range(dirs):
                jobs.append((name, clip, fi, fr, d))
    print(f"{len(jobs)} frames x 2 passes", flush=True)

    for pass_name, emission in (("lit", False), ("id", True)):
        apply_palette(mats, emission)
        os.makedirs(f"{TMP}/{pass_name}", exist_ok=True)
        last_clip = None
        for i, (name, clip, fi, fr, d) in enumerate(jobs):
            if clip != last_clip:
                rig.load_action(PACK, clip, arm)
                last_clip = clip
            rig.pose_frame(arm, sword, fr, rig.facing_deg(d))
            render_np(f"{TMP}/{pass_name}/{name}_{d}_{fi}.png")
            if i % 60 == 0:
                print(f"  {pass_name} {i}/{len(jobs)}", flush=True)
    print("renders done", flush=True)


if __name__ == "__main__":
    main()
