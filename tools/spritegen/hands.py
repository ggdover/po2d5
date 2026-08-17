"""Where the hands actually are through a clip, so the greatsword can be fitted
into them. Mixamo ships the animations but not the weapon."""
import bpy, sys, os, math, mathutils
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rig

pack = sys.argv[-1]
arm, sword, cam = rig.build(pack)
bpy.data.objects.remove(sword, do_unlink=True)

for clip, frames in (("great sword idle.fbx", [1, 20, 40]),
                     ("great sword slash.fbx", [1, 12, 24, 36])):
    act = rig.load_action(pack, clip, arm)
    print(f"=== {clip} ===")
    for f in frames:
        bpy.context.scene.frame_set(f)
        bpy.context.view_layer.update()
        R = arm.pose.bones["mixamorig:RightHand"]
        L = arm.pose.bones["mixamorig:LeftHand"]
        rw = arm.matrix_world @ R.matrix
        lw = arm.matrix_world @ L.matrix
        rp, lp = rw.translation, lw.translation
        span = (lp - rp)
        print(f"  frame {f:3d}: R=({rp.x:6.3f},{rp.y:6.3f},{rp.z:6.3f})"
              f" L=({lp.x:6.3f},{lp.y:6.3f},{lp.z:6.3f})"
              f" |L-R|={span.length:.3f}")
        # the bone's own axes, which is what the sword has to be built against
        for i, ax in enumerate("XYZ"):
            v = rw.col[i].to_3d().normalized()
            print(f"      RightHand {ax}: ({v.x:6.3f},{v.y:6.3f},{v.z:6.3f})")
