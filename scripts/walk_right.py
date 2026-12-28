"""Make the humanoid's `WalkRight`: a looping step to its right, in place (D221).

Runs in Blender with `artwork/characters/humanoid-armature.blend` open, through the Blender MCP's
`execute_blender_code` or a headless `--python` script:

    exec(open("/Users/talin/Projects/games/panoply/scripts/walk_right.py").read())
    rows = make()

`make` keys every bone as a new action `WalkRightAction` on the NLA track `WalkRight`, which is how
a clip is exported; run again, it replaces the clip it made. It gives what the rig made of each
second frame: where the hips and ankles are, how far each knee bends, in degrees, and how far each
ankle and wrist is from its IK target, in metres, which is near 0 unless a limb is out of reach. It
does not save the file.

The pose is an even blend of `Stand` and `CombatStance`. The right foot is picked up and put down to
the right, then the left is drawn in after it, while the hips sway over whichever foot stands and
dip as each lands. A foot on the ground slides back as the engine moves the actor: `STEP` over the
clip's length is the speed it is made for, `SIDESTEP_NOMINAL` in `actor_animation.rs`. Played
backward, it is a step to the left.

Another species needs the names of its own armature, bones and stances, and its own numbers: they
are the humanoid's size and gait.
"""

import math

import bpy
from mathutils import Quaternion, Vector

ARMATURE = "HumanoidArmature"
NAME = "WalkRight"
# At the file's 60 fps, 0.67 s.
FRAMES = 40
# How far the ground goes by in a loop, in metres.
STEP = 0.56
# Between the ankles with the feet together, in metres.
NARROW = 0.28
# How high a foot is picked up, in metres.
LIFT = 0.065
# When the feet leave the ground and land, as parts of the loop. The right leaves at 0.
R_LAND, L_LIFT, L_LAND = 0.42, 0.50, 0.92
TAU = math.tau


def ease(t):
    t = min(max(t, 0.0), 1.0)
    return t * t * (3 - 2 * t)


def foot(u, lift, land):
    """How far a foot has gone over the ground at `u`, and its height, each as a part of 1."""
    if u <= lift:
        return 0.0, 0.0
    if u >= land:
        return 1.0, 0.0
    t = (u - lift) / (land - lift)
    return ease(t), math.sin(math.pi * t) ** 1.5


def pose_of(arm, clip):
    """Each control's rotation and location at the start of `clip`."""
    ad = arm.animation_data
    act = next(t.strips[0].action for t in ad.nla_tracks if t.name == clip)
    for b in arm.pose.bones:
        b.matrix_basis.identity()
    ad.action = act
    ad.action_slot = act.slots[0]
    bpy.context.scene.frame_set(0)
    bpy.context.view_layer.update()
    found = {b.name: (b.matrix_basis.to_quaternion(), b.location.copy()) for b in arm.pose.bones}
    ad.action = None
    return found


def key_frames(arm, action, base):
    """Keys every bone of `arm` over the loop, from the pose `base`."""
    bones = arm.pose.bones

    def at(name):
        """A parentless control's place in the blended pose."""
        return bones[name].bone.matrix_local @ base[name][1]

    rest = {n: at(n) for n in ("hips", "heelIK.L", "heelIK.R")}
    # The sway is about the middle of the feet, not either stance's own shift of weight.
    center = Vector((0.0, rest["hips"].y, rest["hips"].z))
    last = {}
    for frame in range(FRAMES + 1):
        u = frame / FRAMES
        root = STEP * u
        rx, rz = foot(u, 0.0, R_LAND)
        lx, lz = foot(u, L_LIFT, L_LAND)
        right, left = rest["heelIK.R"], rest["heelIK.L"]
        places = {
            "heelIK.R": Vector((NARROW / 2 + STEP * rx - root, right.y, right.z + LIFT * rz)),
            "heelIK.L": Vector((-NARROW / 2 + STEP * lx - root, left.y, left.z + LIFT * lz)),
        }
        # Over the left foot as the right lifts, then falling to the right and over it as the left
        # is drawn in; down as each foot takes the weight, with a little give.
        sway = -0.042 * math.cos(TAU * (u - 0.04))
        bob = -0.014 * math.cos(TAU * (u - 0.47)) - 0.011 * math.cos(2 * TAU * (u - 0.50))
        hips = center + Vector((sway, 0.0, bob))
        lean = math.radians(2.5) * math.cos(TAU * (u - 0.22))
        moved = hips - rest["hips"]
        places["hips"] = hips
        # The hands hang from the body, a little behind it.
        swing = -0.030 * math.cos(TAU * (u - 0.22))
        fore = 0.022 * math.sin(TAU * (u - 0.10))
        for side, sign in (("L", 1), ("R", -1)):
            drift = Vector((swing, sign * fore, bob * 0.8))
            hang = Vector((moved.x, moved.y, 0.0))
            places[f"handIK.{side}"] = at(f"handIK.{side}") + hang + drift
            places[f"elbowIK.{side}"] = at(f"elbowIK.{side}") + hang + drift * 0.5
            heel = places[f"heelIK.{side}"]
            shift = ((heel.x - rest[f"heelIK.{side}"].x) + moved.x) / 2
            places[f"kneeIK.{side}"] = at(f"kneeIK.{side}") + Vector((shift, 0.0, 0.0))
        # Each bone's turn, about an axis of the armature. The toes trail as a foot is picked up.
        turns = {
            "hips": ((0, 1, 0), -lean * 0.5),
            "ribs": ((0, 1, 0), lean),
            "neck": ((0, 1, 0), -lean * 0.5),
            "heelIK.L": ((1, 0, 0), -math.radians(9) * lz),
            "heelIK.R": ((1, 0, 0), -math.radians(9) * rz),
        }

        for b in bones:
            q, place = base[b.name]
            q = q.copy()
            if b.name in places:
                place = b.bone.matrix_local.inverted() @ places[b.name]
            if b.name in turns:
                axes = b.bone.matrix_local.to_quaternion()
                q = axes.inverted() @ Quaternion(*turns[b.name]) @ axes @ q
            b.location = place
            before = last.get(b.name)
            if b.rotation_mode == "QUATERNION":
                if before and before.dot(q) < 0:
                    q = -q
                b.rotation_quaternion = last[b.name] = q
                b.keyframe_insert("rotation_quaternion", frame=frame, group=b.name)
            else:
                mode = b.rotation_mode
                e = q.to_euler(mode, before) if before else q.to_euler(mode)
                b.rotation_euler = last[b.name] = e
                b.keyframe_insert("rotation_euler", frame=frame, group=b.name)
            b.keyframe_insert("location", frame=frame, group=b.name)

    # The arms' IK is on throughout, or the clip takes whatever was evaluated last (D55).
    for side in "LR":
        ik = bones[f"forearm.{side}"].constraints["IK"]
        ik.influence = 1.0
        for frame in (0, FRAMES):
            ik.keyframe_insert("influence", frame=frame, group=f"forearm.{side}")
    for curve in action.layers[0].strips[0].channelbags[0].fcurves:
        for key in curve.keyframe_points:
            key.interpolation = "LINEAR"


def measure(arm):
    """What the rig makes of the active action, a row for each second frame."""
    rows = []
    for frame in range(0, FRAMES + 1, 2):
        bpy.context.scene.frame_set(frame)
        p = arm.evaluated_get(bpy.context.evaluated_depsgraph_get()).pose.bones
        row = {"frame": frame, "hips": p["hips"].head.copy()}
        for s in "LR":
            hip, knee, ankle = p[f"thigh.{s}"].head, p[f"shin.{s}"].head, p[f"shin.{s}"].tail
            row[f"ankle{s}"] = ankle.copy()
            row[f"knee{s}"] = math.degrees((knee - hip).angle(ankle - knee))
            row[f"ankle_miss{s}"] = (ankle - p[f"heelIK.{s}"].head).length
            row[f"wrist_miss{s}"] = (p[f"forearm.{s}"].tail - p[f"handIK.{s}"].head).length
        rows.append(row)
    return rows


def make():
    arm = bpy.data.objects[ARMATURE]
    ad = arm.animation_data
    active, active_slot, use_nla = ad.action, ad.action_slot, ad.use_nla
    frame = bpy.context.scene.frame_current
    held = {b.name: b.matrix_basis.copy() for b in arm.pose.bones}
    ad.use_nla = False

    stand, stance = pose_of(arm, "Stand"), pose_of(arm, "CombatStance")
    base = {}
    for name, (q, place) in stand.items():
        r, other = stance[name]
        base[name] = (q.slerp(r if q.dot(r) >= 0 else -r, 0.5), place.lerp(other, 0.5))

    track = ad.nla_tracks.get(NAME)
    if track:
        ad.nla_tracks.remove(track)
    old = bpy.data.actions.get(f"{NAME}Action")
    if old:
        bpy.data.actions.remove(old)
    action = bpy.data.actions.new(f"{NAME}Action")
    action.use_fake_user = True
    ad.action = action
    key_frames(arm, action, base)
    rows = measure(arm)

    slot = ad.action_slot
    ad.action = None
    track = ad.nla_tracks.new()
    track.name = NAME
    strip = track.strips.new(f"{NAME}Action", 0, action)
    strip.action_slot = slot

    if active and active != action:
        ad.action, ad.action_slot = active, active_slot
    ad.use_nla = use_nla
    bpy.context.scene.frame_set(frame)
    for b in arm.pose.bones:
        b.matrix_basis = held[b.name]
    return rows
