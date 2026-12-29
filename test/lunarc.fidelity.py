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
t.image.colorspace_settings.name = "Non-Color"
# One node feeds five channels. Only color and emission should be encoded.
tree = m.node_tree
tree.links.new(t.outputs["Color"], b.inputs["Emission Color"])
b.inputs["Emission Strength"].default_value = 0.75
split = tree.nodes.new("ShaderNodeSeparateColor")
tree.links.new(t.outputs["Color"], split.inputs["Color"])
tree.links.new(split.outputs[1], b.inputs["Roughness"])
tree.links.new(split.outputs[2], b.inputs["Metallic"])
save("shared-linear")
o = start()
m, b = surface(o)
t = pattern(m, "color")
t.image.colorspace_settings.name = "Linear Rec.709"
m.node_tree.links.new(t.outputs["Color"], b.inputs["Base Color"])
save("linear")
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

# An alpha mask on a flat, scene-linear BSDF color used to produce a dark GLB.
o = start()
m, b = surface(o, (0.09, 0.55, 0.8, 1))
tex = m.node_tree.nodes.new("ShaderNodeTexChecker")
tex.inputs["Scale"].default_value = 3
m.node_tree.links.new(tex.outputs["Fac"], b.inputs["Alpha"])
if hasattr(m, "surface_render_method"):
    m.surface_render_method = "BLENDED"
else:
    m.blend_method = "BLEND"
save("cutout")

# Comparing two white copies misses the loss of a per-object color. Check the
# expected red pixels of the delivered image independently in lunarc.channels.
o = start()
m, b = surface(o)
o.color = (0.8, 0.025, 0.05, 1)
o.pass_index = 17
info = m.node_tree.nodes.new("ShaderNodeObjectInfo")
m.node_tree.links.new(info.outputs["Color"], b.inputs["Base Color"])
save("tint")
m.node_tree.links.new(info.outputs["Random"], b.inputs["Base Color"])
save("random")

o = start()
m, b = surface(o)
tex = pattern(m, "color")
m.node_tree.links.new(tex.outputs["Color"], b.inputs["Base Color"])
while o.data.uv_layers:
    o.data.uv_layers.remove(o.data.uv_layers[0])
save("nouv")

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.curve.primitive_bezier_curve_add()
curve = bpy.context.object
curve.data.bevel_depth = 0.2
curve.data.bevel_resolution = 4
curve.data.use_fill_caps = True
surface(curve)
save("curve")
bpy.ops.object.text_add(location=(1.5, 0.6, 0.25))
letters = bpy.context.object
letters.data.body = "Costa"
letters.data.extrude = 0.09
surface(letters, (0.3, 0.6, 0.75, 1))
save("text")

# Geometry Nodes can mix ordinary mesh faces and unrealized object instances.
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.mesh.primitive_cube_add(size=3)
source = bpy.context.object
source.name = "Bosque"
subsurf = source.modifiers.new("Suavizar", "SUBSURF")
subsurf.levels = 1
subsurf.render_levels = 2
save("levels")
source.modifiers.remove(subsurf)
modifier = source.modifiers.new("Arboleda", "NODES")
graph = bpy.data.node_groups.new("Árboles", "GeometryNodeTree")
modifier.node_group = graph
for direction in ("INPUT", "OUTPUT"):
    graph.interface.new_socket(name="Geometry", in_out=direction, socket_type="NodeSocketGeometry")
input_node = graph.nodes.new("NodeGroupInput")
result = graph.nodes.new("NodeGroupOutput")
points = graph.nodes.new("GeometryNodeInstanceOnPoints")
tree = graph.nodes.new("GeometryNodeMeshCube")
tree.inputs["Size"].default_value = (0.2, 0.3, 2)
join = graph.nodes.new("GeometryNodeJoinGeometry")
graph.links.new(input_node.outputs[0], points.inputs["Points"])
graph.links.new(tree.outputs["Mesh"], points.inputs["Instance"])
graph.links.new(input_node.outputs[0], join.inputs["Geometry"])
graph.links.new(points.outputs["Instances"], join.inputs["Geometry"])
graph.links.new(join.outputs["Geometry"], result.inputs[0])
save("instances")
