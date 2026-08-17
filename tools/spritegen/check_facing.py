"""Prove the eight facings and the two side-steps line up with the game.

Nothing here is derived on paper. The character's forward is measured by playing
the forward-run clip and watching which way the hips actually travel; its left
by playing the strafe-left clip. Those directions are projected through the very
camera the sprites are shot on and compared with the game's own `dir_vec`.
"""
import bpy, sys, os, math, mathutils
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rig

PACK = sys.argv[-1]
arm, sword, cam = rig.build(PACK)
# Blender caches object matrices; without this the camera still reads as
# unrotated and every projection below is quietly wrong
bpy.context.view_layer.update()
cm = cam.matrix_world.copy()
cam_right = cm.col[0].to_3d().normalized()
cam_up = cm.col[1].to_3d().normalized()


def project(v):
    """A world direction as (screen right, screen down) — y down, like the game."""
    s = mathutils.Vector((v.dot(cam_right), -v.dot(cam_up)))
    return s.normalized() if s.length > 1e-6 else s


def travel(clip, facing_deg):
    """Which way the character actually moves, in world space, at this facing."""
    act = rig.load_action(PACK, clip, arm)
    r = act.frame_range
    a, b = int(r[0]), int(r[1])
    pts = []
    for fr in (a, b):
        bx, by, bz = arm["base_rot"]
        arm.rotation_euler = (bx, by, bz + math.radians(facing_deg))
        arm.location = tuple(arm["base_loc"])
        bpy.context.scene.frame_set(fr)
        bpy.context.view_layer.update()
        pts.append(arm.matrix_world @ arm.pose.bones["mixamorig:Hips"].head)
    d = pts[1] - pts[0]
    d.z = 0
    return d


def game_dir_vec(d):
    wa = d * math.tau / 8.0
    return mathutils.Vector((math.cos(wa) - math.sin(wa),
                             (math.cos(wa) + math.sin(wa)) * 0.5)).normalized()


FWD_CLIP = "great sword run (2).fbx"     # measured FORWARD
LEFT_CLIP = "great sword strafe (3).fbx"  # measured STRAFE LEFT

print("cam_right", tuple(round(v,4) for v in cam_right))
print("cam_up   ", tuple(round(v,4) for v in cam_up))
print("cam rot  ", tuple(round(math.degrees(a),2) for a in cam.rotation_euler))
print("base_rot ", tuple(round(math.degrees(a),2) for a in arm["base_rot"]))
for d in range(4):
    v = travel(FWD_CLIP, rig.facing_deg(d))
    p = project(v)
    print(f"      projects to ({p.x:6.3f},{p.y:6.3f})")
    print(f"  d={d} phi={rig.facing_deg(d):6.1f} world travel = ({v.x:7.4f},{v.y:7.4f},{v.z:7.4f})"
          f"  angle={math.degrees(math.atan2(v.y, v.x)):7.2f}")
print(f"{'d':>2s} {'rendered forward':>18s} {'game dir_vec':>18s} {'dot':>7s}"
      f" {'rendered left':>18s} {'game +side':>18s} {'dot':>7s}")
worst_f, worst_l = 1.0, -1.0
for d in range(8):
    phi = rig.facing_deg(d)
    f = project(travel(FWD_CLIP, phi))
    l = project(travel(LEFT_CLIP, phi))
    gf = game_dir_vec(d)
    side = mathutils.Vector((-gf.y, gf.x))
    df, dl = f.dot(gf), l.dot(side)
    worst_f = min(worst_f, df)
    worst_l = max(worst_l, dl)
    print(f"{d:2d} ({f.x:6.3f},{f.y:6.3f}) ({gf.x:6.3f},{gf.y:6.3f}) {df:7.3f}"
          f" ({l.x:6.3f},{l.y:6.3f}) ({side.x:6.3f},{side.y:6.3f}) {dl:7.3f}")
print()
print(f"worst forward agreement {worst_f:.3f} (want > 0.99: the facings must be exact)")
print(f"worst left-vs-+side     {worst_l:.3f} (want < -0.7)")
print()
print("The side test only has to agree in sign. The character's left is a")
print("direction in the world; the game's +side is the screen-space perpendicular")
print("of the facing, and under a 2:1 projection those are 143 degrees apart on")
print("the diagonals rather than 180. What matters is that it is never positive,")
print("because that would mean the two side-steps are the wrong way round.")
print()
print("VERDICT:", "facings and side-steps agree with the game"
      if worst_f > 0.99 and worst_l < -0.7 else "MISMATCH")
