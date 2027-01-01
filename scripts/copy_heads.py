#!/usr/bin/env python3
"""Copy the head of one outfit onto others in the same humanoid `.blend` file (I134).

    copy_heads.py humanoid-female.blend WithDress WithTunic WithRobe ...   report only
      --renders DIR     picture each neck, before and after, still and turned
      --reach MM        how far a neck vertex may be moved to meet the new head (6)
      --to FILE         save the result to another file
      --apply           save over the file itself

A head is the `Face` and `Eyes` faces above a cut round the neck. The cut runs along edges that the
two outfits share, from under the chin to the nape, and each outfit has its own: the shortest
found, going where their vertices agree best, and across a face, split in two, where one of them lacks an edge. A vertex on the cut stays, with its weights, and moves
to where the first outfit's is; everything above is replaced, with its UVs, colors, weights, sharp
edges and materials. An outfit with no such cut, as under a hood, is refused and left alone.
"""

import argparse
import heapq
import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import blendtools  # noqa: E402

blendtools.relaunch(__file__)

import bmesh  # noqa: E402
import bpy  # noqa: E402
from mathutils import Vector  # noqa: E402

SKIN = {"Face", "Eyes"}
# Metres. Where the cut may run.
CUT_Z = (1.40, 1.485)
# A part of the skin that rises above this is of the head.
HEAD_Z = 1.49
MIDDLE = 1e-4
# What the cut pays to cross a face rather than follow an edge, as metres of length.
ACROSS = 0.1
# Clips to picture, a quarter of the way in.
POSES = ["Default", "HitHead", "Run"]


def skin_slots(mesh):
    return {i for i, m in enumerate(mesh.materials) if m and m.name in SKIN}


def skin_faces(bm, mesh):
    slots = skin_slots(mesh)
    return [f for f in bm.faces if f.material_index in slots]


def find_cut(source, target, reach):
    """The cut, as pairs of a source vertex and its target's, from the chin to the nape."""
    low, high = CUT_Z

    def near(faces):
        return {v for f in faces for v in f.verts if low < v.co.z < high}

    ours, theirs = near(source), near(target)
    ours_faces, their_faces = set(source), set(target)
    twin = {}
    for v in ours:
        best = min(theirs, key=lambda t: (t.co - v.co).length, default=None)
        if best and (best.co - v.co).length < reach and (abs(v.co.x) < MIDDLE) == (
            abs(best.co.x) < MIDDLE
        ):
            twin[v] = best
    middle = [v for v in twin if abs(v.co.x) < MIDDLE]
    starts = [v for v in middle if 0 < v.co.y < 0.05]
    ends = {v for v in middle if v.co.y < -0.05}
    heap = [(0.0, v.index, v, None) for v in starts]
    came = {}
    while heap:
        cost, _, v, before = heapq.heappop(heap)
        if v in came:
            continue
        came[v] = before
        if v in ends:
            path = []
            while v:
                path.append((v, twin[v]))
                v = came[v]
            return path
        for other in {w for f in v.link_faces if f in ours_faces for w in f.verts}:
            if other not in twin or other in came or twin[other] is twin[v]:
                continue
            if not any(twin[other] in f.verts for f in twin[v].link_faces if f in their_faces):
                continue
            step = (other.co - v.co).length + 20 * (twin[other].co - other.co).length
            # Across a face, which is then split, only where there is no edge to follow.
            step += ACROSS * (not joined(v, other)) + ACROSS * (not joined(twin[v], twin[other]))
            heapq.heappush(heap, (cost + step, other.index, other, v))
    return None


def joined(a, b):
    return any(e.other_vert(a) is b for e in a.link_edges)


def split_along(cut, slots):
    """Split the faces that the cut crosses, so that it runs along edges."""
    for a, b in zip(cut, cut[1:]):
        if not joined(a, b):
            face = next(f for f in a.link_faces if b in f.verts and f.material_index in slots)
            bmesh.utils.face_split(face, a, b)


def head_faces(faces, cut):
    """The faces above the cut: the parts of the skin it leaves that reach up into the head."""
    wall = {frozenset(pair) for pair in zip(cut, cut[1:])}
    faces = set(faces)
    head = set()
    while faces:
        part, todo = set(), [faces.pop()]
        while todo:
            f = todo.pop()
            part.add(f)
            for edge in f.edges:
                if frozenset(edge.verts) in wall:
                    continue
                for g in edge.link_faces:
                    if g in faces:
                        faces.remove(g)
                        todo.append(g)
        if max(v.co.z for f in part for v in f.verts) > HEAD_Z:
            head |= part
    return head


def copy_head(source_obj, target_obj, reach):
    """Replace the target's head; a line saying what was done, and whether it was."""
    src, dst = bmesh.new(), bmesh.new()
    src.from_mesh(source_obj.data)
    dst.from_mesh(target_obj.data)
    src.verts.index_update()
    try:
        ours, theirs = skin_faces(src, source_obj.data), skin_faces(dst, target_obj.data)
        pairs = find_cut(ours, theirs, reach)
        if not pairs:
            return False, "no shared cut round the neck"
        split_along([a for a, _ in pairs], skin_slots(source_obj.data))
        split_along([b for _, b in pairs], skin_slots(target_obj.data))
        ours, theirs = skin_faces(src, source_obj.data), skin_faces(dst, target_obj.data)
        new = head_faces(ours, [a for a, _ in pairs])
        old = head_faces(theirs, [b for _, b in pairs])
        for name, faces in (("source", new), ("target", old)):
            lowest = min(v.co.z for f in faces for v in f.verts)
            if lowest < CUT_Z[0]:
                return False, f"the cut leaks: the {name}'s head reaches down to {lowest:.3f} m"
        moved = max((a.co - b.co).length for a, b in pairs)
        on_cut = {b for _, b in pairs}
        left = {v for f in dst.faces if f not in old for v in f.verts}
        shared = {v for f in old for v in f.verts} & left - on_cut
        if shared:
            at = [tuple(round(c, 3) for c in v.co) for v in shared]
            return False, f"the head is also joined to the body off the cut, at {at}"

        names = [m.name if m else None for m in target_obj.data.materials]
        slot = {
            i: names.index(m.name)
            for i, m in enumerate(source_obj.data.materials)
            if m and m.name in SKIN and m.name in names
        }
        count = len(old)
        for a, b in pairs:
            b.co = a.co
        bmesh.ops.delete(dst, geom=list(old), context="FACES")

        deform_src = src.verts.layers.deform.verify()
        deform_dst = dst.verts.layers.deform.verify()
        groups = {}
        for g in source_obj.vertex_groups:
            found = target_obj.vertex_groups.get(g.name)
            groups[g.index] = (found or target_obj.vertex_groups.new(name=g.name)).index
        loops = []
        for kind in ("uv", "color"):
            there = getattr(dst.loops.layers, kind)
            for name, layer in getattr(src.loops.layers, kind).items():
                if name in there:
                    loops.append((kind, layer, there[name]))
        made = dict(pairs)
        for f in new:
            for v in f.verts:
                if v not in made:
                    made[v] = dst.verts.new(v.co)
                    for g, w in v[deform_src].items():
                        made[v][deform_dst][groups[g]] = w
        for f in new:
            g = dst.faces.new([made[v] for v in f.verts])
            g.smooth = f.smooth
            g.material_index = slot[f.material_index]
            for a, b in zip(f.loops, g.loops):
                for kind, layer, there in loops:
                    if kind == "uv":
                        b[there].uv = a[layer].uv
                    else:
                        b[there] = a[layer]
        for f in new:
            for e in f.edges:
                twin = dst.edges.get([made[v] for v in e.verts])
                twin.smooth, twin.seam = e.smooth, e.seam
        dst.normal_update()
        dst.to_mesh(target_obj.data)
        target_obj.data.update()
        return True, (
            f"{count} faces replaced by {len(new)}; a cut of {len(pairs)} vertices, "
            f"moved by up to {moved * 1000:.1f} mm"
        )
    finally:
        src.free()
        dst.free()


def picture(objects, armature, out, suffix):
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_WORKBENCH"
    shading = scene.display.shading
    shading.light, shading.color_type = "STUDIO", "TEXTURE"
    scene.render.resolution_x = scene.render.resolution_y = 420
    camera = bpy.data.objects.get("HeadCamera")
    if camera is None:
        camera = bpy.data.objects.new("HeadCamera", bpy.data.cameras.new("HeadCamera"))
        scene.collection.objects.link(camera)
        camera.data.type = "ORTHO"
        camera.data.ortho_scale = 0.42
    scene.camera = camera
    hidden = {o: o.hide_render for o in scene.objects}
    data = armature.animation_data
    rest = (data.action, data.action_slot)
    for obj in objects:
        for o in scene.objects:
            o.hide_render = o is not obj
        for pose in POSES:
            strip = data.nla_tracks[pose].strips[0]
            data.action, data.action_slot = strip.action, strip.action_slot
            start, end = strip.action_frame_start, strip.action_frame_end
            scene.frame_set(int(start + 0.25 * (end - start)))
            bpy.context.view_layer.update()
            graph = bpy.context.evaluated_depsgraph_get()
            head = armature.evaluated_get(graph).pose.bones["head"].matrix.translation
            for name, angle in (("front", 30), ("back", 150)):
                a = math.radians(angle)
                aim = head + Vector((0, 0, 0.03))
                camera.location = aim + Vector((math.sin(a) * 5, math.cos(a) * 5, 0))
                camera.rotation_euler = (math.pi / 2, 0, math.pi - a)
                scene.render.filepath = str(Path(out) / f"{obj.name}_{pose}_{name}_{suffix}.png")
                bpy.ops.render.render(write_still=True)
    data.action, data.action_slot = rest
    for o, was in hidden.items():
        o.hide_render = was


def main():
    parser = argparse.ArgumentParser(prog="copy_heads.py")
    parser.add_argument("file", type=Path)
    parser.add_argument("source")
    parser.add_argument("targets", nargs="+")
    parser.add_argument("--renders", type=Path)
    parser.add_argument("--reach", type=float, default=6.0)
    parser.add_argument("--to", type=Path)
    parser.add_argument("--apply", action="store_true")
    args = parser.parse_args(blendtools.script_args())
    path = blendtools.blend_files([args.file])[0]

    def copy_all():
        bpy.ops.wm.open_mainfile(filepath=str(path))
        source = bpy.data.objects[args.source]
        reach = args.reach / 1000
        return [(t, *copy_head(source, bpy.data.objects[t], reach)) for t in args.targets]

    if args.renders:
        bpy.ops.wm.open_mainfile(filepath=str(path))
        armature = bpy.data.objects[args.source].modifiers["Armature"].object
        picture([bpy.data.objects[t] for t in args.targets], armature, args.renders, "before")
    results = copy_all()
    for target, done, line in results:
        print(f"{'copied ' if done else 'REFUSED'} {target}: {line}")
    if args.renders:
        armature = bpy.data.objects[args.source].modifiers["Armature"].object
        picture([bpy.data.objects[t] for t in args.targets], armature, args.renders, "after")
        copy_all()
    if args.to or args.apply:
        out = path if args.apply else args.to.resolve()
        bpy.ops.wm.save_as_mainfile(filepath=str(out), relative_remap=True)
        print(f"wrote {out}")


main()
