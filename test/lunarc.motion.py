"""Deterministic Blender fixtures for distinguishing action, scene mix and root travel."""

from pathlib import Path
import sys

import bpy

base = Path(sys.argv[sys.argv.index("--") + 1])
bpy.ops.wm.open_mainfile(filepath=str(base / "Ave.blend"), load_ui=False, use_scripts=False)
scene = bpy.context.scene
scene.unit_settings.scale_length = .28
rig = bpy.data.objects["Martin"]
plumage = bpy.data.objects["Plumaje"]
data = rig.animation_data
root = rig.pose.bones["Root"]
data.action = None
drift = bpy.data.actions.new("Ida y vuelta")
data.action = drift
for frame, x in [(1, 0.), (16, .4), (31, 0.)]:
    root.location = (x, 0., 0.)
    root.keyframe_insert(data_path="location", frame=frame)
data.action = None
track = data.nla_tracks.new()
track.strips.new("Trayecto", 1, drift)
scene.frame_set(16)


def save(name):
    assert "FINISHED" in bpy.ops.wm.save_as_mainfile(filepath=str(base / name), compress=True, check_existing=False)


save("Mezcla.blend")
# A second visible armature and an invalid skin on the first one.
other = rig.copy()
other.name = "Otro"
bpy.context.collection.objects.link(other)
for group in plumage.vertex_groups:
    group.remove([0, 1])
for group in list(plumage.vertex_groups)[:5]:
    group.add([1], .2, "REPLACE")
plumage.shape_key_add(name="Base")
plumage.shape_key_add(name="Sonrisa")
save("Rotos.blend")
