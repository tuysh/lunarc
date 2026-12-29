"""Check the finished GLB like an importer, independently of the source file."""
import sys

import bpy
import numpy as np

bpy.ops.wm.read_factory_settings(use_empty=True)
assert "FINISHED" in bpy.ops.import_scene.gltf(filepath=sys.argv[-1])
pieces = {o.name.split(" ", 1)[0]: o for o in bpy.context.scene.objects if o.type == "MESH"}
assert len(pieces) == 13


def read_panel(key):
    obj = pieces[key]
    mesh = obj.data
    assert len(mesh.uv_layers) == 1
    # From above, the tip must point toward +Y in Blender (-Z in Studio).
    top = [loop for face in mesh.polygons if face.normal.z > 0.99 for loop in face.loop_indices]
    assert len(top) == 6
    for index in top:
        x, y, _ = mesh.vertices[mesh.loops[index].vertex_index].co
        np.testing.assert_allclose(mesh.uv_layers[0].data[index].uv,
                                   (0.5 + x / obj.dimensions.x, 0.5 + y / obj.dimensions.y), atol=1e-5)
    images = []
    for node in obj.active_material.node_tree.nodes:
        if node.type == "TEX_IMAGE":
            w, h = node.image.size
            rgba = np.empty(w * h * 4, dtype=np.float32)
            node.image.pixels.foreach_get(rgba)
            images.append(rgba.reshape((h, w, 4)))
    return images


card, = read_panel("Z001_0004")
assert card.shape == (256, 512, 4)
np.testing.assert_allclose(card[175, 130, :3], np.array([255, 100, 70]) / 255, atol=0.005)
np.testing.assert_allclose(card[63, [294, 350, 406, 463], 0], np.array([32, 96, 160, 224]) / 255, atol=0.005)

slots, = read_panel("Z001_0005")
assert slots.shape == (256, 256, 4)
open_row = slots[:, 128, 3] < 0.5
assert np.count_nonzero(np.diff(open_row)) == 6
assert np.all(open_row[[64, 128, 192]]) and not open_row[0] and not open_row[-1]

# First cell has a physical dome. Its neighbors simulate the same slope in
# tangent space. A flipped green channel would invert their vertical response.
normal, pbr = sorted(read_panel("Z001_0006"), key=lambda a: -a[0, 0, 2])
assert normal.shape == pbr.shape == (128, 512, 4)
np.testing.assert_allclose(normal[88, 64, :3], (0.5, 0.5, 1), atol=0.005)
for x in (192, 320, 448):
    assert normal[88, x, 1] > 0.7 and normal[39, x, 1] < 0.3
    assert normal[64, x + 24, 0] > 0.7 and normal[64, x - 25, 0] < 0.3
centers = [64, 192, 320, 448]
np.testing.assert_allclose(pbr[64, centers, 1], (0.27, 0.27, 0.92, 0.27), atol=0.005)
np.testing.assert_allclose(pbr[64, centers, 2], (0, 0, 0, 1), atol=0.005)
print("Calibration verified", bpy.app.version_string)
