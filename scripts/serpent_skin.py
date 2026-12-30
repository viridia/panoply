"""Paint the serpent's scales, and wrap them round its body (PAN284).

Runs in Blender with `artwork/characters/serpent.blend` open, through the Blender MCP's
`execute_blender_code` or a headless `--python` script:

    exec(open("/Users/talin/Projects/games/panoply/scripts/serpent_skin.py").read())
    paint()
    wrap()

`paint` writes `SerpentSkin.png` beside the file, in grays that the `Skin` color tints: each scale is
one flat tone, darker for the diamonds down the back and paler for the belly. No light is painted
in. The head is left plain, to be painted by hand, so an image already there is kept unless told
`overwrite=True`.

`wrap` lays the texture round the body, and multiplies the `Skin` material's color by it. Across, the
texture is half the way round, from the belly to the back, since the mesh is mirrored; up, it is the
length of the snake, the head at the top. It does not save the file.
"""

import math
from pathlib import Path

import bpy
import numpy as np

SKIN = Path(bpy.data.filepath).parent / "SerpentSkin.png"
# In pixels. There are no mipmaps, so finer would shimmer at the game's distance.
WIDTH, HEIGHT = 128, 1024
# Of the texture, along the armature's Y, in metres.
TAIL, NOSE = -3.2, 1.4

# Scales around the body, and the length of one in metres.
AROUND, SCALE = 12, 0.085
# In scales: a diamond's length with the gap after it, and half its own length and width.
PERIOD, HALF_LENGTH, HALF_WIDTH = 5, 2.35, 2.0
# The diamonds end here and the scales fade by the second, in metres along Y.
NECK, PLAIN = 0.72, 1.0
# Tones, as shares of the tint: inside the diamonds, along their edges, just outside them, the
# flanks, and the belly.
INNER, EDGE, HALO, FLANK, BELLY = 0.56, 0.44, 1.0, 0.80, 0.95
# How much a scale's tone strays from these, and how much darker the lines between scales are.
MOTTLE, LINE = 0.10, 0.72


def paint(overwrite=False):
    if SKIN.exists() and not overwrite:
        return f"{SKIN.name} is there already: kept"
    fine = 4
    rows, cols = np.mgrid[0 : HEIGHT * fine, 0 : WIDTH * fine]
    y = TAIL + (rows + 0.5) / (HEIGHT * fine) * (NOSE - TAIL)
    # In scales: from the middle of the back, and along the body.
    side = (1 - (cols + 0.5) / (WIDTH * fine)) * AROUND / 2
    along = y / SCALE
    # The scales are the squares of a grid turned by 45 degrees.
    p, q = side + along, side - along
    i, j = np.floor(p + 0.5).astype(int), np.floor(q + 0.5).astype(int)
    exact, side, along = side, np.abs(i + j) / 2, (i - j) / 2

    from_middle = np.abs(np.mod(along, PERIOD) - PERIOD / 2)
    diamond = side / HALF_WIDTH + from_middle / HALF_LENGTH
    tone = np.select([diamond < 0.72, diamond < 1.02, diamond < 1.4], [INNER, EDGE, HALO], FLANK)
    tone = np.where(side > AROUND / 2 - 1.6, BELLY, tone)
    # On the head, the belly's paleness blends into the flanks'.
    pale = np.clip((exact - (AROUND / 2 - 2.6)) / 1.6, 0, 1)
    tone = np.where(along * SCALE < NECK, tone, FLANK + (BELLY - FLANK) * pale)

    rng = np.random.default_rng(4)
    stray = rng.uniform(-MOTTLE, MOTTLE, (400, 400))[i % 400, j % 400]
    fade = np.clip((PLAIN - y) / (PLAIN - NECK), 0, 1)
    tone = np.clip(tone + stray * fade, 0, 1)
    edge = np.maximum(np.abs(p - i), np.abs(q - j)) > 0.43
    tone = np.where(edge, tone * (1 - (1 - LINE) * fade), tone)

    tone = tone.reshape(HEIGHT, fine, WIDTH, fine).mean((1, 3))
    pixels = np.ones((HEIGHT, WIDTH, 4), dtype=np.float32)
    pixels[..., :3] = tone[..., None]
    image = bpy.data.images.new("SerpentSkinPaint", WIDTH, HEIGHT)
    image.pixels.foreach_set(pixels.ravel())
    image.filepath_raw, image.file_format = str(SKIN), "PNG"
    image.save()
    bpy.data.images.remove(image)
    return f"painted {SKIN.name}"


def wrap():
    if bpy.context.object and bpy.context.object.mode != "OBJECT":
        bpy.ops.object.mode_set(mode="OBJECT")
    arm, body = bpy.data.objects["Armature"], bpy.data.objects["Serpent"]
    mesh = body.data
    to_arm = arm.matrix_world.inverted() @ body.matrix_world
    points = [to_arm @ v.co for v in mesh.vertices]

    def middle(y):
        ring = [p.z for p in points if abs(p.y - y) < 0.05]
        return (min(ring) + max(ring)) / 2

    middles = [middle(p.y) for p in points]
    uv = mesh.uv_layers.active.data
    for loop in mesh.loops:
        p = points[loop.vertex_index]
        around = math.atan2(abs(p.x), middles[loop.vertex_index] - p.z) / math.pi
        uv[loop.index].uv = (around, (p.y - TAIL) / (NOSE - TAIL))

    material = mesh.materials["Skin"]
    nodes, links = material.node_tree.nodes, material.node_tree.links
    shader = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
    base = shader.inputs["Base Color"]
    if base.is_linked:
        return "wrapped; its material is textured already"
    # As the canine's coat is.
    color = nodes.new("ShaderNodeRGB")
    color.outputs[0].default_value = base.default_value
    image = nodes.new("ShaderNodeTexImage")
    image.image = bpy.data.images.load(str(SKIN), check_existing=True)
    image.image.filepath = f"//{SKIN.name}"
    mix = nodes.new("ShaderNodeMix")
    mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
    mix.inputs["Factor"].default_value = 1.0
    x, y = shader.location
    color.location, image.location, mix.location = (x - 500, y), (x - 560, y - 220), (x - 220, y)
    sockets = [s for s in mix.inputs if s.type == "RGBA"]
    links.new(color.outputs[0], sockets[0])
    links.new(image.outputs["Color"], sockets[1])
    links.new(next(s for s in mix.outputs if s.type == "RGBA"), base)
    return "wrapped"
