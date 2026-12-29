"""Build a mixed project to exercise collection filters and real Blender modifiers."""

import sys

import bpy


def group(name, obj):
    collection = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(collection)
    for old in list(obj.users_collection):
        old.objects.unlink(obj)
    collection.objects.link(obj)


bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.mesh.primitive_cube_add()
cube = bpy.context.object
cube.name = "Animated"
cube.keyframe_insert(data_path="location", frame=1)
cube.location.x = 2
cube.keyframe_insert(data_path="location", frame=10)
group("Moving", cube)
bpy.ops.mesh.primitive_cube_add()
hidden = bpy.context.object
hidden.name = "Hidden"
hidden.hide_render = True
bpy.ops.mesh.primitive_plane_add(calc_uvs=False)
surface = bpy.context.object
surface.name = "Sheet"
surface.scale = (-1, 1, 1)
group("Warnings", surface)
bpy.ops.mesh.primitive_cube_add()
safe = bpy.context.object
safe.name = "Solid"
modifier = safe.modifiers.new(name="Segments", type="SUBSURF")
modifier.levels = 1
modifier.render_levels = 1
group("Ready", safe)
bpy.ops.object.armature_add()
group("Skeleton", bpy.context.object)
bpy.ops.wm.save_as_mainfile(filepath=sys.argv[-1])
