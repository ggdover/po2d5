"""Report what is actually inside the Great Sword Pack, so the render rig can be
built against the real rig rather than an assumption about Mixamo exports."""
import bpy, os, sys

PACK = sys.argv[-1]

def clear():
    bpy.ops.wm.read_factory_settings(use_empty=True)

def action_range(a):
    try:
        r = a.frame_range
        return int(r[0]), int(r[1])
    except Exception:
        return 0, 0

clear()
bpy.ops.import_scene.fbx(filepath=os.path.join(PACK, "Y Bot.fbx"))
arm = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
print("=== Y Bot ===")
print("  armature matrix_world:", [tuple(round(v, 3) for v in row) for row in arm.matrix_world])
print("  armature scale:", tuple(round(v, 4) for v in arm.scale))
# where the bones actually are, in world space
import mathutils
for name in ["mixamorig:Hips", "mixamorig:Head", "mixamorig:LeftFoot",
             "mixamorig:RightHand", "mixamorig:LeftHand"]:
    b = arm.data.bones.get(name)
    if b:
        w = arm.matrix_world @ b.head_local
        print(f"  {name:24s} world head = ({w.x:7.3f}, {w.y:7.3f}, {w.z:7.3f})")
mins = [1e9]*3; maxs = [-1e9]*3
for o in bpy.data.objects:
    if o.type == 'MESH':
        for c in o.bound_box:
            w = o.matrix_world @ mathutils.Vector(c)
            for i in range(3):
                mins[i] = min(mins[i], w[i]); maxs[i] = max(maxs[i], w[i])
print("  world bbox min:", [round(v,3) for v in mins])
print("  world bbox max:", [round(v,3) for v in maxs])
print("  world size    :", [round(maxs[i]-mins[i],3) for i in range(3)])

print("=== animations ===")
names = sorted(f for f in os.listdir(PACK) if f.lower().endswith(".fbx") and f != "Y Bot.fbx")
for f in names:
    clear()
    bpy.ops.import_scene.fbx(filepath=os.path.join(PACK, f))
    objs = [(o.type, o.name) for o in bpy.data.objects]
    acts = [(a.name, action_range(a)) for a in bpy.data.actions]
    has_mesh = any(t == 'MESH' for t, _ in objs)
    rng = acts[0][1] if acts else (0, 0)
    print(f"  {f:38s} objs={len(objs)} mesh={has_mesh} acts={len(acts)} frames={rng[0]}..{rng[1]} fps={bpy.context.scene.render.fps}")
