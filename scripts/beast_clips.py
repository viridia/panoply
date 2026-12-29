"""Make the canine's clips: its leaping bites (D223), and `WalkRight`, a sidestep (D221).

Runs in Blender with `artwork/characters/canine.blend` open, through the Blender MCP's
`execute_blender_code` or a headless `--python` script:

    exec(open("/Users/talin/Projects/games/panoply/scripts/beast_clips.py").read())
    rows = make("LeapBite")

`make` keys every bone for one of `CLIPS` as a new action, `LeapBiteAction`, on the NLA track
`LeapBite`, which is how a clip is exported; run again, it replaces the clip it made. It gives what
the rig made of each second frame: where the muzzle and feet are, and how far each foot is from its
IK target, in metres, which is near 0 unless a leg is out of reach. It does not save the file.

A leaping bite starts and ends in `CombatStance`, and carries the body forward and back itself: the
actor's position stays where it is. It crouches, springs at its foe, bites, and hops back. Its
tables are its keys, eased between without overshoot, and the jaw shuts at `CONNECTS`, for the
skill's `connects`. The left one is the right one's mirror image.

`flex("Run")` bends the back through a clip that is already there, for each in `FLEX`: it turns
the bones in `FLEXED` and leaves the others' keys as they are. `make` does the same to a clip it
makes.

`WalkRight` is a loop in place, from an even blend of `Stand` and `CombatStance`. The feet go in
diagonal pairs, and one on the ground slides back as the engine moves the actor: `STEP` over the
clip's length is `SIDESTEP_NOMINAL` in `actor_animation.rs`. Played backward, it steps to the left.

Lengths are along the world's axes: the armature object is tilted 4.2°, so its own are not level
with the ground.
"""

import math

import bpy
from mathutils import Quaternion, Vector

ARMATURE = "Armature"
STANCE = "CombatStance"
FEET = ("ik.fore.foot", "ik.rearleg.foot")
KNEES = {"ik.fore.foot": "ik.fore.knee", "ik.rearleg.foot": "rearleg.knee.ik"}

# The leaping bites. At the file's 60 fps, 0.9 s.
LEAP_FRAMES = 54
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
# Flat along the ground, the neck reaching down for a shin, which is tugged back.
LOW_BODY = [
    (0, 0.00, 0.00, 0, 0, 0, 0, 0, 0),
    (11, -0.14, -0.13, -3, 0, 6, 0, 0, 6),
    (14, -0.12, -0.14, -2, -2, 8, 0, 0, 14),
    (17, 0.17, -0.06, 2, -9, 10, 0, -10, 44),
    (20, 0.47, -0.05, 0, -17, 10, 0, -26, 50),
    (22, 0.61, -0.08, -2, -21, 8, 0, -36, 32),
    (24, 0.66, -0.10, -4, -21, 6, -4, -40, 0),
    (27, 0.60, -0.12, -3, -19, 8, 10, -30, 0),
    (30, 0.52, -0.12, -2, -17, 8, -8, -20, 0),
    (33, 0.40, -0.10, 0, -10, 6, 0, -8, 8),
    (38, 0.13, 0.00, 3, 0, 2, 0, 0, 10),
    (43, -0.04, -0.06, 0, 2, 2, 0, 0, 4),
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
# Of each pair of feet: metres forward and up. One side leads by `STAGGER` frames.
LEAP_FEET = {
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
STAGGER = 1

# The sidestep, 0.47 s.
STEP_FRAMES = 28
# How far the ground goes by in a loop, in metres.
STEP = 0.392
# Of the back: degrees that `spine.rear` is tucked under, turning at the middle of the back; below 0,
# the back is hollowed. `Run` loops, so its keys go on past its ends. The spine turns back by half as
# much, about the shoulders, so that the middle rises rather than the hips sinking, and the neck
# undoes that, so that the head stays level.
FLEXED = {"spine.rear": 1.0, "spine": -0.5, "neck": 0.5}
LEAP_FLEX = [
    (0, 0),
    (11, 14),
    (18, -5),
    (21, -5),
    (27, 18),
    (33, 10),
    (38, -3),
    (43, 9),
    (54, 0),
]
FLEX = {
    # The legs reach furthest at 6, too far for the back to hollow, and gather at 21.
    "Run": [(-9, 24), (6, 0), (21, 24), (36, 0)],
    "LeapBite": LEAP_FLEX,
    "LeapBiteLeft": LEAP_FLEX,
    "LeapBiteLow": LEAP_FLEX,
}

# Between a pair of feet, on average, in metres.
SPREAD = 0.36
# How high a foot is picked up, in metres.
LIFT = 0.07
# How much of the loop a foot is in the air.
AIRBORNE = 0.46
TAU = math.tau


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


def between(one, other):
    """The pose halfway from `one` to `other`."""
    pose = {}
    for name, (q, place) in one.items():
        r, there = other[name]
        pose[name] = (q.slerp(r if q.dot(r) >= 0 else -r, 0.5), place.lerp(there, 0.5))
    return pose


def turn(axis, degrees):
    return Quaternion(axis, math.radians(degrees))


class Rig:
    """The armature and the pose a clip starts from. A clip gives, for a frame, where it puts the
    parentless bones, and each bone's turn, about the axes of the armature: X is to the right, Y
    ahead."""

    def __init__(self, arm, base):
        self.bones = arm.pose.bones
        self.base = base
        self.level = arm.matrix_world.to_3x3().inverted()
        hips = self.bones["rearleg.top.L"].bone.head_local.copy()
        hips.x = 0.0
        self.hips = hips + self.at("spine") - self.bones["spine"].bone.head_local

    def at(self, name):
        """A parentless bone's place in the pose."""
        return self.bones[name].bone.matrix_local @ self.base[name][1]

    def moved(self, right, ahead, up):
        """A distance along the world's axes, along the armature's."""
        return self.level @ Vector((right, ahead, up))

    def spine(self, body, tipped):
        """The spine's place, the body moved by `body` and turned by `tipped` about the hips."""
        return self.hips + body + tipped @ (self.at("spine") - self.hips)


def leap(body_keys, feet=LEAP_FEET, lift_share=1.0, mirrored=False):
    """A leaping bite, from its body's keys, its feet lifted by `lift_share` of theirs."""
    hand = -1 if mirrored else 1
    leading = "L" if mirrored else "R"

    def frame_of(rig, frame):
        ahead, up, pitch, neck, head, yaw, roll, jaw = eased(body_keys, frame)
        tail, swing = eased(TAIL, frame)
        tip, tip_swing = (TIP_SHARE * x for x in eased(TAIL, frame - TIP_LAG))
        yaw, roll, swing, tip_swing = (hand * x for x in (yaw, roll, swing, tip_swing))
        body = rig.moved(0.0, ahead, up)
        tipped = turn((1, 0, 0), pitch)
        places = {"spine": rig.spine(body, tipped)}
        for foot, keys in feet.items():
            for side in "LR":
                forward, lift = eased(keys, frame + (STAGGER if side == leading else 0))
                foot_moved = rig.moved(0.0, forward, lift * lift_share)
                places[f"{foot}.{side}"] = rig.at(f"{foot}.{side}") + foot_moved
                knee = f"{KNEES[foot]}.{side}"
                places[knee] = rig.at(knee) + (foot_moved + body) / 2
        turns = {
            "spine": tipped,
            "neck": turn((0, 0, 1), yaw / 2) @ turn((1, 0, 0), neck),
            "head": turn((0, 0, 1), yaw) @ turn((1, 0, 0), head) @ turn((0, 1, 0), roll),
            "jaw": turn((1, 0, 0), -jaw),
            "tail": turn((0, 0, 1), swing) @ turn((1, 0, 0), -tail - pitch),
            "tail.end": turn((0, 0, 1), tip_swing) @ turn((1, 0, 0), -tip),
        }
        return places, turns

    return frame_of


def sidestep(rig, frame):
    u = frame / STEP_FRAMES
    # The body dips as each pair of feet lands, and sways a little after them.
    bob = -0.010 * math.cos(2 * TAU * (u - AIRBORNE))
    sway = 0.012 * math.cos(TAU * (u - 0.25))
    body = rig.moved(sway, 0.0, bob)
    leaning = turn((0, 1, 0), 2.0 * math.cos(TAU * (u - 0.2)))
    places = {"spine": rig.spine(body, leaning)}
    for foot in FEET:
        for side in "LR":
            # The right forefoot goes with the left hind foot, and leaves the ground at 0.
            first = (foot == "ik.fore.foot") == (side == "R")
            v = (u if first else u + 0.5) % 1.0
            t = min(v / AIRBORNE, 1.0)
            over_ground = STEP * t * t * (3 - 2 * t)
            # Half its slide is to each side of its middle.
            slid = over_ground - STEP * v - STEP * (1 - AIRBORNE) / 2
            lift = LIFT * math.sin(math.pi * t) ** 1.5 if t < 1.0 else 0.0
            name = f"{foot}.{side}"
            stands = rig.at(name)
            middle = (SPREAD / 2) * (1 if side == "R" else -1)
            foot_moved = rig.moved(middle + slid - stands.x, 0.0, lift)
            places[name] = stands + foot_moved
            knee = f"{KNEES[foot]}.{side}"
            places[knee] = rig.at(knee) + (foot_moved + body) / 2
    turns = {
        "spine": leaning,
        # The head keeps level and still.
        "neck": leaning.inverted(),
        "tail": turn((0, 0, 1), 7 * math.cos(TAU * (u - 0.1))),
        "tail.end": turn((0, 0, 1), 7 * math.cos(TAU * (u - 0.25))),
    }
    return places, turns


# Each clip's length in frames, what makes a frame of it, and the clips whose starts it is made
# from: one, or two to blend evenly.
CLIPS = {
    "LeapBite": (LEAP_FRAMES, leap(BODY), [STANCE]),
    "LeapBiteLeft": (LEAP_FRAMES, leap(BODY, mirrored=True), [STANCE]),
    "LeapBiteLow": (LEAP_FRAMES, leap(LOW_BODY, lift_share=0.5), [STANCE]),
    "WalkRight": (STEP_FRAMES, sidestep, ["Stand", STANCE]),
}


def key_frames(rig, frames, frame_of):
    """Keys every bone over a clip."""
    last = {}
    for frame in range(frames + 1):
        places, turns = frame_of(rig, frame)
        for b in rig.bones:
            q, place = rig.base[b.name]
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


def flex_back(arm, name, action):
    """Bends the back over a clip by its `FLEX`, keying these bones' turns on every frame. What
    `spine.rear` was already tucked by is taken off first, so a clip can be flexed again."""
    curves = action.layers[0].strips[0].channelbags[0].fcurves
    start, end = (round(x) for x in action.frame_range)
    frames = range(start, end + 1)
    paths, turns = {}, {}
    for bone in FLEXED:
        path = paths[bone] = arm.pose.bones[bone].path_from_id("rotation_quaternion")
        found = [curves.find(path, index=i) for i in range(4)]
        turns[bone] = [
            Quaternion([c.evaluate(f) if c else rest for c, rest in zip(found, (1, 0, 0, 0))])
            for f in frames
        ]
        for curve in filter(None, found):
            curves.remove(curve)

    def about_level(bone, degrees):
        axes = arm.data.bones[bone].matrix_local.to_quaternion()
        return axes.inverted() @ turn((1, 0, 0), degrees) @ axes

    level = arm.data.bones["spine.rear"].matrix_local.to_quaternion()
    more = []
    for frame, q in zip(frames, turns["spine.rear"]):
        had = (level @ q.normalized() @ level.inverted()).to_euler().x
        more.append(eased(FLEX[name], frame)[0] - math.degrees(had))
    for bone, share in FLEXED.items():
        channels = [curves.new(paths[bone], index=i, group_name=bone) for i in range(4)]
        last = None
        for frame, q, degrees in zip(frames, turns[bone], more):
            q = about_level(bone, share * degrees) @ q
            if last and last.dot(q) < 0:
                q = -q
            last = q.copy()
            for channel, value in zip(channels, q):
                channel.keyframe_points.insert(frame, value).interpolation = "LINEAR"


def flex(name):
    """Flexes the back in a clip there is, the keys of bones not in `FLEXED` left as they are."""
    arm = bpy.data.objects[ARMATURE]
    track = arm.animation_data.nla_tracks[name]
    flex_back(arm, name, track.strips[0].action)


def measure(arm, frames):
    """What the rig makes of the active action, a row for each second frame, in the world."""
    rows = []
    for frame in range(0, frames + 1, 2):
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


def make(name):
    frames, frame_of, starts = CLIPS[name]
    arm = bpy.data.objects[ARMATURE]
    ad = arm.animation_data
    active, active_slot, use_nla = ad.action, ad.action_slot, ad.use_nla
    current = bpy.context.scene.frame_current
    held = {b.name: b.matrix_basis.copy() for b in arm.pose.bones}
    ad.use_nla = False
    poses = [pose_of(arm, clip) for clip in starts]
    base = between(*poses) if len(poses) == 2 else poses[0]

    track = ad.nla_tracks.get(name)
    if track:
        ad.nla_tracks.remove(track)
    old = bpy.data.actions.get(f"{name}Action")
    if old:
        bpy.data.actions.remove(old)
    action = bpy.data.actions.new(f"{name}Action")
    action.use_fake_user = True
    ad.action = action
    key_frames(Rig(arm, base), frames, frame_of)
    for curve in action.layers[0].strips[0].channelbags[0].fcurves:
        for key in curve.keyframe_points:
            key.interpolation = "LINEAR"
    if name in FLEX:
        flex_back(arm, name, action)
    rows = measure(arm, frames)

    slot = ad.action_slot
    ad.action = None
    track = ad.nla_tracks.new()
    track.name = name
    strip = track.strips.new(f"{name}Action", 0, action)
    strip.action_slot = slot
    # As the other clips' tracks are, or it would play over them.
    track.mute = True

    if active and active != action:
        ad.action, ad.action_slot = active, active_slot
    ad.use_nla = use_nla
    bpy.context.scene.frame_set(current)
    for b in arm.pose.bones:
        b.matrix_basis = held[b.name]
    return rows
