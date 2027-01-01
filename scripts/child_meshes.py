#!/usr/bin/env python3
"""Reshape adult humanoid meshes into those of a child of 10 to 13: a rough pass to finish by hand.

    child_meshes.py --renders DIR    picture each child beside the adult
    child_meshes.py --apply          add to artwork/characters/humanoid-child.blend what it lacks

The bones stay where an adult's are, since every humanoid clip keys each bone's place and scale; the
game draws the child smaller with `ActorScale`, `ACTOR_SCALE` here. So a mesh is reshaped at an
adult's size: a bigger head, a slighter body and a younger face. Each bone moves the vertices
weighted to it, as `bone_shape` says, and a vertex on several bones moves by their blend.

`--apply` leaves alone every object already in the file, which may hold work done by hand: to have
one made again, delete it there first.
"""

import argparse
import math
import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blendtools  # noqa: E402

blendtools.relaunch(__file__)

import bpy  # noqa: E402
from mathutils import Vector  # noqa: E402

TARGET = blendtools.CHARACTERS / "humanoid-child.blend"
ACTOR_SCALE = 0.84


@dataclass
class Child:
    """What one child is made from. Objects of both share a file, so no two may share a name."""

    source: Path
    outfits: list
    # Worn on the head, so they grow with it. The first is pictured.
    headwear: list
    # Clips to picture, a quarter of the way in.
    poses: list
    # Of the trunk and skirt: height, width and depth as multiples of an adult's, eased between.
    trunk: list
    # How far the shoulders come in, which fades to nothing at the elbow.
    shoulders_in: float


CHILDREN = {
    "girl": Child(
        source=blendtools.CHARACTERS / "humanoid-female.blend",
        outfits=["WithDress"],
        headwear=["HairLong", "HairPonyTail", "HairShortLocks", "HatKercheif"],
        poses=["Stand", "WalkFemale", "Run", "Wave"],
        trunk=[
            (0.00, 0.87, 0.87),
            (0.50, 0.84, 0.86),
            (0.88, 0.79, 0.84),
            (1.03, 0.92, 0.94),
            (1.20, 0.88, 0.92),
            (1.40, 0.88, 0.92),
        ],
        shoulders_in=0.014,
    ),
    "boy": Child(
        source=blendtools.CHARACTERS / "humanoid-male.blend",
        outfits=["WithTunic"],
        headwear=["HairMediumCut", "HairMediumCutLock", "HairCrewCut", "HatCap"],
        poses=["Stand", "WalkMale", "Run", "Wave"],
        trunk=[
            (0.00, 0.87, 0.87),
            (0.75, 0.84, 0.86),
            (1.00, 0.83, 0.87),
            (1.20, 0.81, 0.87),
            (1.40, 0.85, 0.90),
        ],
        shoulders_in=0.020,
    ),
}

# Multiples of an adult's size. Lengths are in metres, and the actor faces +Y.
HEAD = 1.22
NECK = 0.84
UPPER_ARM = 0.80
FOREARM = 0.84
HAND = 0.92
LEG = 0.86
FOOT = 0.90
TRUNK_Y = -0.01
# The chest is flat: between these heights, what stands out past `CHEST_FRONT` is cut to this share.
CHEST = (1.08, 1.32)
CHEST_FRONT = (0.078, 0.066)
CHEST_SHARE = 0.15

# The face, before the head grows.
CHIN_Z = 1.434
EYE = Vector((-0.028, 0.076, 1.540))
# Width and height.
EYE_SIZE = (1.10, 1.20)
# The brow, a ridge over the eyes that slants down to the nose, is drawn back to `BROW_Y` by this
# share, and its inner end comes up this far.
BROW_Y = 0.074
BROW_SHARE = 0.4
BROW_UP = 0.005
EYE_REACH = 0.030
# The height from chin to eyes, which sets the eyes lower in the head.
LOWER_FACE = 0.90
JAW = 0.92
CHEEK_OUT = 0.003

HEAD_PIVOT = Vector((0, -0.02, 1.436))
# Cloth that hangs about the body: all of it, or only the part that the legs move.
SKIRT_MATERIALS = {"Skirt", "SkirtTrim", "Belt"}
HEM_MATERIALS = {"Tunic", "TunicTrim"}


def smooth(t):
    t = max(0.0, min(1.0, t))
    return t * t * (3 - 2 * t)


def trunk(child, p):
    for (z0, w0, d0), (z1, w1, d1) in zip(child.trunk, child.trunk[1:]):
        if p.z <= z1:
            break
    t = smooth((p.z - z0) / (z1 - z0))
    q = p.copy()
    low, high = CHEST
    if low < p.z < high:
        up = (p.z - low) / (high - low)
        front = CHEST_FRONT[0] + (CHEST_FRONT[1] - CHEST_FRONT[0]) * up
        if q.y > front:
            edge = smooth(min(up, 1 - up) / 0.15)
            q.y = front + (q.y - front) * (1 + (CHEST_SHARE - 1) * edge)
    q.x *= w0 + (w1 - w0) * t
    q.y = TRUNK_Y + (q.y - TRUNK_Y) * (d0 + (d1 - d0) * t)
    return q


def face(p):
    q = p.copy()
    ahead = smooth((p.y - 0.0) / 0.05)
    # The eyes, each grown about its middle.
    eye = EYE.copy()
    near = 1 - smooth(((p - eye).length - 0.012) / (EYE_REACH - 0.012))
    if p.x < 0 and ahead:
        q.x += (p.x - eye.x) * (EYE_SIZE[0] - 1) * near
        q.z += (p.z - eye.z) * (EYE_SIZE[1] - 1) * near
    brow = 1 - smooth((abs(p.z - 1.557) - 0.008) / 0.012)
    if p.y > BROW_Y and brow:
        q.y = p.y + (BROW_Y - p.y) * BROW_SHARE * brow
        q.z += BROW_UP * brow * (1 - smooth((-p.x - 0.012) / 0.02))
    # The jaw narrows toward the chin, and the cheeks fill out above it.
    low = 1 - smooth((p.z - CHIN_Z) / 0.055)
    q.x *= 1 + (JAW - 1) * low * ahead
    cheek = 1 - smooth((p - Vector((-0.045, 0.062, 1.500))).length / 0.028)
    q.x -= CHEEK_OUT * cheek
    return lower(q)


def lower(p):
    """Everything above the chin comes down, by all of it at the eyes."""
    q = p.copy()
    rise = max(0.0, min(p.z, EYE.z) - CHIN_Z)
    q.z -= rise * (1 - LOWER_FACE)
    return q


def head(p):
    return HEAD_PIVOT + (face(p) - HEAD_PIVOT) * HEAD


def headwear(p):
    """Hair keeps to the head, and what hangs below the chin narrows to the body again."""
    grow = 1 + (HEAD - 1) * (0.35 + 0.65 * smooth((p.z - 1.34) / 0.10))
    q = lower(p)
    return Vector(
        (
            q.x * grow,
            HEAD_PIVOT.y + (q.y - HEAD_PIVOT.y) * grow,
            HEAD_PIVOT.z + (q.z - HEAD_PIVOT.z) * (HEAD if q.z > HEAD_PIVOT.z else 1),
        )
    )


def slim(p, bone, share):
    """Draw a vertex toward the line of a bone."""
    a, b = bone.head_local, bone.tail_local
    axis = (b - a).normalized()
    on = a + axis * (p - a).dot(axis)
    return on + (p - on) * share


def bone_shape(child, name, bones, p):
    base = name.removesuffix(".L").removesuffix(".R")
    if base == "head":
        return head(p)
    if base == "neck":
        return slim(p, bones[name], NECK)
    if base == "upper_arm":
        bone = bones[name]
        along = (p - bone.head_local).dot((bone.tail_local - bone.head_local).normalized())
        q = slim(p, bone, UPPER_ARM)
        q.x += child.shoulders_in * (1 - smooth(along / bone.length)) * (1 if p.x < 0 else -1)
        return q
    if base == "forearm":
        return slim(p, bones[name], FOREARM)
    if base == "hand" or base.startswith(("finger", "thumb")):
        pivot = bones["hand" + name[-2:]].head_local
        return pivot + (p - pivot) * HAND
    if base in ("thigh", "shin"):
        return slim(p, bones[name], LEG)
    if base == "foot":
        pivot = bones[name].head_local
        q = pivot + (p - pivot) * FOOT
        q.z = p.z
        return q
    return trunk(child, p)


def reshape(child, obj, bones):
    mesh = obj.data
    names = {g.index: g.name for g in obj.vertex_groups}

    def wearing(materials):
        return {
            v
            for poly in mesh.polygons
            if mesh.materials[poly.material_index].name in materials
            for v in poly.vertices
        }

    on_skirt, on_hem = wearing(SKIRT_MATERIALS), wearing(HEM_MATERIALS)
    for v in mesh.vertices:
        p = v.co.copy()
        if obj.name in child.headwear:
            q = headwear(p)
        elif v.index in on_skirt:
            q = trunk(child, p)
        else:
            weights = [
                (names[g.group], g.weight)
                for g in v.groups
                if g.weight > 0 and names[g.group] in bones
            ]
            total = sum(w for _, w in weights)
            if not total:
                print(f"{obj.name}: vertex {v.index} has no weight; left where it was")
                continue
            q = Vector()
            for name, w in weights:
                hangs = v.index in on_hem and name.startswith(("thigh", "shin"))
                shaped = trunk(child, p) if hangs else bone_shape(child, name, bones, p)
                q += shaped * (w / total)
        # The Mirror modifier joins the halves here.
        if abs(p.x) < 1e-4:
            q.x = p.x
        v.co = q
    if obj.name in child.outfits:
        drop_hair_weights(obj)
    mesh.update()


def drop_hair_weights(obj):
    """Take an outfit's few stray weights off the `hair` bone, which would tug at it as hair swings,
    and share them among the vertex's other bones."""
    group = obj.vertex_groups.get("hair")
    if group is None:
        return
    for v in obj.data.vertices:
        stray = sum(g.weight for g in v.groups if g.group == group.index)
        rest = [g for g in v.groups if g.group != group.index and g.weight > 0]
        if not stray or not rest:
            continue
        total = sum(g.weight for g in rest)
        for g in rest:
            g.weight *= (total + stray) / total
        group.remove([v.index])


def snapshot(obj, name):
    """The object as it is drawn now, posed, as a plain mesh."""
    graph = bpy.context.evaluated_depsgraph_get()
    mesh = bpy.data.meshes.new_from_object(obj.evaluated_get(graph), depsgraph=graph)
    copy = bpy.data.objects.new(name, mesh)
    return copy


def render(label, shots, out):
    scene = bpy.data.scenes.new("Renders")
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.light = "STUDIO"
    scene.display.shading.color_type = "TEXTURE"
    camera = bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
    camera.data.type = "ORTHO"
    scene.collection.objects.link(camera)
    scene.camera = camera
    for file, placed, angle, height, width, size in shots:
        a = math.radians(angle)
        right = Vector((-math.cos(a), math.sin(a), 0))
        for obj, across, scale in placed:
            scene.collection.objects.link(obj)
            obj.scale = (scale,) * 3
            obj.location = right * across
            if file.startswith("face"):
                obj.location.z = height - 1.53 * scale
        camera.data.ortho_scale = width
        camera.location = Vector((math.sin(a) * 6, math.cos(a) * 6, height))
        camera.rotation_euler = (math.pi / 2, 0, math.pi - a)
        scene.render.resolution_x, scene.render.resolution_y = size
        scene.render.filepath = str(Path(out) / f"{label}_{file}.png")
        bpy.ops.render.render(write_still=True, scene=scene.name)
        for obj, _, _ in placed:
            scene.collection.objects.unlink(obj)


def scene_armature():
    return next(o for o in bpy.context.scene.objects if o.type == "ARMATURE")


def add_missing(child):
    """Append the child's objects that the open file lacks, and reshape them. They share the file's
    own skeleton and materials; the copies that come along with them are dropped."""
    missing = [n for n in child.outfits + child.headwear if n not in bpy.data.objects]
    if not missing:
        return []
    armature = scene_armature()
    home = bpy.data.collections["Characters"]
    kinds = [bpy.data.objects, bpy.data.armatures, bpy.data.materials, bpy.data.images]
    kinds += [bpy.data.node_groups, bpy.data.collections]
    before = [set(kind) for kind in kinds]
    with bpy.data.libraries.load(str(child.source), link=False) as (_, wanted):
        wanted.objects = list(missing)
    added = list(wanted.objects)
    extra = []
    for kind, old in zip(kinds, before):
        ours = {block.name: block for block in old if block.library is None}
        for block in set(kind) - old - set(added):
            stem, _, number = block.name.rpartition(".")
            mine = ours.get(stem if number.isdigit() else block.name)
            if kind is bpy.data.objects and block.type == "ARMATURE":
                mine = armature
            if block.library is None and mine:
                block.user_remap(mine)
                extra.append(block)
    for obj in added:
        home.objects.link(obj)
        reshape(child, obj, armature.data.bones)
    bpy.data.batch_remove(extra)
    return missing


def write():
    """Add to the child file, made first if need be from the girl's, with its meshes taken out."""
    if TARGET.exists():
        bpy.ops.wm.open_mainfile(filepath=str(TARGET))
    else:
        bpy.ops.wm.open_mainfile(filepath=str(CHILDREN["girl"].source))
        for obj in [o for o in bpy.data.objects if o.type == "MESH" and o.library is None]:
            bpy.data.objects.remove(obj)
    added = [name for child in CHILDREN.values() for name in add_missing(child)]
    if not added:
        print(f"{TARGET} has everything already")
        return
    # Beside the sources, so that its link to the armature's file still resolves.
    bpy.ops.wm.save_as_mainfile(filepath=str(TARGET), relative_remap=True)
    print(f"added {', '.join(added)} to {TARGET}")


def picture(label, child, out):
    bpy.ops.wm.open_mainfile(filepath=str(child.source))
    # A mesh saved in edit mode is drawn without its pose.
    if bpy.context.mode != "OBJECT":
        bpy.ops.object.mode_set(mode="OBJECT")
    armature = bpy.data.objects[child.outfits[0]].modifiers["Armature"].object
    worn = child.outfits[:1] + child.headwear[:1]
    data = armature.animation_data
    tracks = {t.name: t for t in data.nla_tracks}
    strip = tracks["Default"].strips[0]
    rest = (strip.action, strip.action_slot)
    for track in tracks.values():
        track.mute = True
    poses = [None, *child.poses]

    def snapshots(prefix):
        found = {}
        for clip in poses:
            # The file's active action plays over the tracks, so the clip is made the active one.
            data.action, data.action_slot = rest
            if clip:
                strip = tracks[clip].strips[0]
                data.action, data.action_slot = strip.action, strip.action_slot
                start, end = strip.action_frame_start, strip.action_frame_end
                bpy.context.scene.frame_set(int(start + 0.25 * (end - start)))
            armature.update_tag()
            bpy.context.view_layer.update()
            found[clip] = [snapshot(bpy.data.objects[n], f"{prefix}{clip}{n}") for n in worn]
        return found

    adults = snapshots("adult")
    for name in worn:
        reshape(child, bpy.data.objects[name], armature.data.bones)
    children = snapshots("child")
    small = ACTOR_SCALE

    def row(clip, adult_at, short_at, child_at):
        placed = [(o, adult_at, 1) for o in adults[clip]]
        placed += [(o, child_at, small) for o in children[clip]]
        if short_at is not None:
            placed += [(o.copy(), short_at, small) for o in adults[clip]]
        return placed

    shots = [
        ("front", row(None, -1.25, 0.0, 1.15), 0, 0.85, 3.8, (1500, 750)),
        ("side", row(None, -0.7, 0.0, 0.7), 90, 0.85, 2.4, (1100, 850)),
        ("face", row(None, -0.28, None, 0.18), 25, 1.5, 0.9, (1200, 650)),
        ("face_front", row(None, -0.28, None, 0.18), 0, 1.5, 0.9, (1200, 650)),
    ]
    for clip in child.poses:
        shots.append((clip, row(clip, -0.6, None, 0.6), 50, 0.85, 2.4, (1100, 850)))
    render(label, shots, out)


def main():
    parser = argparse.ArgumentParser(prog="child_meshes.py")
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--renders", type=Path)
    args = parser.parse_args(blendtools.script_args())
    if args.renders:
        for label, child in CHILDREN.items():
            picture(label, child, args.renders)
    if args.apply:
        write()


main()
