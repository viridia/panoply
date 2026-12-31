"""Make the reshari's `Manacled` clip: hung by the wrists from two `WallManacles`, legs spread.

Runs in Blender with `artwork/characters/reshari.blend` open, through the Blender MCP's
`execute_blender_code` or a headless `--python` script:

    exec(open("/Users/talin/Projects/games/panoply/scripts/reshari_clips.py").read())
    print(make())

`make` keys every bone as a new action, `ManacledAction`, on the NLA track `Manacled`, which is how a
clip is exported; run again, it replaces the clip it made. It gives how far the hips sank, and the
worst of each measure over the clip: how far a wrist is from its cuff and an ankle from its place,
in metres, and how much of the arm's length was used, which 1 would lock straight. It does not save
the file.

The cuffs do not move, so the wrists stay at `CUFF` and the arms are solved to them on every frame,
whatever the body does. `CUFF` is where a manacle's cuff is from the actor's feet: the manacles 1 m
apart, the actor midway between them. Move them and it must be measured again.

Lengths are in metres and turns in degrees, X to the right, Y ahead, Z up.
"""

import math

import bpy
from mathutils import Matrix, Quaternion, Vector

ARMATURE = "Armature"
CLIP = "Manacled"
# 5 s, at the file's 60 fps: two breaths.
FRAMES = 300
BREATHS = 2

CUFF = Vector((0.5, -0.06, 1.29))
# How much of the arm's length the wrist is from the shoulder at rest: taut, but not locked.
TAUT = 0.965
ANKLE = Vector((0.47, 0.02, 0.077))
# How far each foot turns out.
TOES_OUT = 28

# What he does over his breathing: raises his head and looks about, then strains at the chains and
# gives up.
#   frame  head up  head left  strain
WEARY = [
    (0, 0, 0, 0.0),
    (95, 0, 0, 0.0),
    (130, 30, 10, 0.0),
    (165, 30, 8, 0.0),
    (195, 26, -14, 0.0),
    (212, 14, -8, 0.9),
    (226, 16, -6, 1.0),
    (250, -4, 0, 0.0),
    (300, 0, 0, 0.0),
]

X, Y, Z = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, 0, 1))


def eased(keys, frame):
    """The values at `frame` of `keys`, easing in and out of each."""
    for before, after in zip(keys, keys[1:]):
        if frame <= after[0]:
            t = (frame - before[0]) / (after[0] - before[0])
            t = t * t * (3 - 2 * t)
            return [a + (b - a) * t for a, b in zip(before[1:], after[1:])]
    return list(keys[-1][1:])


def update():
    bpy.context.view_layer.update()


class Poser:
    """Poses the armature from the start of `Stand`, bone by bone, each turned about its head."""

    def __init__(self, arm):
        self.bones = arm.pose.bones
        ad = arm.animation_data
        stand = next(t.strips[0].action for t in ad.nla_tracks if t.name == "Stand")
        ad.action, ad.action_slot = stand, stand.slots[0]
        bpy.context.scene.frame_set(0)
        update()
        self.base = {b.name: b.matrix_basis.copy() for b in self.bones}
        ad.action = None

    def turn(self, name, q):
        bone = self.bones[name]
        head = bone.head.copy()
        about = Matrix.Translation(head) @ q.to_matrix().to_4x4() @ Matrix.Translation(-head)
        bone.matrix = about @ bone.matrix
        update()

    def turned(self, name, axis, degrees):
        self.turn(name, Quaternion(axis, math.radians(degrees)))

    def aim(self, name, at):
        bone = self.bones[name]
        self.turn(name, (bone.tail - bone.head).rotation_difference(at - bone.head))

    def shifted(self, name, by):
        bone = self.bones[name]
        bone.matrix = Matrix.Translation(by) @ bone.matrix

    def pose(self, frame, sink):
        """Poses a frame, the hips `sink` below standing; how much of each arm's length is used."""
        for bone in self.bones:
            bone.matrix_basis = self.base[bone.name]
        for side in "LR":
            self.bones[f"forearm.{side}"].constraints["IK"].influence = 0.0
        # `shifted` reads where a bone is, which would still be the last pose.
        update()
        head_up, head_left, strain = eased(WEARY, frame)
        breath = math.sin(math.tau * BREATHS * frame / FRAMES)
        sway = math.sin(math.tau * frame / FRAMES)

        self.shifted("root", Vector((0.008 * sway, 0.03 * strain, -sink + 0.005 * breath)))
        for side, hand in (("L", -1), ("R", 1)):
            foot = self.bones[f"foot.{side}"].bone.head_local
            place = Vector((hand * ANKLE.x, ANKLE.y, ANKLE.z)) - foot
            self.shifted(f"ikFoot.{side}", place)
            # The knees point out over the toes.
            self.shifted(f"ikKnee.{side}", place + Vector((hand * 0.12, 0, 0)))
        update()
        self.turned("root", X, -5 + 2 * strain)
        self.turned("spine", X, 1.0 * breath + 3 * strain)
        self.turned("ribs", X, -9 + 2.5 * breath + 5 * strain)
        self.turned("neck", X, -12 + 0.4 * head_up)
        self.turned("head", X, -16 - 1.5 * breath + 0.6 * head_up)
        self.turned("head", Z, head_left)
        self.turned("tail", Y, 3 * sway)

        used = []
        for side, hand in (("L", -1), ("R", 1)):
            out = Quaternion(Z, math.radians(-hand * TOES_OUT))
            foot = self.bones[f"foot.{side}"]
            flat = out.to_matrix().to_4x4() @ foot.bone.matrix_local
            flat.translation = foot.head
            foot.matrix = flat
            for part in ("shoulder", "bicep", "forearm", "hand"):
                self.bones[f"{part}.{side}"].matrix_basis.identity()
            update()
            self.turned(f"shoulder.{side}", Y, -hand * (20 + 1.5 * breath))
            used.append(self.arm(side, hand, strain))
        return used

    def arm(self, side, hand, strain):
        """Reaches the wrist to its cuff, the elbow bending down and out; how much is used."""
        bicep, forearm = self.bones[f"bicep.{side}"], self.bones[f"forearm.{side}"]
        upper, lower = bicep.bone.length, forearm.bone.length
        cuff = Vector((hand * CUFF.x, CUFF.y, CUFF.z))
        shoulder = bicep.head.copy()
        along = cuff - shoulder
        needed = along.length / (upper + lower)
        reach = min(along.length, 0.999 * (upper + lower))
        along.normalize()
        bend = Vector((hand, 0.3, -0.6))
        bend = (bend - along * bend.dot(along)).normalized()
        near = (upper**2 - lower**2 + reach**2) / (2 * reach)
        elbow = shoulder + along * near + bend * math.sqrt(max(upper**2 - near**2, 0.0))
        self.aim(f"bicep.{side}", elbow)
        self.aim(f"forearm.{side}", cuff)
        # The hands hang over the cuffs, and lift as he strains.
        self.turned(f"hand.{side}", Y, hand * (58 - 30 * strain))
        return needed

    def sink(self):
        """How far the hips sink for the arms to be `TAUT` at the clip's start."""
        low, high = 0.0, 0.5
        for _ in range(14):
            middle = (low + high) / 2
            if max(self.pose(0, middle)) < TAUT:
                low = middle
            else:
                high = middle
        return low


def key(bones, frame, last):
    """Keys every bone as it is posed, and holds the arms' IK off."""
    for bone in bones:
        if bone.rotation_mode == "QUATERNION":
            q = bone.matrix_basis.to_quaternion()
            if bone.name in last and last[bone.name].dot(q) < 0:
                q = -q
            bone.rotation_quaternion = last[bone.name] = q
            bone.keyframe_insert("rotation_quaternion", frame=frame, group=bone.name)
        else:
            q = bone.matrix_basis.to_quaternion()
            before = last.get(bone.name)
            euler = q.to_euler(bone.rotation_mode, before) if before else q.to_euler(bone.rotation_mode)
            bone.rotation_euler = last[bone.name] = euler
            bone.keyframe_insert("rotation_euler", frame=frame, group=bone.name)
        bone.keyframe_insert("location", frame=frame, group=bone.name)
    for side in "LR":
        ik = bones[f"forearm.{side}"].constraints["IK"]
        ik.keyframe_insert("influence", frame=frame, group=f"forearm.{side}")


def measure(arm):
    """The worst miss of the wrists and ankles over the active action."""
    worst = {"wrist": 0.0, "ankle": 0.0}
    for frame in range(0, FRAMES + 1, 5):
        bpy.context.scene.frame_set(frame)
        bones = arm.evaluated_get(bpy.context.evaluated_depsgraph_get()).pose.bones
        for side, hand in (("L", -1), ("R", 1)):
            for name, bone, at in (("wrist", "hand", CUFF), ("ankle", "foot", ANKLE)):
                miss = (bones[f"{bone}.{side}"].head - Vector((hand * at.x, at.y, at.z))).length
                worst[name] = max(worst[name], miss)
    return worst


def make():
    arm = bpy.data.objects[ARMATURE]
    ad = arm.animation_data
    active, active_slot, use_nla = ad.action, ad.action_slot, ad.use_nla
    current = bpy.context.scene.frame_current
    ad.use_nla = False
    poser = Poser(arm)

    track = ad.nla_tracks.get(CLIP)
    if track:
        ad.nla_tracks.remove(track)
    old = bpy.data.actions.get(f"{CLIP}Action")
    if old:
        bpy.data.actions.remove(old)
    sink = poser.sink()
    action = bpy.data.actions.new(f"{CLIP}Action")
    action.use_fake_user = True
    last, used = {}, 0.0
    for frame in range(FRAMES + 1):
        # Unassigned while posing, or an update would put back what is already keyed.
        ad.action = None
        used = max(used, *poser.pose(frame, sink))
        ad.action = action
        if action.slots:
            ad.action_slot = action.slots[0]
        key(arm.pose.bones, frame, last)
    for curve in action.layers[0].strips[0].channelbags[0].fcurves:
        for point in curve.keyframe_points:
            point.interpolation = "LINEAR"
    found = {"sink": sink, "used": used, **measure(arm)}

    slot = ad.action_slot
    ad.action = None
    track = ad.nla_tracks.new()
    track.name = CLIP
    strip = track.strips.new(f"{CLIP}Action", 0, action)
    strip.action_slot = slot
    # Or it would play over the action being edited.
    track.mute = True
    if active and active != action:
        ad.action, ad.action_slot = active, active_slot
    ad.use_nla = use_nla
    bpy.context.scene.frame_set(current)
    return found
