#!/usr/bin/env python3
"""Cut bones in two in a .blend file, leaving every clip as it was.

    scripts/split_bones.py                  dry run: make the cuts, measure them, save nothing
    scripts/split_bones.py --preview DIR    dry run, exporting the result into DIR
    scripts/split_bones.py --apply          save the file, if no clip moved

The cuts are in CUTS, by file. A new bone is the far part of an old one, along the same line and with
the same roll, and takes the children that CUTS names. No clip keys it, so it follows the old bone
rigidly and the pair acts as the one did. The old bone's weights are shared between the two by where
each vertex lies along it, blended about the cut, over the meshes the armature deforms.

glTF keeps four bones for a vertex, so one that has four already goes whole to the nearer part.

Every clip's meshes are measured on each frame before and after, and the file is not saved if a
vertex moved by more than TOLERANCE.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blendtools as bt  # noqa: E402

bt.relaunch(__file__)

import bpy  # noqa: E402

ARMATURE = "Armature"
# Of each file: the bone to cut, the new bone, how far along the cut is, how far to each side of it
# the weights blend, both as shares of the bone's length, and the children the new bone takes.
CUTS = {
    "canine.blend": [
        ("spine", "spine.rear", 0.5, 0.25, ["rearleg.top.L", "rearleg.top.R", "tail"]),
        ("tail", "tail.mid", 0.5, 0.25, ["tail.end"]),
        ("tail.end", "tail.tip", 0.5, 0.25, []),
    ],
}
# In metres.
TOLERANCE = 1e-5
MOST_BONES = 4


def deformed(arm):
    return [
        o
        for o in bpy.data.objects
        if any(m.type == "ARMATURE" and m.object == arm for m in o.modifiers)
    ]


def measure(arm, meshes):
    """Each clip's vertices, by clip, frame and mesh."""
    ad = arm.animation_data
    scene = bpy.context.scene
    held = {b.name: b.matrix_basis.copy() for b in arm.pose.bones}
    active, slot, use_nla, frame_was = ad.action, ad.action_slot, ad.use_nla, scene.frame_current
    ad.use_nla = False
    found = {}
    for track in ad.nla_tracks:
        strip = track.strips[0]
        for b in arm.pose.bones:
            b.matrix_basis.identity()
        ad.action = strip.action
        ad.action_slot = strip.action_slot
        start, end = (int(round(x)) for x in strip.action.frame_range)
        for frame in range(start, end + 1):
            scene.frame_set(frame)
            graph = bpy.context.evaluated_depsgraph_get()
            for o in meshes:
                shown = o.evaluated_get(graph)
                mesh = shown.to_mesh()
                found[track.name, frame, o.name] = [shown.matrix_world @ v.co for v in mesh.vertices]
                shown.to_mesh_clear()
    ad.action = active
    if active:
        ad.action_slot = slot
    ad.use_nla = use_nla
    scene.frame_set(frame_was)
    for b in arm.pose.bones:
        b.matrix_basis = held.get(b.name, b.matrix_basis)
    return found


def moved(before, after):
    """How far any vertex moved in each clip, at most."""
    worst = {}
    for key, old in before.items():
        new = after[key]
        if len(old) != len(new):
            sys.exit(f"{key}: {len(old)} vertices became {len(new)}")
        far = max((a - b).length for a, b in zip(old, new))
        worst[key[0]] = max(worst.get(key[0], 0.0), far)
    return worst


def cut_bone(arm, name, new_name, at, children):
    """Cuts the bone, and gives where it started and ended."""
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode="EDIT")
    bones = arm.data.edit_bones
    old = bones[name]
    head, tail, up = old.head.copy(), old.tail.copy(), old.z_axis.copy()
    new = bones.new(new_name)
    new.head = head.lerp(tail, at)
    new.tail = tail
    new.align_roll(up)
    new.use_deform = old.use_deform
    for child in children:
        bones[child].parent = new
    old.tail = new.head
    new.parent = old
    new.use_connect = True
    for collection in old.collections:
        collection.assign(new)
    bpy.ops.object.mode_set(mode="OBJECT")
    return head, tail


def share_weights(arm, mesh, name, new_name, at, blend, head, tail):
    old = mesh.vertex_groups.get(name)
    if old is None:
        return 0, 0
    new = mesh.vertex_groups.new(name=new_name)
    to_arm = arm.matrix_world.inverted() @ mesh.matrix_world
    axis = tail - head
    deforming = {g.index for g in mesh.vertex_groups if g.name in arm.data.bones}
    shared = whole = 0
    for v in mesh.data.vertices:
        weights = {g.group: g.weight for g in v.groups if g.weight > 0 and g.group in deforming}
        weight = weights.get(old.index, 0.0)
        if weight == 0.0:
            continue
        along = (to_arm @ v.co - head).dot(axis) / axis.length_squared
        t = min(max((along - at + blend) / (2 * blend), 0.0), 1.0)
        t = t * t * (3 - 2 * t)
        if 0.0 < t < 1.0 and len(weights) >= MOST_BONES:
            t = round(t)
            whole += 1
        if t > 0.0:
            shared += 1
            new.add([v.index], weight * t, "REPLACE")
            if t < 1.0:
                old.add([v.index], weight * (1 - t), "REPLACE")
            else:
                old.remove([v.index])
    return shared, whole


def main():
    args = bt.script_args()
    apply = "--apply" in args
    preview = None
    if "--preview" in args:
        preview = Path(args[args.index("--preview") + 1]).resolve()
    bt.require_version(5, 2)
    failed = False
    for file, cuts in CUTS.items():
        blend = bt.ROOT / "artwork" / "characters" / file
        bpy.ops.wm.open_mainfile(filepath=str(blend))
        print(f"\n{blend.relative_to(bt.ROOT)}")
        arm = bpy.data.objects[ARMATURE]
        cuts = [c for c in cuts if c[1] not in arm.data.bones]
        if not cuts:
            print("  already cut")
            continue
        meshes = deformed(arm)
        before = measure(arm, meshes)
        for name, new_name, at, blend_share, children in cuts:
            head, tail = cut_bone(arm, name, new_name, at, children)
            print(f"  {name}: cut into {name} and {new_name}, which takes {children or 'no bones'}")
            for mesh in meshes:
                shared, whole = share_weights(
                    arm, mesh, name, new_name, at, blend_share, head, tail
                )
                print(f"    {mesh.name}: {shared} vertices to {new_name}, {whole} of them unblended")
        worst = moved(before, measure(arm, meshes))
        for clip, far in sorted(worst.items()):
            print(f"  {clip}: moved by at most {far * 1000:.4f} mm")
        if max(worst.values()) > TOLERANCE:
            failed = True
            print("  NOT SAVED: a clip moved")
            continue
        if preview:
            preview.mkdir(parents=True, exist_ok=True)
            bpy.ops.wm.save_as_mainfile(filepath=str(preview / file), copy=True)
            bt.export(preview / bt.exported_glb(blend).name)
            print(f"  exported to {preview}")
        if apply:
            bpy.ops.wm.save_mainfile()
            print("  saved")
    print("\napplied" if apply else "\ndry run, nothing saved")
    if failed:
        sys.exit(1)


main()
