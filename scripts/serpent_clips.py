"""Fit the serpent's body to its bones, and make its clips (PAN284).

Runs in Blender with `artwork/characters/serpent.blend` open, through the Blender MCP's
`execute_blender_code` or a headless `--python` script:

    exec(open("/Users/talin/Projects/games/panoply/scripts/serpent_clips.py").read())
    fit()
    make("Walk")

`fit` adds rings to the body until there are `RINGS` to a bone, weights every ring behind the head
to the bones by where it lies along them, and clears the pose. The weights are a quadratic
B-spline's: half and half at a joint, 1/8, 3/4 and 1/8 at the middle of a bone, so the body bends as
a smooth curve however its bones turn. The head and jaws, ahead of `HEAD`, are left as painted.
Run again, it changes nothing that is not out of place.

`make` keys every bone for one of `CLIPS` as a new action, `WalkAction`, on the NLA track `Walk`,
which is how a clip is exported; run again, it replaces the clip it made. Neither saves the file.

A pose is each bone's heading and pitch, about the armature's axes: the snake lies along Y, its head
ahead. To crawl, the body lies along a wave that stays still on the ground as the snake goes over
it, so that each part follows the one ahead. To threaten, it is folded into deep bends.
"""

import math

import bpy
from mathutils import Matrix, Quaternion, Vector

ARMATURE = "Armature"
MESH = "Serpent"
# From the tail to the neck.
BODY = [f"body.{i}" for i in range(13, 0, -1)]
# The bones ahead of the root, from it to the neck.
FRONT = ["body.3", "body.2", "body.1"]
SKULL, JAW = "jaw.upper", "jaw.lower"
# Metres ahead of the root.
HEAD = 0.9
RINGS = 4
# In metres: rings nearer than this along the body are one.
RING_GAP = 0.03
# Bones to a pair of bends: with fewer, the body zigzags.
WAVE_BONES = 6
TAU = math.tau

# The ground speed, in m/s, that `actor_animation.rs` plays `Walk` at its own speed for.
WALK_SPEED = 1.5
FPS = 60


def smoothstep(x):
    x = min(max(x, 0.0), 1.0)
    return x * x * (3 - 2 * x)


# --- Fitting the body to its bones ---


def joints(bones):
    """Where the body's bones meet, along Y, from the tip of the tail."""
    ends = [bones[BODY[0]].tail_local.y]
    return ends + [max(bones[n].head_local.y, bones[n].tail_local.y) for n in BODY]


def spline_weights(ends, y):
    i = max(0, min(len(BODY) - 1, sum(e <= y for e in ends) - 1))
    t = min(max((y - ends[i]) / (ends[i + 1] - ends[i]), 0.0), 1.0)
    behind = BODY[max(i - 1, 0)]
    ahead = BODY[i + 1] if i + 1 < len(BODY) else SKULL
    weights = {}
    for name, w in ((behind, (1 - t) ** 2 / 2), (BODY[i], 0.5 + t * (1 - t)), (ahead, t * t / 2)):
        weights[name] = weights.get(name, 0.0) + w
    return weights


def fit():
    import bmesh

    arm, mesh = bpy.data.objects[ARMATURE], bpy.data.objects[MESH]
    if bpy.context.object and bpy.context.object.mode != "OBJECT":
        bpy.ops.object.mode_set(mode="OBJECT")
    bones = arm.data.bones
    ends = joints(bones)
    to_arm = arm.matrix_world.inverted() @ mesh.matrix_world
    from_arm = to_arm.inverted()
    ahead = (from_arm.to_3x3() @ Vector((0, 1, 0))).normalized()

    bm = bmesh.new()
    bm.from_mesh(mesh.data)
    before = len(bm.verts)
    wanted = [
        a + (b - a) * k / RINGS for a, b in zip(ends, ends[1:]) for k in range(1, RINGS + 1)
    ]
    for y in (y for y in wanted if y < HEAD - RING_GAP):
        if min(abs((to_arm @ v.co).y - y) for v in bm.verts) > RING_GAP:
            bmesh.ops.bisect_plane(
                bm,
                geom=bm.verts[:] + bm.edges[:] + bm.faces[:],
                plane_co=from_arm @ Vector((0, y, 0)),
                plane_no=ahead,
            )
    bm.to_mesh(mesh.data)
    added = len(bm.verts) - before
    bm.free()

    fitted = 0
    for v in mesh.data.vertices:
        y = (to_arm @ v.co).y
        if y >= HEAD:
            continue
        for g in list(v.groups):
            mesh.vertex_groups[g.group].remove([v.index])
        for name, w in spline_weights(ends, y).items():
            if w > 0.002:
                mesh.vertex_groups[name].add([v.index], w, "REPLACE")
        fitted += 1
    for b in arm.pose.bones:
        b.matrix_basis = Matrix.Identity(4)
    bpy.context.scene.render.fps = FPS
    return {"added": added, "weighted": fitted, "left": len(mesh.data.vertices) - fitted}


# --- Clips ---


class Snake:
    def __init__(self, arm):
        self.arm = arm
        self.bones = arm.data.bones
        self.middle = {
            n: (self.bones[n].head_local.y + self.bones[n].tail_local.y) / 2 for n in BODY
        }
        ends = joints(self.bones)
        self.wave = WAVE_BONES * (ends[-1] - ends[0]) / len(BODY)
        self.tail = -ends[0]

    def lie_along(self, line, neck):
        """Each bone's heading, with the body laid along `line`, which gives how far right it is at
        each distance ahead of the root, from the neck's end at `neck` back to the tail."""
        headings = {}
        y, x = neck, line(neck)
        for name in reversed(BODY):
            length, step = self.bones[name].length, 0.002
            back = y
            while math.hypot(line(back) - x, y - back) < length:
                back -= step
            headings[name] = math.degrees(math.atan2(line(back) - x, y - back))
            y, x = back, line(back)
        return headings

    def fold(self, swing, phase, onset, fade):
        """Each bone's heading, in bends that turn it by up to `swing` degrees. They grow from
        nothing at the neck over `onset` metres, and fall to `fade` of that at the tip of the
        tail."""
        headings = {}
        for name, y in self.middle.items():
            depth = smoothstep((HEAD - y) / onset) * (1 - (1 - fade) * min(max(-y, 0) / self.tail, 1))
            headings[name] = swing * depth * math.sin(TAU * (y / self.wave + phase))
        return headings

    def reach_back(self, headings):
        """From the root to the tip of the tail, the body flat on the ground."""
        reach = Vector()
        for name in BODY:
            if name not in FRONT:
                bone = self.bones[name]
                turn = Quaternion((0, 0, 1), math.radians(headings[name]))
                reach += turn @ (bone.tail_local - bone.head_local)
        return reach

    def pose(self, headings, pitches, gape, neck_at=None, root=None, rolls={}):
        """Turns every bone, the mouth open by `gape` degrees. With `neck_at`, the root goes where
        that puts the neck's end, in metres right and ahead of the root's place at rest; without it
        the root is moved by `root`, or stays there. `rolls` twists bones about their length."""
        turns = {}
        for name in BODY + [SKULL]:
            turns[name] = (
                Quaternion((0, 0, 1), math.radians(headings.get(name, 0.0)))
                @ Quaternion((1, 0, 0), math.radians(pitches.get(name, 0.0)))
                @ Quaternion((0, 1, 0), math.radians(rolls.get(name, 0.0)))
            )
        turns[JAW] = turns[SKULL] @ Quaternion((1, 0, 0), math.radians(-gape))
        root = root or Vector()
        if neck_at:
            root = Vector()
            for name in FRONT:
                bone = self.bones[name]
                root -= turns[name] @ (bone.tail_local - bone.head_local)
            root = Vector((root.x + neck_at[0], root.y + neck_at[1], 0.0))
        found = {}
        for name, turned in turns.items():
            bone = self.bones[name]
            rest = bone.matrix_local.to_quaternion()
            over = turns[bone.parent.name].inverted() if bone.parent else Quaternion()
            place = Vector() if bone.parent else rest.inverted() @ root
            found[name] = (rest.inverted() @ over @ turned @ rest, place)
        return found


# The head's pitch and the neck's, in degrees: it is carried a little off the ground, level.
CARRIED = {"body.2": 5, "body.1": 15, SKULL: 1}


# The crawl's wave, in metres: its length over the ground, how far it swings to each side, and how
# much of that is left at the tip of the tail. It grows from nothing at the neck over `ONSET`.
LENGTH, SWING, FADE, ONSET = 1.6, 0.27, 0.6, 1.3
NECK = 0.93


def crawling(snake, u, length=LENGTH, swing=SWING):
    """The headings of a crawl."""

    def line(y):
        depth = smoothstep((NECK - y) / ONSET) * (1 - (1 - FADE) * min(max(-y, 0) / snake.tail, 1))
        return swing * depth * math.sin(TAU * (y / length + u))

    headings = snake.lie_along(line, NECK)
    headings[SKULL] = 0.3 * headings["body.1"]
    return headings


def crawl(snake, u):
    """The wave goes back along the body as fast as the ground does. The head keeps to its line,
    turning a little with the neck."""
    return snake.pose(crawling(snake, u), CARRIED, 0, (0.0, NECK))


# The ground speed that `actor_animation.rs` plays `Run` at its own speed for, and the wave's length
# and swing, in metres. A longer wave than the crawl's keeps the body from thrashing.
RUN_SPEED, RUN_LENGTH, RUN_SWING = 5.0, 2.5, 0.3
RUN_CARRIED = {"body.2": 8, "body.1": 16, SKULL: -8}


def run(snake, u):
    return snake.pose(crawling(snake, u, RUN_LENGTH, RUN_SWING), RUN_CARRIED, 0, (0.0, NECK))


def stand(snake, u):
    """Lying as the crawl begins, the head raised a little higher and looking slowly about."""
    headings = crawling(snake, 0)
    root = Vector((0.0, NECK, 0.0))
    for name in FRONT:
        level = Quaternion((0, 0, 1), math.radians(headings[name])) @ Quaternion(
            (1, 0, 0), math.radians(CARRIED.get(name, 0))
        )
        bone = snake.bones[name]
        root -= level @ (bone.tail_local - bone.head_local)
    root.z = 0.0
    # To one side, back, and less far to the other, with a pause at each.
    look = eased([(0, 0), (0.18, 1), (0.36, 1), (0.6, -0.7), (0.78, -0.7), (1, 0)], u)
    late = eased([(0, 0), (0.22, 1), (0.38, 1), (0.64, -0.7), (0.8, -0.7), (1, 0)], u)
    headings["body.2"] += 7 * late
    headings["body.1"] += 16 * late
    headings[SKULL] += 24 * look
    breath = math.sin(TAU * 2 * u)
    pitches = {"body.2": 9 + breath, "body.1": 21 + breath, SKULL: -9 - breath}
    return snake.pose(headings, pitches, 0, root=root)


# In seconds: the wave's time to pass one place as the snake turns on the spot.
TURN = 0.9

# In seconds: the hurt's length, and when it is thrown farthest.
HURT, THROWN = 0.42, 0.07


def hurt(snake, u):
    """From the threat, the head is thrown up, back and to the side, the folds behind it tighten,
    and it comes back past the threat before it settles."""
    t = u * HURT
    thrown = eased([(0, 0), (THROWN, 1), (0.12, 0.9), (0.32, -0.12), (HURT, 0)], t)
    threat_headings, pitches, gape = threatening(snake, 0)
    headings = dict(threat_headings)
    for name, y in snake.middle.items():
        headings[name] *= 1 + 0.14 * thrown * smoothstep((y + PLANTED) / PLANTED)
    root = snake.reach_back(threat_headings) - snake.reach_back(headings)
    for name, side, up in (("body.3", 6, 5), ("body.2", 12, 12), ("body.1", 20, 16), (SKULL, 34, 30)):
        headings[name] += side * thrown
        pitches[name] += up * thrown
    rolls = {"body.1": -8 * thrown, SKULL: -20 * thrown}
    return snake.pose(headings, pitches, gape + 20 * max(thrown, 0), root=root, rolls=rolls)


def threatening(snake, u):
    """The headings, pitches and gape of `threat`."""
    headings = snake.fold(92, 0.05, onset=1.2, fade=0.85)
    sway = [14, 11, 3, -4]
    for name, degrees, late in zip(FRONT + [SKULL], sway, (0.0, 0.05, 0.10, 0.12)):
        headings[name] = degrees * math.sin(TAU * (u - late))
    breath = math.sin(TAU * 2 * u)
    pitches = {"body.3": 40 + breath, "body.2": 80 + breath, "body.1": 36 - breath, SKULL: -4}
    return headings, pitches, 46 + 4 * breath


def threat(snake, u):
    """Folded up and still behind, reared in front, the mouth open, swaying from side to side."""
    return snake.pose(*threatening(snake, u))


def eased(keys, t):
    """The value at `t` of a curve through `keys`, each a time and a value, level at each."""
    for (t0, a), (t1, b) in zip(keys, keys[1:]):
        if t <= t1:
            return a + (b - a) * smoothstep((t - t0) / (t1 - t0))
    return keys[-1][1]


# In seconds: the strike's length, and when it connects.
STRIKE, CONNECTS = 0.6, 0.2
# How far the strike has gone, from the threat at 0 to full reach at 1: a small flinch back, as a
# cartoon's anticipation, then shot forward in 3 frames, held, and drawn in.
THRUST = [(0, 0), (0.13, -0.18), (0.15, -0.18), (CONNECTS, 1), (0.27, 1), (STRIKE, 0)]
# The mouth's opening, in degrees: widest as it goes, shut on the foe. It starts and ends as the
# threat's.
GAPE = [(0, 46), (0.15, 74), (CONNECTS, 66), (0.235, 12), (0.32, 12), (STRIKE, 46)]
# The front's pitches at full reach.
STRUCK = {"body.3": 38, "body.2": 44, "body.1": 22, SKULL: -6}
# How much of their bend the folds lose at full reach, and how far behind the root, in metres, they
# stop opening: the body from there back stays where it lies.
OPENING, PLANTED = 0.8, 2.0


def strike(snake, u):
    """The head shoots forward, the folds behind it opening for reach, then draws back into the
    threat. The tail stays where it lies."""
    t = u * STRIKE
    thrust = eased(THRUST, t)
    folded, reared, _ = threatening(snake, 0)
    headings, pitches = {}, {}
    for name, y in snake.middle.items():
        share = smoothstep((y + PLANTED) / PLANTED)
        headings[name] = folded[name] * (1 - OPENING * share * thrust)
    pitches = {n: reared[n] + (STRUCK[n] - reared[n]) * thrust for n in FRONT + [SKULL]}
    root = snake.reach_back(folded) - snake.reach_back(headings)

    # The folds carry the root sideways as they open: the front turns to keep the head on its line.
    def off_line(aim):
        x = root.x
        for name in FRONT + [SKULL]:
            level = snake.bones[name].length * math.cos(math.radians(pitches[name]))
            x -= level * math.sin(math.radians(folded[name] * (1 - max(thrust, 0)) + aim))
        return x

    start = off_line(0) - root.x
    low, high = -80.0, 80.0
    for _ in range(40):
        aim = (low + high) / 2
        if off_line(aim) > start * (1 - max(thrust, 0)):
            low = aim
        else:
            high = aim
    for name in FRONT + [SKULL]:
        headings[name] = folded[name] * (1 - max(thrust, 0)) + aim
    return snake.pose(headings, pitches, eased(GAPE, t), root=root)


# Dead: half coiled, the neck curled round to the left and twisted, so that the head lies on its side
# with the fangs showing. Headings, pitches and rolls in degrees, from the head back.
DEAD_HEADINGS = {
    SKULL: 160, "body.1": 130, "body.2": 85, "body.3": 35, "body.4": -22, "body.5": -80,
    "body.6": -50, "body.7": 40, "body.8": 85, "body.9": 50, "body.10": -30, "body.11": -84,
    "body.12": -112, "body.13": -128,
}  # fmt: skip
# The neck and head are wider than they are deep, so on their sides they lie a little higher.
DEAD_PITCHES = {SKULL: -14, "body.1": 1, "body.2": 4, "body.3": 3}
DEAD_ROLLS = {SKULL: -110, "body.1": -88, "body.2": -62, "body.3": -36, "body.4": -14}
DEAD_GAPE = 38
# In seconds: its length, when the front starts to fall, and when it lands.
DYING, FALLS, LANDS = 1.5, 0.14, 0.52


def dying(snake, u):
    """The head jerks up, then the front drops and curls over onto its side. The body writhes as it
    goes slack, the tail last."""
    t = u * DYING
    reared_headings, reared, gape = threatening(snake, 0)
    jerk = math.sin(math.pi * min(t / FALLS, 1)) * 7
    # It falls faster and faster, and bounces once.
    fallen = min(max((t - FALLS) / (LANDS - FALLS), 0), 1) ** 2
    bounce = 5 * math.sin(math.pi * min(max((t - LANDS) / 0.16, 0), 1))
    curled = smoothstep((t - 0.1) / 0.6)
    twisted = smoothstep((t - 0.2) / 0.42)
    headings = {}
    for i, name in enumerate([SKULL] + BODY[::-1]):
        a, b = reared_headings[name], DEAD_HEADINGS[name]
        if name in FRONT or name == SKULL:
            headings[name] = a + (b - a) * curled
            continue
        slack = smoothstep((t - 0.1 - 0.03 * i) / 0.8)
        writhing = smoothstep(t / 0.2) * (1 - smoothstep((t - 0.5) / (DYING - 0.55)))
        headings[name] = a + (b - a) * slack + 11 * writhing * math.sin(TAU * (1.7 * t - i / 7))
    pitches = {
        n: reared[n] + (DEAD_PITCHES[n] - reared[n]) * fallen + (bounce if n == "body.1" else 0)
        for n in DEAD_PITCHES
    }
    pitches["body.2"] += jerk
    rolls = {n: r * twisted for n, r in DEAD_ROLLS.items()}
    gape = eased([(0, gape), (FALLS, 68), (LANDS, 24), (0.75, DEAD_GAPE)], t)
    return snake.pose(headings, pitches, gape, rolls=rolls)


def dead(snake, u):
    return dying(snake, 1)


def combat_turn(snake, u):
    """The front stays reared, weaving, as the folds shuffle back and forth under it. A wave running
    through them would bend the neck double where it leaves the ground."""
    reared, pitches, gape = threatening(snake, 0)
    headings = snake.fold(92, 0.05 + 0.1 * math.sin(TAU * u), onset=1.2, fade=0.85)
    # The front follows the folds a little, to keep that bend smooth.
    follow = headings["body.3"] - snake.fold(92, 0.05, onset=1.2, fade=0.85)["body.3"]
    for name, share in (("body.3", 0.45), ("body.2", 0.2), ("body.1", 0.05), (SKULL, 0)):
        headings[name] = reared[name] + share * follow
    return snake.pose(headings, pitches, gape)


# In seconds. `actor_animation.rs` plays it at up to twice its own speed, over a step of 0.6 s, so
# each step has time for one ripple and no more.
SIDESTEP = 1.2


def combat_sidestep(snake, u):
    """The body glides across, the head up and still, as one slow ripple goes back along the
    folds."""
    headings, pitches, gape = threatening(snake, 0)
    for name, y in snake.middle.items():
        if name not in FRONT:
            behind = min(-y / snake.tail, 1)
            headings[name] += 16 * smoothstep(behind / 0.3) * math.sin(TAU * (u - 0.6 * behind))
    return snake.pose(headings, pitches, gape)


# Each clip's length in seconds, and what makes a moment of it, from 0 to 1.
CLIPS = {
    "CombatTurn": (TURN, combat_turn),
    "CombatSidestep": (SIDESTEP, combat_sidestep),
    "Stand": (5.0, stand),
    "Run": (RUN_LENGTH / RUN_SPEED, run),
    "Turn": (TURN, crawl),
    "TakeDamage": (HURT, hurt),
    "Dying": (DYING, dying),
    "Dead": (0.1, dead),
    "Strike": (STRIKE, strike),
    "Walk": (LENGTH / WALK_SPEED, crawl),
    "CombatStance": (2.4, threat),
}


def make(name):
    seconds, frame_of = CLIPS[name]
    arm = bpy.data.objects[ARMATURE]
    snake = Snake(arm)
    frames = round(seconds * FPS)
    ad = arm.animation_data or arm.animation_data_create()
    track = ad.nla_tracks.get(name)
    if track:
        ad.nla_tracks.remove(track)
    old = bpy.data.actions.get(f"{name}Action")
    if old:
        bpy.data.actions.remove(old)
    action = bpy.data.actions.new(f"{name}Action")
    action.use_fake_user = True
    ad.action = action
    last = {}
    for frame in range(frames + 1):
        for bone, (q, place) in frame_of(snake, frame / frames).items():
            p = arm.pose.bones[bone]
            p.rotation_mode = "QUATERNION"
            if bone in last and last[bone].dot(q) < 0:
                q = -q
            last[bone] = q.copy()
            p.rotation_quaternion, p.location = q, place
            p.keyframe_insert("rotation_quaternion", frame=frame, group=bone)
            if not p.parent:
                p.keyframe_insert("location", frame=frame, group=bone)
    for curve in action.layers[0].strips[0].channelbags[0].fcurves:
        for key in curve.keyframe_points:
            key.interpolation = "LINEAR"
    slot = ad.action_slot
    ad.action = None
    track = ad.nla_tracks.new()
    track.name = name
    strip = track.strips.new(f"{name}Action", 0, action)
    strip.action_slot = slot
    # As the other species' clips are, or it would play over them.
    track.mute = True
    for b in arm.pose.bones:
        b.matrix_basis = Matrix.Identity(4)
    return frames
