"""Issue #1. A saved hidden cube and a second scene with nested animation."""
import sys
from pathlib import Path

import bpy

folder = Path(sys.argv[-1])


def save(name):
    bpy.ops.wm.save_as_mainfile(filepath=str(folder / (name + ".blend")), check_existing=False)


outdoor = bpy.context.scene
cube = bpy.data.objects["Cube"]
for frame, hidden in ((1, True), (34, False)):
    cube.hide_render = hidden
    cube.keyframe_insert("hide_render", frame=frame)
outdoor.frame_set(1)
save("Oculto")

outdoor.name = "Exterior del puerto"
outdoor.timeline_markers.new("Puente abierto", frame=34)
walk = bpy.data.collections.new("Paseo")
outdoor.collection.children.link(walk)
for c in list(cube.users_collection):
    c.objects.unlink(cube)
walk.objects.link(cube)
cube.name = "Puente"
cube.location = (1., 0., 0.)
copy = cube.modifiers.new("Ancho", "ARRAY")
copy.use_relative_offset = False
copy.use_constant_offset = True
copy.constant_offset_displace = (3., 0., 0.)

helper = bpy.data.objects.new("Guía", None)
walk.objects.link(helper)
cube.parent = helper
marker = bpy.data.objects.new("SPAWN_Puerto", None)
walk.objects.link(marker)
marker.empty_display_type = "CUBE"
marker.parent = helper
marker.location = (1, 0, 2)

hidden = bpy.data.collections.new("Bastidores")
walk.children.link(hidden)
hidden.hide_render = True
hidden.objects.link(cube.copy())

mat = bpy.data.materials.new("Cambio de luz")
mat.use_nodes = True
cube.data.materials.clear()
cube.data.materials.append(mat)
color = mat.node_tree.nodes.new("ShaderNodeRGB").outputs[0]
mat.node_tree.links.new(color, mat.node_tree.nodes.get("Principled BSDF").inputs["Base Color"])
for frame, x, number, value in [(1, -11., 1, .04), (34, 9., 2, .64)]:
    helper.location = (x, -4., 3.)
    helper.keyframe_insert("location", frame=frame)
    copy.count = number
    copy.keyframe_insert("count", frame=frame)
    color.default_value = (value, value, value, 1.)
    color.keyframe_insert("default_value", frame=frame)
outdoor.frame_set(1)

indoor = bpy.data.scenes.new("Interior")
bpy.context.window.scene = indoor
indoor.frame_set(12)
bpy.ops.mesh.primitive_cube_add(size=1)
shape = bpy.context.object
shape.shape_key_add(name="Basis")
key = shape.shape_key_add(name="Abrir")
key.data[0].co.x -= 1
key.value = 1.
save("Puerto")
