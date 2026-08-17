"""Which locomotion clip goes which way. Mixamo names do not say whether a
strafe goes left or right, or whether a walk is forwards or backwards, so this
measures where the hips actually travel over each clip."""
import bpy, os, sys, math

PACK = sys.argv[-1]
CANDIDATES = [
    "great sword walk.fbx", "great sword walk (2).fbx",
    "great sword run.fbx", "great sword run (2).fbx",
    "great sword strafe.fbx", "great sword strafe (2).fbx",
    "great sword strafe (3).fbx", "great sword strafe (4).fbx",
    "great sword idle.fbx", "great sword turn.fbx", "great sword turn (2).fbx",
    "great sword 180 turn.fbx",
]

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.fbx(filepath=os.path.join(PACK, "Y Bot.fbx"))
arm = next(o for o in bpy.data.objects if o.type == 'ARMATURE')

def assign(act):
    if arm.animation_data is None:
        arm.animation_data_create()
    arm.animation_data.action = act
    # Blender 4.4+ puts fcurves in slots; without picking one nothing animates
    try:
        slots = act.slots
        if len(slots):
            arm.animation_data.action_slot = slots[0]
    except AttributeError:
        pass

print(f"{'clip':32s} {'frames':>7s}  {'dx':>7s} {'dy':>7s} {'dz':>7s}   reading")
for f in CANDIDATES:
    path = os.path.join(PACK, f)
    if not os.path.exists(path):
        continue
    before = set(bpy.data.actions.keys())
    bpy.ops.import_scene.fbx(filepath=path)
    new = [a for a in bpy.data.actions if a.name not in before]
    # the imported file brings its own armature; drop it, keep only the action
    for o in list(bpy.data.objects):
        if o.type == 'ARMATURE' and o is not arm:
            bpy.data.objects.remove(o, do_unlink=True)
    if not new:
        continue
    act = new[-1]
    assign(act)
    r = act.frame_range
    f0, f1 = int(r[0]), int(r[1])
    pos = []
    for fr in (f0, f1):
        bpy.context.scene.frame_set(fr)
        bpy.context.view_layer.update()
        pb = arm.pose.bones["mixamorig:Hips"]
        pos.append(arm.matrix_world @ pb.head)
    d = [pos[1][i] - pos[0][i] for i in range(3)]
    # the character faces -Y, so -dy is forward and +dx is its left
    fwd, left, up = -d[1], d[0], d[2]
    mag = math.hypot(fwd, left)
    if mag < 0.05:
        reading = "in place"
    elif abs(fwd) > abs(left) * 1.6:
        reading = "FORWARD" if fwd > 0 else "BACKWARD"
    elif abs(left) > abs(fwd) * 1.6:
        reading = "STRAFE LEFT" if left > 0 else "STRAFE RIGHT"
    else:
        reading = f"diagonal fwd={fwd:+.2f} left={left:+.2f}"
    print(f"{f:32s} {f0:3d}..{f1:<3d} {d[0]:7.3f} {d[1]:7.3f} {d[2]:7.3f}   {reading}")
