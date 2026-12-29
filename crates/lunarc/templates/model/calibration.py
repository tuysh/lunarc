"""A small, self-contained reference for checking an actual Studio import.

Draw in studs on an XY workbench, then store the editable meshes in meters.
All images are generated here. The artist needs no fonts or external files.
"""
from math import cos, sin, tau

import bpy
import numpy as np
from mathutils import Vector

from parts import Workshop

STUD = 0.28
RADIUS, RISE = 0.375, 0.16
CARD, VENTS, BUMPS = "04 Brújula", "05 Rejilla", "06 Relieve"


def grid(w, h):
    v, u = np.mgrid[:h, :w].astype(np.float32)
    return (u + 0.5) / w, (v + 0.5) / h


def rgb(color):
    return np.array(list(bytes.fromhex(color)), np.float32) / 255


def compass():
    """Asymmetric registration marks, axes, four colors and a neutral ramp."""
    u, v = grid(512, 256)
    a = np.ones((*u.shape, 4), dtype=np.float32)
    pixels = a[:, :, :3]
    navy, mint, red, ivory = map(rgb, ("132C44", "68EAD7", "FF6446", "FFF7E0"))
    pixels[:] = navy
    x, y = 2 * u - 0.51, v - 0.50
    r = np.hypot(x, y)
    pixels[r < 0.39] = rgb("1C4D60")
    pixels[abs(r - 0.39) < 0.009] = ivory
    pixels[abs(r - 0.29) < 0.004] = mint
    ticks = np.sin(16 * np.arctan2(x, y))
    pixels[(abs(ticks) < 0.17) & (r > 0.314) & (r < 0.38)] = ivory
    # Short white tail, long red tip. A mirrored or rotated UV is easy to see.
    pixels[abs(y) < (0.35 - abs(x)) * 0.21] = mint
    pixels[(y < 0) & (abs(x) < (0.25 + y) * 0.40)] = ivory
    pixels[(y >= 0) & (abs(x) < (0.36 - y) * 0.28)] = red
    pixels[r < 0.057] = navy
    pixels[r < 0.029] = ivory
    # An X arrow to the right of the dial. The point is aligned with +X.
    right = 2 * u - 1
    pixels[(abs(right - 0.12) < 0.063) & (abs(y) < 0.064)
           & (abs(abs(right - 0.12) - abs(y)) < 0.015)] = ivory
    pixels[(right > 0.24) & (right < 0.86) & (abs(y) < 0.014)] = ivory
    pixels[(right > 0.75) & (abs(y) < (0.90 - right) * 0.57)] = ivory
    for i, color in enumerate(("FF533D", "FFCC54", "48DA9F", "528DFF")):
        column = abs(right - 0.15 - i * 0.22) < 0.101
        pixels[column & (abs(y - 0.254) < 0.12)] = rgb(color)
        pixels[column & (abs(y + 0.254) < 0.12)] = (32, 96, 160, 224)[i] / 255
    return a


def image_node(tree, name, data, x, y, *, color=False):
    h, w = data.shape[:2]
    image = bpy.data.images.new(name, w, h, alpha=True)
    image.colorspace_settings.name = "sRGB" if color else "Non-Color"
    image.pixels.foreach_set(data.astype(np.float32).ravel())
    image.update()
    image.pack()
    node = tree.nodes.new("ShaderNodeTexImage")
    node.image, node.location = image, (x, y)
    return node


def panel(obj):
    """Keep the top face aligned to Blender +X and +Y. Give edges a plain border."""
    mesh = obj.data
    uv = mesh.uv_layers.active.data
    coords = np.array([v.co[:] for v in mesh.vertices])
    coords = (coords - coords.min(axis=0)) / np.ptp(coords, axis=0)
    for poly in mesh.polygons:
        for loop in poly.loop_indices:
            x, y, z = coords[mesh.loops[loop].vertex_index]
            if abs(poly.normal.z) > 0.5:
                uv[loop].uv = (x, y)
            else:
                uv[loop].uv = (x if abs(poly.normal.y) > 0.5 else y, 0.01 + z * 0.01)
    mat = obj.active_material.copy()
    obj.data.materials[0] = mat
    mat.name = obj.name
    tree = mat.node_tree
    return mat, tree, tree.nodes.get("Principled BSDF")


def artwork(objects):
    _, tree, bsdf = panel(objects[CARD])
    card = image_node(tree, "Carta", compass(), -470, 290, color=True)
    tree.links.new(card.outputs["Color"], bsdf.inputs["Base Color"])

    mat, tree, bsdf = panel(objects[VENTS])
    u, v = grid(256, 256)
    rgba = np.ones((*u.shape, 4), dtype=np.float32)
    rgba[:, :, :3] = rgb("22415A")
    for y in (0.25, 0.50, 0.75):
        distance = np.hypot(np.maximum(abs(u - 0.5) - 0.27, 0), v - y)
        rgba[distance < 0.107, :3] = rgb("99BDCB")
        rgba[distance < 0.090, 3] = 0
    node = image_node(tree, "Rejilla", rgba, -470, 260, color=True)
    tree.links.new(node.outputs["Color"], bsdf.inputs["Base Color"])
    tree.links.new(node.outputs["Alpha"], bsdf.inputs["Alpha"])
    if hasattr(mat, "surface_render_method"):
        mat.surface_render_method = "BLENDED"
    else:
        mat.blend_method = "BLEND"

    # The three simulated domes share the shape of the first, physical one.
    _, tree, bsdf = panel(objects[BUMPS])
    u, v = grid(512, 128)
    x, y = (u * 4) % 1 - 0.5, v - 0.5
    weight = 4 * RISE / RADIUS ** 2 * np.maximum(0, 1 - (x * x + y * y) / RADIUS ** 2)
    weight[u < 0.25] = 0
    normal = np.stack((x * weight, y * weight, np.ones_like(u)), axis=2)
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)
    rgba = np.ones((*u.shape, 4), dtype=np.float32)
    rgba[:, :, :3] = 0.5 + 0.5 * normal
    node = image_node(tree, "Relieve OpenGL", rgba, -800, -330)
    decode = tree.nodes.new("ShaderNodeNormalMap")
    decode.location = (-420, -330)
    tree.links.new(node.outputs["Color"], decode.inputs["Color"])
    tree.links.new(decode.outputs["Normal"], bsdf.inputs["Normal"])
    rgba[:, :, 0] = 1
    rgba[:, :, 1] = np.where((u >= 0.50) & (u < 0.75), 0.92, 0.27)
    rgba[:, :, 2] = u >= 0.75
    pbr = image_node(tree, "Rugosidad y metal", rgba, -800, 210)
    split = tree.nodes.new("ShaderNodeSeparateColor")
    split.location = (-420, 210)
    tree.links.new(pbr.outputs["Color"], split.inputs[0])
    tree.links.new(split.outputs[1], bsdf.inputs["Roughness"])
    tree.links.new(split.outputs[2], bsdf.inputs["Metallic"])

def dome(part):
    # At radius r the height is RISE * (1 - (r/RADIUS)^2)^2. The normal
    # texture above uses its derivative in the matching tangent basis.
    sides, rings = 48, 12
    cx, cy, bottom = -1.5, -1.13, 0.66
    points = [(cx, cy, bottom + RISE)]
    faces = []
    for j in range(1, rings + 1):
        t = j / rings
        z = bottom + RISE * (1 - t * t) ** 2
        for i in range(sides):
            angle = tau * i / sides
            points.append((cx + RADIUS * t * cos(angle), cy + RADIUS * t * sin(angle), z))
            a = 1 + (j - 1) * sides + i
            b = 1 + (j - 1) * sides + (i + 1) % sides
            faces.append((0, a, b) if j == 1 else (a - sides, a, b, b - sides))
    bottom_ring = len(points)
    for i in range(sides):
        k = bottom_ring - sides + i
        x, y, _ = points[k]
        points.append((x, y, bottom - 0.05))
        n = bottom_ring - sides + (i + 1) % sides
        faces.append((k, k + sides, n + sides, n))
    faces.append(tuple(reversed(range(bottom_ring, bottom_ring + sides))))
    part.add(points, faces)


def create(palette):
    shop = Workshop(palette)
    shop.colors["enamel"] = "477BA4"
    shop.part("01 Base", "trim", 0.095).box((0, 0, 0.25), (8, 4, 0.50))
    shop.part("02 Cubo", "accent", 0.045).box((-3, -0.82, 1.06), (1, 1, 1))
    dome(shop.part("03 Cúpula", "enamel"))
    shop.part(CARD, "pearl").box((0, 0.62, 0.58), (4, 2, 0.16))
    shop.part(VENTS, "ink").box((3, -0.82, 0.72), (1.44, 1.44, 0.06))
    shop.part(BUMPS, "enamel").box((0, -1.13, 0.58), (4, 1, 0.16))
    shop.part("07 Testigo", "gold", 0.02).box((3, -0.82, 0.59), (1.45, 1.45, 0.18))
    rim = shop.part("08 Marcos", "iron", 0.022)
    rim.box((0, 0.62, 0.55), (4.13, 2.13, 0.12))
    rim.box((0, -1.13, 0.55), (4.13, 1.13, 0.12))
    rim.box((-3, -0.82, 0.53), (1.44, 1.44, 0.06))
    rim.box((3, -0.82, 0.56), (1.55, 1.55, 0.12))
    trims = shop.part("11 Bandas", "pearl", 0.012)
    rings = shop.part("12 Aros", "gold", 0.014)
    for side, name in [(-1, "09 Poste izquierdo"), (1, "10 Poste derecho")]:
        poles = shop.part(name, "roof", 0.024)
        x, y = 3 * side, 1
        poles.beam((x, y, 0.5), (x, y, 0.67), 0.64, 32)
        poles.beam((x, y, 0.67), (x, y, 2), 0.43, 32)
        trims.beam((x, y, 1.39), (x, y, 1.63), 0.448, 32)
        rings.beam((x, y, 0.82), (x, y, 0.94), 0.45, 32)
    ruler = shop.part("13 Regla", "pearl", 0.005)
    # Quarter studs. Major marks line up with the posts at X = ±3.
    for i in range(-14, 15):
        height = (0.18, 0.05, 0.10, 0.05)[i % 4]
        ruler.box((i * 0.25, -1.805, 0.505), (0.038, height, 0.060))
    collection = shop.finish("Calibración")
    objs = collection.objects
    artwork(objs)
    ref = objs["03 Cúpula"]
    ref.active_material.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.27
    for poly in ref.data.polygons:
        poly.use_smooth = poly.normal.z > 0
    for obj in objs:
        for v in obj.data.vertices:
            v.co *= STUD
        obj.location *= STUD
        obj.data.update()
    bpy.context.view_layer.update()
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                space = area.spaces.active
                space.shading.type = "MATERIAL"
                space.region_3d.view_rotation = Vector((-0.3, 1, -1.4)).to_track_quat("-Z", "Y")
                space.region_3d.view_distance *= STUD
                space.region_3d.view_location = (0, 0, STUD)
