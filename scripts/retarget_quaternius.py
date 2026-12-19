"""Retarget clips from Quaternius's Universal Animation Library onto the humanoid armature.

Runs in a live Blender session with `artwork/characters/humanoid-armature.blend` open, through the
Blender MCP's `execute_blender_code`:

    exec(open("/Users/talin/Projects/games/panoply/scripts/retarget_quaternius.py").read())
    load_pack("/path/to/UAL2_RM.glb")
    result = retarget("Idle_Rail_Loop", "LeanRail")
    discard_pack()

`load_pack` imports a pack beside the humanoid, to compare. `retarget` bakes one of its clips onto
every bone of `HumanoidArmature`, as a new action `<name>Action` on a new NLA track `<name>`, which
is how a clip is exported; run again, it replaces a clip it made. `discard_pack` removes everything the import made, and nothing else.
None of them saves the file.

`forward`, in metres, moves the whole clip ahead of the actor's origin, where its collider stands. A
clip that leans on something has its origin under that thing, where the collider cannot go:
`LeanRail` is `Idle_Rail_Loop` with `forward=0.4`, its elbows over the near edge of a counter.

The packs are the `_RM` files, whose root bone carries the clip's travel over the ground. It is
taken out, since the engine moves an actor; `travel` in the result says how far it went.

A clip is turned 180 degrees about Z: the pack faces -Y, the humanoid +Y. The torso, head and feet
take the source's turn away from its rest pose; the limbs and hands also take its direction, since
the pack rests in a T-pose and the humanoid does not. Arms and legs are two-bone IK chains, whose
targets go where the source's wrists and ankles go, scaled by limb length. The hips' height is
scaled by the two rigs' hip heights, so a body lying on the floor stays on it. The humanoid's hand
has two controls, the thumb's curl and that of the other fingers together, which takes the average
of the source's four, each scaled so that a fist is the humanoid's fist. `retarget_smpl.py` does
the same for another source rig.
"""

import math

import bpy
from mathutils import Matrix, Vector

TARGET = "HumanoidArmature"
PACK = "QuaterniusPack"
SPACING = 1.5
# The packs are keyed at 30 fps.
SOURCE_FPS = 30
KINDS = ("objects", "actions", "armatures", "meshes", "materials", "images", "collections")

# A fist: the source's curl over all a finger's joints, and the X rotation of the humanoid's control,
# in radians. The fingers' is `Punch`'s; the thumb folds over the palm the other way.
FINGER_FIST = (4.08, 0.71)
THUMB_FIST = (2.16, -0.5)

# (humanoid bone, source bone whose rotation drives it, source bone it points at, or None to take
# only the turn away from rest)
FK = [
    ("hips", "pelvis", None),
    ("spine", "spine_01", None),
    ("ribs", "spine_03", None),
    ("neck", "neck_01", None),
    ("head", "Head", None),
]
for _s, _q in ("L", "l"), ("R", "r"):
    FK += [
        (f"shoulder.{_s}", f"clavicle_{_q}", None),
        (f"upper_arm.{_s}", f"upperarm_{_q}", f"lowerarm_{_q}"),
        (f"thigh.{_s}", f"thigh_{_q}", f"calf_{_q}"),
        (f"heelIK.{_s}", f"foot_{_q}", None),
        (f"hand.{_s}", f"hand_{_q}", f"middle_01_{_q}"),
    ]
# Bones posed from their parent's pose, parents first.
CHAIN = [
    ("spine", "hips"), ("ribs", "spine"), ("neck", "ribs"), ("head", "neck"),
    ("shoulder.L", "ribs"), ("shoulder.R", "ribs"),
    ("upper_arm.L", "shoulder.L"), ("upper_arm.R", "shoulder.R"),
    ("thigh.L", "hips"), ("thigh.R", "hips"),
]


def load_pack(path):
    if bpy.context.mode != "OBJECT":
        bpy.ops.object.mode_set(mode="OBJECT")
    before = {kind: set(getattr(bpy.data, kind).keys()) for kind in KINDS}
    active = bpy.context.view_layer.active_layer_collection
    coll = bpy.data.collections.new(PACK)
    bpy.context.scene.collection.children.link(coll)
    bpy.context.view_layer.active_layer_collection = (
        bpy.context.view_layer.layer_collection.children[coll.name]
    )
    bpy.ops.import_scene.gltf(filepath=path)
    bpy.context.view_layer.active_layer_collection = active
    src = next(o for o in coll.all_objects if o.type == "ARMATURE")
    # Beside the humanoid, and facing its way.
    src.matrix_world = Matrix.Translation((SPACING, 0, 0)) @ Matrix.Rotation(math.pi, 4, "Z")
    coll["armature"] = src.name
    coll["pack"] = path.rsplit("/", 1)[-1]
    for kind in KINDS:
        coll[f"new_{kind}"] = sorted(set(getattr(bpy.data, kind).keys()) - before[kind])
    return {"pack": coll["pack"], "actions": len(coll["new_actions"])}


def discard_pack():
    coll = bpy.data.collections.get(PACK)
    if coll is None:
        return {"removed": None}
    made = {kind: list(coll[f"new_{kind}"]) for kind in KINDS}
    for kind in KINDS:
        data = getattr(bpy.data, kind)
        for name in made[kind]:
            if name in data:
                data.remove(data[name])
    return {"removed": {kind: len(names) for kind, names in made.items()}}


def _source_action(coll, clip):
    names = [n for n in coll["new_actions"] if n == clip or n.startswith(clip + "_Armature")]
    if len(names) != 1:
        raise ValueError(f"clip {clip!r}: {names or 'no action'}")
    return bpy.data.actions[names[0]]


def retarget(clip, name, forward=0.0):
    scene = bpy.context.scene
    coll = bpy.data.collections[PACK]
    src = bpy.data.objects[coll["armature"]]
    ours = bpy.data.objects[TARGET]
    source = _source_action(coll, clip)
    tracks = ours.animation_data.nla_tracks
    made = bpy.data.actions.get(f"{name}Action")
    if name in tracks or made:
        if not (made and made.get("source")):
            raise ValueError(f"{name} is already a clip, and not one made here")
        if name in tracks:
            tracks.remove(tracks[name])
        bpy.data.actions.remove(made)

    src.animation_data.use_nla = False
    src.animation_data.action = source
    src.animation_data.action_slot = source.slots[0]
    fps = scene.render.fps / scene.render.fps_base
    step = round(fps / SOURCE_FPS)
    first, last = (round(f) for f in source.frame_range)
    frames = list(range(first, last + 1, step))

    ad = ours.animation_data
    ad.action = None
    use_nla, ad.use_nla = ad.use_nla, False
    OB, PB = ours.data.bones, ours.pose.bones
    SB, SP = src.data.bones, src.pose.bones

    # Armature space throughout, so the source's place beside the humanoid does not matter. The
    # importer leaves the glTF's turn to Z up in the armature's rest pose.
    turn = Matrix.Rotation(math.pi, 4, "Z")
    root_rest = SB["root"].matrix_local

    def at_rest(bone):
        return turn @ SB[bone].matrix_local

    def posed(bone):
        return turn @ root_rest @ SP["root"].matrix.inverted() @ SP[bone].matrix

    def spot(bone, matrix):
        return matrix(bone).translation

    def direction(bone):
        return (OB[bone].tail_local - OB[bone].head_local).normalized()

    # Per bone: ours = source @ C.
    C = {}
    for o, s, toward in FK:
        align = Matrix.Identity(3)
        if toward:
            d = (spot(toward, at_rest) - spot(s, at_rest)).normalized()
            align = d.rotation_difference(direction(o)).to_matrix()
        C[o] = (align @ at_rest(s).to_3x3()).inverted() @ OB[o].matrix_local.to_3x3()

    def limb_ratio(upper, lower, a, b, c):
        theirs = (spot(a, at_rest) - spot(b, at_rest)).length
        theirs += (spot(b, at_rest) - spot(c, at_rest)).length
        return (OB[upper].length + OB[lower].length) / theirs

    s_leg = limb_ratio("thigh.L", "shin.L", "thigh_l", "calf_l", "foot_l")
    s_arm = limb_ratio("upper_arm.L", "forearm.L", "upperarm_l", "lowerarm_l", "hand_l")
    s_hips = OB["hips"].head_local.z / spot("pelvis", at_rest).z

    def curl(hand, chain, matrix):
        """How far a finger is bent in all, from the hand to its last joint."""
        total, before = 0.0, matrix(hand).to_3x3()
        for joint in chain:
            now = matrix(joint).to_3x3()
            rest = at_rest(hand if joint == chain[0] else chain[chain.index(joint) - 1]).to_3x3()
            rest = rest.inverted() @ at_rest(joint).to_3x3()
            total += (rest.inverted() @ before.inverted() @ now).to_quaternion().angle
            before = now
        return total

    def chain(finger, q, joints):
        return [f"{finger}_{i:02}_{q}" for i in joints]

    def rest_rel(bone):
        return OB[bone].parent.matrix_local.inverted() @ OB[bone].matrix_local

    def basis(bone, pose, parent_pose=None):
        if OB[bone].parent is None:
            return OB[bone].matrix_local.inverted() @ pose
        return rest_rel(bone).inverted() @ parent_pose.inverted() @ pose

    def at(position, rot3):
        return Matrix.Translation(position) @ rot3.to_4x4()

    baked = {pb.name: [] for pb in PB}
    check = {"leg_stretch": 0.0, "arm_stretch": 0.0, "knee_off": 0.0, "elbow_off": 0.0,
             "heel_z_min": math.inf, "hips_z_min": math.inf}
    travel = Vector()
    for f in frames:
        scene.frame_set(f)
        moved = turn @ (SP["root"].matrix.translation - root_rest.translation)
        travel = max(travel, moved, key=lambda v: v.length)
        for pb in PB:
            pb.matrix_basis = Matrix.Identity(4)
        R = {o: posed(s).to_3x3() @ C[o] for o, s, _ in FK}
        # Ours keeps its own place over its feet at rest; the source's motion is added to it.
        shift = spot("pelvis", posed) - spot("pelvis", at_rest)
        place = OB["hips"].head_local + s_hips * shift + Vector((0, forward, 0))
        pose = {"hips": at(place, R["hips"])}
        check["hips_z_min"] = min(check["hips_z_min"], pose["hips"].translation.z)
        out = {"hips": basis("hips", pose["hips"])}
        for b, p in CHAIN:
            pose[b] = at((pose[p] @ rest_rel(b)).translation, R[b])
            out[b] = basis(b, pose[b], pose[p])
        mids = {}
        for s, q in ("L", "l"), ("R", "r"):
            for upper, lower, ik, pole, a, b, c, scale, limb in [
                (f"thigh.{s}", f"shin.{s}", f"heelIK.{s}", f"kneeIK.{s}",
                 f"thigh_{q}", f"calf_{q}", f"foot_{q}", s_leg, "leg"),
                (f"upper_arm.{s}", f"forearm.{s}", f"handIK.{s}", f"elbowIK.{s}",
                 f"upperarm_{q}", f"lowerarm_{q}", f"hand_{q}", s_arm, "arm"),
            ]:
                start = pose[upper].translation
                end = start + scale * (spot(c, posed) - spot(a, posed))
                mid = start + scale * (spot(b, posed) - spot(a, posed))
                reach = OB[upper].length + OB[lower].length
                check[f"{limb}_stretch"] = max(check[f"{limb}_stretch"], (end - start).length / reach)
                rot = R[ik] if ik in R else OB[ik].matrix_local.to_3x3()
                out[ik] = basis(ik, at(end, rot))
                turned = R[upper] @ OB[upper].matrix_local.to_3x3().inverted()
                offset = OB[pole].head_local - OB[lower].head_local
                # Along the bend where there is one, or the joint's own front where it is straight.
                along = (end - start).normalized()
                bend = (mid - start) - (mid - start).dot(along) * along
                if bend.length > 0.03:
                    offset = bend.normalized() * offset.length
                else:
                    offset = turned @ offset
                out[pole] = basis(pole, at(mid + offset, OB[pole].matrix_local.to_3x3()))
                mids[lower] = (mid, "knee_off" if limb == "leg" else "elbow_off")
                if limb == "leg":
                    check["heel_z_min"] = min(check["heel_z_min"], end.z)
        for bone, m in out.items():
            PB[bone].matrix_basis = m
        for s, q in ("L", "l"), ("R", "r"):
            four = [curl(f"hand_{q}", chain(f, q, (1, 2, 3)), posed)
                    for f in ("index", "middle", "ring", "pinky")]
            thumb = curl(f"hand_{q}", chain("thumb", q, (2, 3)), posed)
            for bone, bent, (theirs, fist) in [
                ("finger", sum(four) / 4, FINGER_FIST), ("thumb", thumb, THUMB_FIST)
            ]:
                PB[f"{bone}.01.{s}"].rotation_euler.x = min(bent / theirs, 1) * fist
        # The hands hang from the IK-solved forearms, so they wait for the solve.
        bpy.context.view_layer.update()
        for lower, (mid, key) in mids.items():
            check[key] = max(check[key], (PB[lower].matrix.translation - mid).length)
        for s in "LR":
            forearm = PB[f"forearm.{s}"].matrix
            hand = at(forearm.translation, R[f"hand.{s}"])
            m = rest_rel(f"hand.{s}").inverted() @ forearm.inverted() @ hand
            PB[f"hand.{s}"].matrix_basis = m.to_quaternion().to_matrix().to_4x4()
        for pb in PB:
            q = pb.matrix_basis.to_quaternion()
            prev = baked[pb.name][-1][1] if baked[pb.name] else None
            if pb.rotation_mode == "QUATERNION":
                if prev is not None and q.dot(prev) < 0:
                    q.negate()
                rot = q
            else:
                rot = q.to_euler(pb.rotation_mode, *([prev] if prev is not None else []))
            baked[pb.name].append((pb.location.copy(), rot))

    action = bpy.data.actions.new(f"{name}Action")
    action.use_fake_user = True
    action["source"] = f"{coll['pack']} {clip}"
    ad.action = action

    def key(path, index, values):
        fc = action.fcurve_ensure_for_datablock(ours, path, index=index)
        fc.keyframe_points.add(len(values))
        fc.keyframe_points.foreach_set(
            "co", [x for t, v in enumerate(values) for x in (float(t * step), float(v))]
        )
        for kp in fc.keyframe_points:
            kp.interpolation = "LINEAR"
        fc.update()

    for pb in PB:
        quat = pb.rotation_mode == "QUATERNION"
        rotation = "rotation_quaternion" if quat else "rotation_euler"
        for i in range(3):
            key(f'pose.bones["{pb.name}"].location', i, [loc[i] for loc, _ in baked[pb.name]])
        for i in range(4 if quat else 3):
            key(f'pose.bones["{pb.name}"].{rotation}', i, [rot[i] for _, rot in baked[pb.name]])
    # The arms' IK on throughout, since a clip that leaves a switch unkeyed takes whatever was
    # evaluated last (D55). The legs' is never keyed: keying it here would make every other clip one
    # that leaves it out.
    for side in "LR":
        key(f'pose.bones["forearm.{side}"].constraints["IK"].influence', 0, [1.0] * len(frames))

    for pb in PB:
        pb.matrix_basis = Matrix.Identity(4)
    slot = ad.action_slot
    ad.action = None
    track = ad.nla_tracks.new()
    track.name = name
    strip = track.strips.new(f"{name}Action", 0, action)
    strip.action_slot = slot
    ad.use_nla = use_nla
    scene.frame_set(0)
    return {
        "track": track.name,
        "source": action["source"],
        "seconds": round((last - first) / fps, 2),
        "strip": [strip.frame_start, strip.frame_end],
        "travel": [round(x, 2) for x in travel],
        "scales": [round(x, 3) for x in (s_hips, s_leg, s_arm)],
        "rest_heel_z": round(OB["heelIK.L"].head_local.z, 3),
        **{k: round(v, 3) for k, v in check.items()},
    }
