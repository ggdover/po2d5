"""The isometric render rig for ASHEN EXILE's player sprites.

Builds a scene from the Great Sword Pack: the Y Bot character, a greatsword
fitted into its hands (Mixamo ships the animations but not the weapon), a
2:1 dimetric orthographic camera matching the game's own projection, and a
three-point light rig fixed in world space so a character turning through the
eight facings turns through the light as well.

Imported by the render scripts; also runnable on its own for a test frame:
    python3 tools/spritegen/rig.py "Great Sword Pack" /tmp/out.png
"""
import bpy, os, math, mathutils

# The game projects world to screen with sx=(x-y)*16, sy=(x+y)*8. That is a 2:1
# dimetric view: azimuth 45 degrees, and an elevation whose sine is exactly 0.5.
ELEVATION = math.radians(30.0)
AZIMUTH = math.radians(45.0)

CHAR_HEIGHT = 1.805  # Y Bot, in metres, measured off the bind pose


def clear():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    for c in (bpy.data.meshes, bpy.data.materials, bpy.data.actions,
              bpy.data.armatures, bpy.data.objects):
        for item in list(c):
            try:
                c.remove(item)
            except Exception:
                pass


def flat_material(name, colour, rough=0.75, metal=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*colour, 1.0)
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = metal
    return m


def build_sword(arm):
    """A greatsword, since the Y Bot has none and every clip is holding one.

    Built from boxes so it reads at 64 pixels, and parented to the right hand
    so it follows whatever the animation does with it.
    """
    parts = []

    def box(name, size, at, mat):
        bpy.ops.mesh.primitive_cube_add(size=1.0, location=at)
        o = bpy.context.object
        o.name = name
        o.scale = size
        o.data.materials.append(mat)
        parts.append(o)
        return o

    steel = flat_material("SwordSteel", (0.62, 0.66, 0.72), rough=0.35, metal=0.85)
    edge = flat_material("SwordEdge", (0.86, 0.90, 0.96), rough=0.22, metal=0.9)
    grip = flat_material("SwordGrip", (0.20, 0.15, 0.11), rough=0.9)
    gold = flat_material("SwordTrim", (0.55, 0.42, 0.18), rough=0.45, metal=0.7)

    # the blade runs up +Z from the grip; the hand will rotate the whole thing
    box("blade", (0.075, 0.020, 0.62), (0.0, 0.0, 0.66), steel)
    box("blade_edge", (0.086, 0.008, 0.60), (0.0, 0.0, 0.66), edge)
    box("tip", (0.045, 0.016, 0.10), (0.0, 0.0, 1.02), edge)
    box("guard", (0.30, 0.045, 0.045), (0.0, 0.0, 0.31), gold)
    box("grip", (0.035, 0.035, 0.26), (0.0, 0.0, 0.16), grip)
    box("pommel", (0.065, 0.055, 0.06), (0.0, 0.0, 0.02), gold)

    for p in parts:
        p.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    bpy.ops.object.join()
    sword = bpy.context.object
    sword.name = "Greatsword"
    # join() leaves the result in the active part's local space, so the object
    # still carries that part's scale. Bake it, or setting matrix_world later
    # blows the sword up to the size of a barn.
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    return sword


def facing_deg(d):
    """The armature's Z rotation for the game's facing index `d`.

    Not derived on paper: measured, by playing the forward-run clip and watching
    which way the hips travel. That gives forward_angle = rotation - 90. The game
    wants facing `d` along world angle d*45, and the game's +y is Blender's -Y,
    so the rotation needed is 90 - d*45.

    check_facing.py proves it end to end. Getting it wrong is a whole facing out,
    which reads as the exile walking sideways at everything.
    """
    return 90.0 - d * 45.0


def pose_frame(arm, sword, frame, facing_deg, keep_height=True):
    """Put the rig into one renderable frame: the given clip frame, turned to
    the given facing, with the clip's root motion taken out so the character
    stays under the camera instead of walking out of shot.

    The recentring has to be measured from a zeroed location, or each frame
    compounds the last one's offset and the character drifts away.
    """
    # The FBX import carries a Y-up to Z-up conversion on the armature object.
    # Overwriting the whole euler throws it away and lays the character on its
    # back, so the facing is added onto the imported rotation instead.
    bx, by, bz = arm["base_rot"]
    arm.rotation_euler = (bx, by, bz + math.radians(facing_deg))
    arm.location = tuple(arm["base_loc"])
    bpy.context.scene.frame_set(int(frame))
    bpy.context.view_layer.update()
    hip = arm.matrix_world @ arm.pose.bones["mixamorig:Hips"].head
    # horizontal travel is root motion and goes; vertical is the jump and stays
    bl = arm["base_loc"]
    arm.location = (bl[0] - hip.x, bl[1] - hip.y, bl[2])
    bpy.context.view_layer.update()
    place_sword(arm, sword)


# where along the grip the right fist closes, in the sword's own space
GRIP_AT = 0.225


def place_sword(arm, sword):
    """Put the sword in the right fist for the current frame.

    Measured off the rig rather than guessed: through every clip the hands stay
    a fixed 0.20 m apart along the grip, and that axis lines up with the hand
    bone's -Z. So the blade runs along -Z of the hand and the left hand falls
    naturally onto the grip below the right.
    """
    hand = arm.pose.bones["mixamorig:RightHand"]
    hw = arm.matrix_world @ hand.matrix
    pos = hw.translation
    hx = hw.col[0].to_3d().normalized()
    hy = hw.col[1].to_3d().normalized()
    hz = hw.col[2].to_3d().normalized()

    blade = -hz                      # the sword's +Z: out of the fist
    flat = hy                        # the flat of the blade follows the fingers
    flat = (flat - blade * flat.dot(blade)).normalized()
    side = blade.cross(flat).normalized()

    m = mathutils.Matrix.Identity(4)
    for i, v in enumerate((flat, side, blade)):
        m[0][i], m[1][i], m[2][i] = v.x, v.y, v.z
    m.translation = pos - blade * GRIP_AT
    sword.matrix_world = m
    _ = hx


def build_lights():
    """Fixed in world space, so turning the character turns it through the
    light — which is most of what makes eight facings readable."""
    def sun(name, energy, rot, colour):
        d = bpy.data.lights.new(name, type='SUN')
        d.energy = energy
        d.color = colour
        d.angle = math.radians(12.0)
        o = bpy.data.objects.new(name, d)
        o.rotation_euler = [math.radians(a) for a in rot]
        bpy.context.collection.objects.link(o)
        return o

    # key from the camera's upper left, the way the game's own art is lit
    sun("Key", 3.1, (52, 0, 20), (1.0, 0.94, 0.85))
    # cold fill from the opposite side, so the shadow side is not black
    sun("Fill", 0.65, (66, 0, 205), (0.42, 0.50, 0.78))
    # a hard rim from behind to pull the silhouette off the background
    sun("Rim", 2.1, (108, 0, 128), (0.74, 0.82, 1.0))
    if bpy.context.scene.world is None:
        bpy.context.scene.world = bpy.data.worlds.new("World")
    bpy.context.scene.world.use_nodes = True
    bg = bpy.context.scene.world.node_tree.nodes["Background"]
    bg.inputs[0].default_value = (0.10, 0.11, 0.16, 1.0)
    bg.inputs[1].default_value = 0.42


def build_camera(res, char_px):
    """2:1 dimetric orthographic, framed so the character is `char_px` tall in a
    `res`-pixel frame."""
    cam_data = bpy.data.cameras.new("IsoCam")
    cam_data.type = 'ORTHO'
    # a vertical edge projects to cos(elevation) of its length
    world_h = CHAR_HEIGHT * math.cos(ELEVATION)
    cam_data.ortho_scale = world_h * res / char_px
    cam = bpy.data.objects.new("IsoCam", cam_data)
    bpy.context.collection.objects.link(cam)
    d = 12.0
    # aimed at the middle of the character rather than the origin it stands on,
    # so the head is in frame
    focus = mathutils.Vector((0.0, 0.0, CHAR_HEIGHT * 0.52))
    cam.location = focus + mathutils.Vector((
        d * math.cos(ELEVATION) * math.sin(AZIMUTH),
        -d * math.cos(ELEVATION) * math.cos(AZIMUTH),
        d * math.sin(ELEVATION),
    ))
    cam.rotation_euler = (math.pi / 2 - ELEVATION, 0.0, AZIMUTH)
    bpy.context.scene.camera = cam
    return cam


def setup_render(res, samples=16):
    s = bpy.context.scene
    s.render.engine = 'BLENDER_EEVEE'
    s.render.resolution_x = res
    s.render.resolution_y = res
    s.render.resolution_percentage = 100
    s.render.film_transparent = True
    s.render.image_settings.file_format = 'PNG'
    s.render.image_settings.color_mode = 'RGBA'
    s.render.image_settings.compression = 0
    s.render.fps = 30
    try:
        s.eevee.taa_render_samples = samples
    except Exception:
        pass
    for attr, val in (("use_gtao", True), ("use_shadows", True)):
        try:
            setattr(s.eevee, attr, val)
        except Exception:
            pass
    try:
        s.view_settings.view_transform = 'Standard'
    except Exception:
        pass


def build(pack, res=256, char_px=176):
    """The whole scene. Returns (armature, sword, camera)."""
    clear()
    bpy.ops.import_scene.fbx(filepath=os.path.join(pack, "Y Bot.fbx"))
    arm = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
    arm.name = "YBot"

    # Y Bot ships untextured; give it the exile's own colouring
    surface = flat_material("ExileBody", (0.235, 0.255, 0.365))
    joints = flat_material("ExileJoints", (0.145, 0.150, 0.225))
    for o in bpy.data.objects:
        if o.type != 'MESH':
            continue
        o.data.materials.clear()
        o.data.materials.append(joints if "Joints" in o.name else surface)

    sword = build_sword(arm)
    build_lights()
    cam = build_camera(res, char_px)
    setup_render(res)
    # the character stands on the origin and spins about it, on top of whatever
    # orientation the importer gave it
    arm.rotation_mode = 'XYZ'
    arm["base_rot"] = tuple(arm.rotation_euler)
    arm["base_loc"] = tuple(arm.location)
    return arm, sword, cam


def assign_action(arm, act):
    if arm.animation_data is None:
        arm.animation_data_create()
    arm.animation_data.action = act
    try:
        if len(act.slots):
            arm.animation_data.action_slot = act.slots[0]
    except AttributeError:
        pass


def load_action(pack, filename, arm):
    """Pull one clip out of its FBX and hand it to the Y Bot rig."""
    before = set(bpy.data.actions.keys())
    bpy.ops.import_scene.fbx(filepath=os.path.join(pack, filename))
    new = [a for a in bpy.data.actions if a.name not in before]
    for o in list(bpy.data.objects):
        if o.type == 'ARMATURE' and o is not arm:
            bpy.data.objects.remove(o, do_unlink=True)
    if not new:
        raise RuntimeError(f"no action in {filename}")
    act = new[-1]
    assign_action(arm, act)
    return act


if __name__ == "__main__":
    import sys
    pack = sys.argv[-2]
    out = sys.argv[-1]
    arm, sword, cam = build(pack)
    load_action(pack, "great sword idle.fbx", arm)
    bpy.context.scene.frame_set(20)
    bpy.context.view_layer.update()
    place_sword(arm, sword)
    bpy.context.scene.render.filepath = out
    bpy.ops.render.render(write_still=True)
    print("wrote", out)
