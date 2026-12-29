"""Static scenes with known texture, material, UV and geometry edge cases."""

import sys
from pathlib import Path

import bpy
import numpy as np

path = Path(sys.argv[-1]).resolve()


def save(name):
    bpy.context.view_layer.update()
    bpy.ops.wm.save_as_mainfile(filepath=str(path / (name + ".blend")), compress=True)


def start():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.mesh.primitive_cube_add(size=2)
    o = bpy.context.object
    o.name = "Azulejo"
    return o


def surface(o, color=(0.3, 0.35, 0.7, 1)):
    mat = bpy.data.materials.new("Cerámica")
    mat.use_nodes = True
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = color
    o.data.materials.append(mat)
    return mat, shader


def pattern(mat, kind):
    n = 128
    img = bpy.data.images.new(kind, n, n, alpha=True)
    y, x = np.mgrid[:n, :n]
    if kind in ("color", "alpha"):
        rgba = np.where(
            (x // 16 + y // 8) % 2 == 0,
            np.array([0.8, 0.16, 0.04, 1])[:, None, None],
            np.array([0.02, 0.55, 0.4, 1])[:, None, None],
        )
        if kind == "alpha":
            rgba[3] = (x % 20) / 19
    else:
        img.colorspace_settings.name = "Non-Color"
        if kind == "normal":
            rgba = np.array([0.5 + np.sin(x / 8) / 30, 0.5 + np.cos(y / 5) / 10, 0.98 + 0 * x, 1 + 0 * x])
        else:
            values = ((x * (2 if kind == "metal" else 1) + y) % n) / n
            rgba = np.array([values, values, values, 1 + 0 * x])
    img.pixels.foreach_set(rgba.transpose(1, 2, 0).flatten().astype("f"))
    img.filepath_raw = str(path / (kind + ".png"))
    img.file_format = "PNG"
    img.save()
    img.pack()
    tex = mat.node_tree.nodes.new("ShaderNodeTexImage")
    tex.image = img
    return tex


def pbr(o):
    m, b = surface(o)
    tree = m.node_tree
    for k, s in [("color", "Base Color"), ("rough", "Roughness"), ("metal", "Metallic")]:
        t = pattern(m, k)
        tree.links.new(t.outputs["Color"], b.inputs[s])
    t = pattern(m, "normal")
    n = tree.nodes.new("ShaderNodeNormalMap")
    tree.links.new(t.outputs["Color"], n.inputs["Color"])
    tree.links.new(n.outputs["Normal"], b.inputs["Normal"])
    return m, b


o = start()
m, b = pbr(o)
save("pbr")
m2, b2 = surface(o, (0.8, 0.2, 0.03, 1))
for p in o.data.polygons:
    if p.index % 2:
        p.material_index = 1
save("two")
o = start()
m, b = surface(o)
t = pattern(m, "alpha")
m.node_tree.links.new(t.outputs["Color"], b.inputs["Base Color"])
m.node_tree.links.new(t.outputs["Alpha"], b.inputs["Alpha"])
if hasattr(m, "surface_render_method"):
    m.surface_render_method = "BLENDED"
else:
    m.blend_method = "BLEND"
save("alpha")
o = start()
m, b = surface(o)
t = pattern(m, "color")
m.node_tree.links.new(t.outputs["Color"], b.inputs["Base Color"])
o.data.uv_layers.new(name="Segundo")
o.data.uv_layers.active_index = 1
o.data.uv_layers[1].active_render = True
for loop in o.data.uv_layers[1].data:
    loop.uv.x += 0.5
save("uv")
o = start()
m, b = surface(o)
t = m.node_tree.nodes.new("ShaderNodeTexChecker")
t.inputs["Color1"].default_value = (0.8, 0.06, 0.02, 1)
t.inputs["Color2"].default_value = (0.02, 0.4, 0.7, 1)
t.inputs["Scale"].default_value = 8
m.node_tree.links.new(t.outputs["Color"], b.inputs["Base Color"])
save("checker")
o = start()
m, b = surface(o)
t = pattern(m, "color")
m.node_tree.links.new(t.outputs["Color"], b.inputs["Base Color"])
a = m.node_tree.nodes.new("ShaderNodeTexNoise")
m.node_tree.links.new(a.outputs["Fac"], b.inputs["Roughness"])
save("partial")
o = start()
m, b = surface(o)
o.data.vertices[0].co.z += 1.2
o.data.vertices[7].co.x += 0.32
o.rotation_euler = (0.41, 0.2, 0.61)
o.scale = (1.3, 0.8, 0.5)
for poly in o.data.polygons:
    poly.use_smooth = True
save("warp")
o.scale = (-1.3, 0.8, 0.5)
save("mirrored")
