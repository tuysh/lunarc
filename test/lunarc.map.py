"""Small trusted Blender fixtures for checking world coordinates and failure modes."""
from pathlib import Path
from math import pi
import sys

import bpy

dest = Path(sys.argv[-1])
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.unit_settings.system = "METRIC"
scene.unit_settings.scale_length = 0.01

def collection(parent, name):
    result = bpy.data.collections.new(name)
    parent.children.link(result)
    return result


def save(name):
    bpy.ops.wm.save_as_mainfile(filepath=str(dest / name), check_existing=False)


root = collection(scene.collection, "Mundo")
zone = collection(root, "Portón")
west = collection(zone, "Fachada")
east = collection(root, "Plaza")
hidden = collection(root, "Descartado")
hidden.hide_render = True
pivot = bpy.data.objects.new("Raíz", None)
pivot.location = (20, 40, 60)
pivot.rotation_euler[2] = pi / 2
west.objects.link(pivot)

bpy.ops.mesh.primitive_cube_add(size=2)
cube = bpy.context.object
scene.collection.objects.unlink(cube)
west.objects.link(cube)
cube.name = 'Muro </script> & "x"'
cube.parent = pivot
cube.location = (10, 0, 0)
cube.scale = (3, 2, 1)
other = cube.copy()
other.name = "Acera"
other.parent = None
other.location = (-100, -50, 0)
east.objects.link(other)
invisible = other.copy()
invisible.name = "No exportar"
hidden.objects.link(invisible)
marker = bpy.data.objects.new("COL_Puerta", None)
marker.empty_display_type = "CUBE"
marker.empty_display_size = 1
marker.parent = pivot
marker.scale = (3, 2, 1)
marker.location = cube.location
west.objects.link(marker)
bpy.context.view_layer.update()
save("world.blend")

east.objects.link(cube)
save("duplicate.blend")
east.objects.unlink(cube)
marker.empty_display_type = "PLAIN_AXES"
save("bad-marker.blend")
marker.empty_display_type = "CUBE"
cube.keyframe_insert(data_path="location", frame=1)
save("moving.blend")
