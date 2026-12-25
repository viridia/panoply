"""Retarget clips from Quaternius's Universal Animation Library onto the humanoid or the dabori.

Runs in Blender with the species' file in `artwork/characters/` open (`humanoid-armature.blend`,
`dabori.blend`), through the Blender MCP's `execute_blender_code` or a headless `--python` script:

    exec(open("/Users/talin/Projects/games/panoply/scripts/retarget_quaternius.py").read())
    load_pack("/path/to/UAL2_RM.glb")
    result = retarget("Hit_Knockback", "Knockdown", rig="dabori")
    discard_pack()

`load_pack` imports a pack beside the character, to compare. `retarget` bakes one of its clips onto
every bone of the armature `rig` names (`RIGS`; the humanoid by default), as a new action
`<name>Action` on a new NLA track `<name>`, which is how a clip is exported; run again, it replaces
a clip it made. `discard_pack` removes everything the import made, and nothing else. None of them
saves the file.

For the clip's name, `retarget` also takes a list of parts to play one after another, each a clip's
name and the seconds of it to start and end at: a jump up and its landing, say, without their waits.

`forward`, in metres, moves the whole clip ahead of the actor's origin, where its collider stands. A
clip that leans on something has its origin under that thing, where the collider cannot go:
`LeanRail` is `Idle_Rail_Loop` with `forward=0.4`, its elbows over the near edge of a counter.

`rise`, as `(height, start, end)`, throws the body up by `height` metres and back between two times
of the new clip, in seconds. The packs' jumps only tuck the legs, their hips staying at standing
height, since a game's physics is to lift them.

The packs are the `_RM` files, whose root bone carries the clip's travel over the ground. It is
taken out, since the engine moves an actor; `travel` in the result says how far it went. With
`keep_travel`, the body carries it instead, on from part to part, while the actor stays where it is:
only for a clip that ends where it began, as a step aside and back does.

`bridge`, in seconds, is how much of the clip around each join between parts is replaced by a move,
eased, from the pose before it to the pose after. `pause` makes that move longer by so many seconds,
for a wait between parts in which the body settles.

`ground_hands` is for a rig whose arms have no IK and are long for its legs, as the dabori's are, in
a clip that brings a weapon to the ground. As a hand comes low, its arm is raised at the shoulder
until the hand is as high as the source's, plus `ground_hands` metres, so that a blade held at the
same angle meets the ground as the source's does.

A clip is turned 180 degrees about Z: the pack faces -Y, our rigs +Y. The torso, head and feet take
the source's turn away from its rest pose; the limbs and hands also take its direction, since the
pack rests in a T-pose and ours do not. Legs, and the humanoid's arms, are two-bone IK chains, whose
targets go where the source's ankles and wrists go, scaled by limb length; the dabori's arms, which
have no IK, take the source's directions alone. The hips' height is scaled by the two rigs' hip
heights, so a body lying on the floor stays on it, but for a thicker one (`lying_lift`). Each rig's
hand has two controls, the thumb's curl and that of the other fingers together, which takes the
average of the source's four, each scaled so that a fist is the rig's fist. `retarget_smpl.py` does
the same for another source rig, onto the humanoid.
"""

import math

import bpy
from mathutils import Euler, Matrix, Quaternion, Vector

PACK = "QuaterniusPack"
SPACING = 1.5
# The packs are keyed at 30 fps.
SOURCE_FPS = 30
KINDS = ("objects", "actions", "armatures", "meshes", "materials", "images", "collections")

# The source's curl over all a finger's joints in a fist, in radians.
FINGER_FIST = 4.08
THUMB_FIST = 2.16

# The heights of the source's hand, in metres, between which `ground_hands` comes in.
GROUND_FROM = 0.9
GROUND_BY = 0.35

# The rigs, whose torso bones share their names. `{}` in a name is the side, `sides` left then
# right. `arm_ik` is the arms' IK target and pole, or None where the forearm is posed directly.
# `fist` is each hand control's rotation in a fist, left then right. `lying_lift`, in metres, is how
# far a body thicker than the pack's is raised as its hips near the floor, none above half their
# standing height.
RIGS = {
    "humanoid": {
        "armature": "HumanoidArmature",
        "lying_lift": 0.0,
        "sides": "LR",
        "upper_arm": "upper_arm.{}",
        "forearm": "forearm.{}",
        "hand": "hand.{}",
        "shin": "shin.{}",
        "leg_ik": ("heelIK.{}", "kneeIK.{}"),
        "arm_ik": ("handIK.{}", "elbowIK.{}"),
        # The fingers' is from the hand-keyed `Punch` this replaced; the thumb folds over the palm
        # the other way.
        "finger": "finger.01.{}",
        "finger_fist": [Euler((0.71, 0, 0)).to_quaternion()] * 2,
        "thumb": "thumb.01.{}",
        "thumb_fist": [Euler((-0.5, 0, 0)).to_quaternion()] * 2,
    },
    "dabori": {
        "armature": "Armature",
        # Its limbs then lie on the floor, and its hunched back about 10 cm into it.
        "lying_lift": 0.13,
        "sides": "lr",
        "upper_arm": "upper-arm.{}",
        "forearm": "forearm.{}",
        "hand": "wrist.{}",
        "shin": "calf.{}",
        "leg_ik": ("ik.foot.{}", "ik.knee.{}"),
        "arm_ik": None,
        # The grip that all its hand-keyed clips hold.
        "finger": "finger-middle.1.{}",
        "finger_fist": [Euler((0, 0, 0.93)).to_quaternion(), Euler((0, 0, -0.87)).to_quaternion()],
        "thumb": "thumb.1.{}",
        "thumb_fist": [
            Quaternion((0.87, 0.09, 0.08, 0.47)).normalized(),
            Quaternion((0.87, -0.2, -0.1, -0.43)).normalized(),
        ],
    },
}


def fk_bones(rig):
    """(our bone, source bone whose rotation drives it, source bone it points at, or None to take
    only the turn away from rest)"""
    fk = [
        ("hips", "pelvis", None),
        ("spine", "spine_01", None),
        ("ribs", "spine_03", None),
        ("neck", "neck_01", None),
        ("head", "Head", None),
    ]
    for s, q in zip(rig["sides"], "lr"):
        fk += [
            (f"shoulder.{s}", f"clavicle_{q}", None),
            (rig["upper_arm"].format(s), f"upperarm_{q}", f"lowerarm_{q}"),
            (f"thigh.{s}", f"thigh_{q}", f"calf_{q}"),
            (rig["leg_ik"][0].format(s), f"foot_{q}", None),
            (rig["hand"].format(s), f"hand_{q}", f"middle_01_{q}"),
        ]
        if rig["arm_ik"] is None:
            fk.append((rig["forearm"].format(s), f"lowerarm_{q}", f"hand_{q}"))
    return fk


def posed_chain(rig):
    """(bone, parent) for the bones posed from their parent's pose, parents first."""
    chain = [("spine", "hips"), ("ribs", "spine"), ("neck", "ribs"), ("head", "neck")]
    for s in rig["sides"]:
        upper = rig["upper_arm"].format(s)
        chain += [(f"shoulder.{s}", "ribs"), (upper, f"shoulder.{s}"), (f"thigh.{s}", "hips")]
        if rig["arm_ik"] is None:
            chain.append((rig["forearm"].format(s), upper))
    return chain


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


def retarget(
    clip,
    name,
    forward=0.0,
    rig="humanoid",
    rise=None,
    keep_travel=False,
    bridge=0.0,
    pause=0.0,
    ground_hands=None,
):
    rig = RIGS[rig]
    fk = fk_bones(rig)
    scene = bpy.context.scene
    coll = bpy.data.collections[PACK]
    src = bpy.data.objects[coll["armature"]]
    ours = bpy.data.objects[rig["armature"]]
    parts = [(clip, None, None)] if isinstance(clip, str) else clip
    tracks = ours.animation_data.nla_tracks
    made = bpy.data.actions.get(f"{name}Action")
    if name in tracks or made:
        if not (made and made.get("source")):
            raise ValueError(f"{name} is already a clip, and not one made here")
        if name in tracks:
            tracks.remove(tracks[name])
        bpy.data.actions.remove(made)

    src.animation_data.use_nla = False
    fps = scene.render.fps / scene.render.fps_base
    step = round(fps / SOURCE_FPS)
    frames = []
    # The index of each part's first frame.
    joins = []
    for part, start, end in parts:
        joins.append(len(frames))
        source = _source_action(coll, part)
        first, last = (round(f) for f in source.frame_range)
        if end is not None:
            last = min(last, first + round(end * fps))
        if start is not None:
            first += round(start * fps)
        frames += [(source, f) for f in range(first, last + 1, step)]

    ad = ours.animation_data
    active, active_slot = ad.action, ad.action_slot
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
    for o, s, toward in fk:
        align = Matrix.Identity(3)
        if toward:
            d = (spot(toward, at_rest) - spot(s, at_rest)).normalized()
            align = d.rotation_difference(direction(o)).to_matrix()
        C[o] = (align @ at_rest(s).to_3x3()).inverted() @ OB[o].matrix_local.to_3x3()

    def limb_ratio(upper, lower, a, b, c):
        theirs = (spot(a, at_rest) - spot(b, at_rest)).length
        theirs += (spot(b, at_rest) - spot(c, at_rest)).length
        return (OB[upper].length + OB[lower].length) / theirs

    left = rig["sides"][0]
    upper_arm, forearm, shin = (rig[b].format(left) for b in ("upper_arm", "forearm", "shin"))
    s_leg = limb_ratio(f"thigh.{left}", shin, "thigh_l", "calf_l", "foot_l")
    s_arm = limb_ratio(upper_arm, forearm, "upperarm_l", "lowerarm_l", "hand_l")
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
    # How far the parts before this one went, and where this one's root began.
    carried, began, moved = Vector(), Vector(), Vector()
    for i, (source, f) in enumerate(frames):
        if src.animation_data.action != source:
            src.animation_data.action = source
            src.animation_data.action_slot = source.slots[0]
        scene.frame_set(f)
        before, moved = moved, turn @ (SP["root"].matrix.translation - root_rest.translation)
        travel = max(travel, moved, key=lambda v: v.length)
        if i in joins:
            carried, began = carried + before - began, moved
        for pb in PB:
            pb.matrix_basis = Matrix.Identity(4)
        R = {o: posed(s).to_3x3() @ C[o] for o, s, _ in fk}
        # Ours keeps its own place over its feet at rest; the source's motion is added to it.
        shift = spot("pelvis", posed) - spot("pelvis", at_rest)
        place = OB["hips"].head_local + s_hips * shift + Vector((0, forward, 0))
        if keep_travel:
            # Scaled as the legs are, so that a planted foot stays planted.
            place += s_leg * (carried + moved - began)
        place.z += rig["lying_lift"] * max(0, 1 - place.z / (OB["hips"].head_local.z / 2))
        if rise:
            height, start, end = rise
            along = (i * step / fps - start) / (end - start)
            place.z += height * max(0, 4 * along * (1 - along))
        pose = {"hips": at(place, R["hips"])}
        check["hips_z_min"] = min(check["hips_z_min"], pose["hips"].translation.z)
        out = {"hips": basis("hips", pose["hips"])}
        uppers = {rig["upper_arm"].format(s): (s, q) for s, q in zip(rig["sides"], "lr")}
        for b, p in posed_chain(rig):
            pose[b] = at((pose[p] @ rest_rel(b)).translation, R[b])
            if ground_hands is not None and rig["arm_ik"] is None and b in uppers:
                s, q = uppers[b]
                fore, hand = rig["forearm"].format(s), rig["hand"].format(s)
                shoulder = pose[b].translation
                elbow = at((pose[b] @ rest_rel(fore)).translation, R[fore])
                arm = (elbow @ rest_rel(hand)).translation - shoulder
                theirs = spot(f"hand_{q}", posed).z
                # None of it above GROUND_FROM, all of it below GROUND_BY.
                low = min(max((GROUND_FROM - theirs) / (GROUND_FROM - GROUND_BY), 0), 1)
                low = low * low * (3 - 2 * low)
                lift = low * max(theirs + ground_hands - (shoulder + arm).z, 0)
                across = Vector((arm.x, arm.y, 0))
                if lift > 0 and across.length > 1e-4:
                    z = min(arm.z + lift, 0.95 * arm.length)
                    across *= math.sqrt(arm.length_squared - z * z) / across.length
                    raised = arm.rotation_difference(across + Vector((0, 0, z))).to_matrix()
                    R[b], R[fore] = raised @ R[b], raised @ R[fore]
                    pose[b] = at(shoulder, R[b])
            out[b] = basis(b, pose[b], pose[p])
        mids = {}
        for s, q in zip(rig["sides"], "lr"):
            limbs = [("thigh.{}", rig["shin"], *rig["leg_ik"],
                      f"thigh_{q}", f"calf_{q}", f"foot_{q}", s_leg, "leg")]
            if rig["arm_ik"]:
                limbs.append((rig["upper_arm"], rig["forearm"], *rig["arm_ik"],
                              f"upperarm_{q}", f"lowerarm_{q}", f"hand_{q}", s_arm, "arm"))
            for *names, a, b, c, scale, limb in limbs:
                upper, lower, ik, pole = (n.format(s) for n in names)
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
        for i, (s, q) in enumerate(zip(rig["sides"], "lr")):
            four = [curl(f"hand_{q}", chain(f, q, (1, 2, 3)), posed)
                    for f in ("index", "middle", "ring", "pinky")]
            thumb = curl(f"hand_{q}", chain("thumb", q, (2, 3)), posed)
            for control, bent, theirs in [
                ("finger", sum(four) / 4, FINGER_FIST), ("thumb", thumb, THUMB_FIST)
            ]:
                fist = rig[f"{control}_fist"][i]
                turned = Quaternion().slerp(fist, min(bent / theirs, 1))
                PB[rig[control].format(s)].matrix_basis = turned.to_matrix().to_4x4()
        # The hands hang from the forearms, which IK may solve, so they wait for the solve.
        bpy.context.view_layer.update()
        for lower, (mid, key) in mids.items():
            check[key] = max(check[key], (PB[lower].matrix.translation - mid).length)
        for s in rig["sides"]:
            name_of_hand = rig["hand"].format(s)
            lower = PB[rig["forearm"].format(s)].matrix
            hand = at(lower.translation, R[name_of_hand])
            m = rest_rel(name_of_hand).inverted() @ lower.inverted() @ hand
            PB[name_of_hand].matrix_basis = m.to_quaternion().to_matrix().to_4x4()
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

    half = round(bridge * fps / step / 2)
    # The last first, since a pause moves the joins after it.
    for join in reversed(joins[1:]) if half else []:
        first, last = max(join - half, 0), min(join + half, len(frames) - 1)
        steps = last - first + round(pause * fps / step)
        for poses in baked.values():
            (loc_a, rot_a), (loc_b, rot_b) = poses[first], poses[last]
            between = []
            for i in range(1, steps):
                t = i / steps
                t = t * t * (3 - 2 * t)
                if isinstance(rot_a, Quaternion):
                    rot = rot_a.slerp(rot_b, t)
                else:
                    rot = Euler([a + t * (b - a) for a, b in zip(rot_a, rot_b)], rot_a.order)
                between.append((loc_a.lerp(loc_b, t), rot))
            poses[first + 1 : last] = between
    count = len(baked["hips"])

    action = bpy.data.actions.new(f"{name}Action")
    action.use_fake_user = True
    named = [part if end is None else f"{part} {start}-{end} s" for part, start, end in parts]
    action["source"] = f"{coll['pack']} {', '.join(named)}"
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
    for side in rig["sides"] if rig["arm_ik"] else "":
        bone = rig["forearm"].format(side)
        key(f'pose.bones["{bone}"].constraints["IK"].influence', 0, [1.0] * count)

    for pb in PB:
        pb.matrix_basis = Matrix.Identity(4)
    slot = ad.action_slot
    ad.action = None
    track = ad.nla_tracks.new()
    track.name = name
    strip = track.strips.new(f"{name}Action", 0, action)
    strip.action_slot = slot
    if active:
        ad.action, ad.action_slot = active, active_slot
    ad.use_nla = use_nla
    scene.frame_set(0)
    return {
        "track": track.name,
        "source": action["source"],
        "seconds": round((count - 1) * step / fps, 2),
        "strip": [strip.frame_start, strip.frame_end],
        "travel": [round(x, 2) for x in travel],
        "scales": [round(x, 3) for x in (s_hips, s_leg, s_arm)],
        "rest_heel_z": round(OB[rig["leg_ik"][0].format(left)].head_local.z, 3),
        **{k: round(v, 3) for k, v in check.items()},
    }
