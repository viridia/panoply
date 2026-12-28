"""Make the canine's `LeapBite`: it crouches, springs at its foe, bites, and hops back (PAN160).

Runs in Blender with `artwork/characters/canine.blend` open, through the Blender MCP's
`execute_blender_code` or a headless `--python` script:

    exec(open("/Users/talin/Projects/games/panoply/scripts/leap_bite.py").read())
    rows = make()

`make` keys every bone as a new action `LeapBiteAction` on the NLA track `LeapBite`, which is how a
clip is exported; run again, it replaces the clip it made. It gives what the rig made of each second
frame: where the muzzle and feet are, and how far each foot is from its IK target, in metres, which
is near 0 unless a leg is out of reach. It does not save the file.

The clip starts and ends in `CombatStance`, and carries the body forward and back itself: the
actor's position stays where it is. `BODY`, `TAIL` and `FEET` are its keys, eased between without
overshoot. The jaw shuts at `CONNECTS`, for the skill's `connects`.

Lengths are along the world's axes, from the stance: the armature object is tilted 4.2°, so its own
are not level with the ground.
"""

import math

import bpy
from mathutils import Matrix, Quaternion, Vector

ARMATURE = "Armature"
NAME = "LeapBite"
STANCE = "CombatStance"
# At the file's 60 fps, 0.9 s.
FRAMES = 54
# 0.37 s.
CONNECTS = 22

# Of the body: metres forward and up; degrees the nose is turned up, about the hips; then degrees on
# top of the stance's own, up for the neck, up, left and rolling right for the head, and open for
# the jaw.
#   frame  forward    up  pitch  neck  head   yaw  roll   jaw
BODY = [
    (0, 0.00, 0.00, 0, 0, 0, 0, 0, 0),
    (11, -0.13, -0.11, -5, 4, 4, 0, 0, 6),
    (14, -0.12, -0.12, -2, 6, 2, 0, 0, 14),
    (17, 0.15, 0.03, 15, 14, -6, 0, 8, 46),
    (20, 0.42, 0.12, 14, 8, -6, 0, 18, 52),
    (22, 0.55, 0.11, 10, 2, -10, 0, 26, 34),
    (24, 0.59, 0.04, 6, 1, -12, 8, 32, 0),
    (27, 0.57, -0.01, 5, 1, -8, -16, -16, 0),
    (30, 0.51, -0.02, 4, 2, -3, 9, 8, 0),
    (33, 0.41, -0.05, 3, 4, 0, 0, 0, 6),
    (38, 0.14, 0.03, 5, 6, 0, 0, 0, 10),
    (43, -0.04, -0.06, 0, 3, 2, 0, 0, 4),
    (48, -0.02, -0.03, -1, 1, 1, 0, 0, 0),
    (54, 0.00, 0.00, 0, 0, 0, 0, 0, 0),
]
# Of the tail: degrees it is raised, whatever the body's pitch, and swung right, which is against
# the head's yaw left. It stiffens for the crouch, is dragged down by the spring, streams out
# behind, whips up as the body stops, and swings as the head is shaken.
TAIL = [
    (0, 0, 0),
    (9, 22, 0),
    (14, 26, 0),
    (17, 4, 0),
    (21, 34, 2),
    (25, 46, 10),
    (28, 30, -20),
    (31, 18, 14),
    (36, -4, -8),
    (41, 20, 5),
    (46, 5, -3),
    (50, 0, 0),
]
# The tip does what the tail does this many frames later, by this much more, on top of it.
TIP_LAG = 3
TIP_SHARE = 0.8
# Of each pair of feet: metres forward and up. The right leads by `STAGGER` frames.
FEET = {
    "ik.fore.foot": [
        (0, 0.00, 0.00),
        (13, 0.00, 0.00),
        (17, 0.22, 0.24),
        (21, 0.66, 0.30),
        (25, 0.60, 0.00),
        (32, 0.60, 0.00),
        (37, 0.26, 0.09),
        (42, 0.00, 0.00),
        (54, 0.00, 0.00),
    ],
    "ik.rearleg.foot": [
        (0, 0.00, 0.00),
        (17, 0.00, 0.00),
        (20, 0.06, 0.18),
        (22, 0.22, 0.17),
        (24, 0.44, 0.08),
        (26, 0.52, 0.00),
        (31, 0.52, 0.00),
        (36, 0.18, 0.06),
        (40, 0.00, 0.00),
        (54, 0.00, 0.00),
    ],
}
KNEES = {"ik.fore.foot": "ik.fore.knee", "ik.rearleg.foot": "rearleg.knee.ik"}
STAGGER = 1


def eased(keys, frame):
    """The values at `frame` of `keys`, by monotone cubics (Fritsch and Carlson's)."""
    xs = [k[0] for k in keys]
    i = max(0, min(len(xs) - 2, sum(x <= frame for x in xs) - 1))
    t = min(max((frame - xs[i]) / (xs[i + 1] - xs[i]), 0.0), 1.0)

    def slope(n, c):
        if n in (0, len(xs) - 1):
            return 0.0
        before, after = xs[n] - xs[n - 1], xs[n + 1] - xs[n]
        a = (keys[n][c] - keys[n - 1][c]) / before
        b = (keys[n + 1][c] - keys[n][c]) / after
        if a * b <= 0:
            return 0.0
        w, v = 2 * after + before, after + 2 * before
        return (w + v) / (w / a + v / b)

    out = []
    for c in range(1, len(keys[0])):
        y0, y1, width = keys[i][c], keys[i + 1][c], xs[i + 1] - xs[i]
        out.append(
            y0 * (1 + 2 * t) * (1 - t) ** 2
            + slope(i, c) * width * t * (1 - t) ** 2
            + y1 * t * t * (3 - 2 * t)
            + slope(i + 1, c) * width * t * t * (t - 1)
        )
    return out


def pose_of(arm, clip):
    """Each bone's rotation and location at the start of `clip`."""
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


def turn(axis, degrees):
    return Quaternion(axis, math.radians(degrees))


def key_frames(arm, base):
    """Keys every bone of `arm` over the clip, from the pose `base`."""
    bones = arm.pose.bones
    level = arm.matrix_world.to_3x3().inverted()

    def at(name):
        """A parentless bone's place in the stance."""
        return bones[name].bone.matrix_local @ base[name][1]

    hips = bones["rearleg.top.L"].bone.head_local.copy()
    hips.x = 0.0
    hips += at("spine") - bones["spine"].bone.head_local
    last = {}
    for frame in range(FRAMES + 1):
        ahead, up, pitch, neck, head, yaw, roll, jaw = eased(BODY, frame)
        tail, swing = eased(TAIL, frame)
        tip, tip_swing = (TIP_SHARE * x for x in eased(TAIL, frame - TIP_LAG))
        body = level @ Vector((0.0, ahead, up))
        tipped = turn((1, 0, 0), pitch)
        places = {"spine": hips + body + tipped @ (at("spine") - hips)}
        for foot, keys in FEET.items():
            for side in "LR":
                forward, lift = eased(keys, frame + (STAGGER if side == "R" else 0))
                foot_moved = level @ Vector((0.0, forward, lift))
                places[f"{foot}.{side}"] = at(f"{foot}.{side}") + foot_moved
                knee = f"{KNEES[foot]}.{side}"
                places[knee] = at(knee) + (foot_moved + body) / 2
        # Each bone's turn, about the axes of the armature: X is to the right, Y ahead.
        turns = {
            "spine": tipped,
            "neck": turn((0, 0, 1), yaw / 2) @ turn((1, 0, 0), neck),
            "head": turn((0, 0, 1), yaw) @ turn((1, 0, 0), head) @ turn((0, 1, 0), roll),
            "jaw": turn((1, 0, 0), -jaw),
            "tail": turn((0, 0, 1), swing) @ turn((1, 0, 0), -tail - pitch),
            "tail.end": turn((0, 0, 1), tip_swing) @ turn((1, 0, 0), -tip),
        }
        for b in bones:
            q, place = base[b.name]
            q = q.copy()
            if b.name in places:
                place = b.bone.matrix_local.inverted() @ places[b.name]
            if b.name in turns:
                axes = b.bone.matrix_local.to_quaternion()
                q = axes.inverted() @ turns[b.name] @ axes @ q
            if b.name in last and last[b.name].dot(q) < 0:
                q = -q
            last[b.name] = q.copy()
            b.location, b.rotation_quaternion = place, q
            b.keyframe_insert("rotation_quaternion", frame=frame, group=b.name)
            b.keyframe_insert("location", frame=frame, group=b.name)


def measure(arm):
    """What the rig makes of the active action, a row for each second frame, in the world."""
    rows = []
    for frame in range(0, FRAMES + 1, 2):
        bpy.context.scene.frame_set(frame)
        p = arm.evaluated_get(bpy.context.evaluated_depsgraph_get()).pose.bones
        world = arm.matrix_world
        row = {"frame": frame, "muzzle": world @ p["jaw"].tail}
        for leg, foot in (("foreleg", "ik.fore.foot"), ("rearleg", "ik.rearleg.foot")):
            for s in "LR":
                tip = p[f"{leg}.foot.{s}"].tail
                row[f"{leg}.{s}"] = world @ tip
                row[f"{leg}_miss.{s}"] = (tip - p[f"{foot}.{s}"].head).length
        rows.append(row)
    return rows


def make():
    arm = bpy.data.objects[ARMATURE]
    ad = arm.animation_data
    active, active_slot, use_nla = ad.action, ad.action_slot, ad.use_nla
    frame = bpy.context.scene.frame_current
    held = {b.name: b.matrix_basis.copy() for b in arm.pose.bones}
    ad.use_nla = False
    base = pose_of(arm, STANCE)

    track = ad.nla_tracks.get(NAME)
    if track:
        ad.nla_tracks.remove(track)
    old = bpy.data.actions.get(f"{NAME}Action")
    if old:
        bpy.data.actions.remove(old)
    action = bpy.data.actions.new(f"{NAME}Action")
    action.use_fake_user = True
    ad.action = action
    key_frames(arm, base)
    for curve in action.layers[0].strips[0].channelbags[0].fcurves:
        for key in curve.keyframe_points:
            key.interpolation = "LINEAR"
    rows = measure(arm)

    slot = ad.action_slot
    ad.action = None
    track = ad.nla_tracks.new()
    track.name = NAME
    strip = track.strips.new(f"{NAME}Action", 0, action)
    strip.action_slot = slot
    # As the other clips' tracks are, or it would play over them.
    track.mute = True

    if active and active != action:
        ad.action, ad.action_slot = active, active_slot
    ad.use_nla = use_nla
    bpy.context.scene.frame_set(frame)
    for b in arm.pose.bones:
        b.matrix_basis = held[b.name]
    return rows
