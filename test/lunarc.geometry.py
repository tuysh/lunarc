"""Deliberately change one corner without changing totals or the bounding box."""
import sys
import tempfile
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(sys.argv[-1]).resolve()))
import map_geometry as geom
import map_compare
import studio_light
import driver

# Check the serialized bytes, including the tail Blender leaves in fixed
# buffers when a shorter directory replaces a longer one.
folders = [sp.params for screen in bpy.data.screens for area in screen.areas for sp in area.spaces
           if sp.type == "FILE_BROWSER" and sp.params is not None]
if folders:
    for p in folders:
        p.directory = b"/home/BROWSER_PRIVATE_123/Folder and spaces/"
    driver.prepare_template()
    assert all(p.directory == b"//" for p in folders)
    with tempfile.TemporaryDirectory() as folder:
        saved = Path(folder) / "template.blend"
        bpy.ops.wm.save_as_mainfile(filepath=str(saved), copy=True, compress=False)
        assert b"BROWSER_PRIVATE_123" not in saved.read_bytes()

# Blender local +Y is camera up. Global +Y becomes -Z in Studio. The optical
# target keeps the camera's lateral offset, even for an asymmetric bounding box.
camera = map_compare.studio_camera({
    "camera": [0.28, -0.56, 2.8], "rotation": [0, 0, 0], "center": [0, 0, 0.84], "scale": 2.24,
})
assert np.allclose(camera["cframe"], [1, 10, 2, 1, 0, 0, 0, 0, 1, 0, -1, 0])
assert np.allclose(camera["focus"], [1, 3, 2])
assert abs(camera["span"] - 8) < 1e-6
assert map_compare.camera_command({**camera, "span": 1e6}) is None
assert map_compare.camera_command({**camera, "focus": [0, 0, float("nan")]}) is None

# Blender 4.0 has the API, but the array starts empty on a fresh mesh.
cube = bpy.context.object
corners = geom.corner_normals(cube.data)
assert corners.shape == (len(cube.data.loops), 3)
assert np.allclose(np.linalg.norm(corners, axis=1), 1.0)

# The deck of a small boat. Blender blends the two flat faces when their
# normals are very close, shifting one corner by 0.57 degrees in 4.3.2.
# This slightly twisted quad also has a crease across its diagonal.
deck = bpy.data.meshes.new("Borde de cubierta")
deck.from_pydata([
    (-1.0492, -.8080, 1.0904), (-1.0478, -.8281, 1.0915),
    (-1.0364, -.8153, 1.1000), (-.9447, -1.5779, 1.1575), (-.9311, -1.5810, 1.1679)
], [], [(0, 1, 2), (1, 3, 4, 2)])
for smooth in (False, True):
    for face in deck.polygons:
        face.use_smooth = smooth
    deck.update()
    before = geom.capture_mesh(deck, Matrix.Identity(4))
    frozen = geom.transform(deck, Matrix.Identity(4), 1, "Borde")
    stats = geom.compare(before, geom.capture_mesh(frozen, Matrix.Identity(4)))
    assert stats["maxNormalAngle"] < .1, stats
    seams = {tuple(sorted(edge.vertices)) for edge in frozen.edges if edge.use_edge_sharp}
    diagonal = set(deck.loop_triangles[1].vertices) & set(deck.loop_triangles[2].vertices)
    assert seams == (set() if smooth else {(1, 2), tuple(sorted(diagonal))}), seams
    bpy.data.meshes.remove(frozen)
bpy.data.meshes.remove(deck)

# A flat-shaded sail bent across its diagonal reflects different light on
# each triangle. Check against geometric normals computed from the *world*
# positions, independently of the corner array and of the exporter.
sail = bpy.data.meshes.new("Vela")
sail.from_pydata([(0, 0, 0), (1, 0, 0), (1, 1, .72), (0, 1, 0),
                  (2, 0, 0), (3, 0, 0), (3, 1, 0), (2, 1, 0)],
                 [], [(0, 1, 2, 3), (4, 5, 6, 7)])
if hasattr(sail, "use_auto_smooth"):
    sail.use_auto_smooth = True
for smooth in (False, True):
    sail.polygons[0].use_smooth = smooth
    if smooth:
        sail.normals_split_custom_set([(0, .6, .8)] * 4 + [(0, 0, 0)] * 4)
    sail.update()
    for sign in (1, -1):
        matrix = Matrix.Diagonal((sign * 1.8, .7, 1.3, 1))
        original = geom.capture_mesh(sail, matrix)
        points, normals, _ = original
        expected = np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0])
        if smooth:
            expected[:2] = [0, .6 / .7, .8 / 1.3]
        expected /= np.linalg.norm(expected, axis=1, keepdims=True)
        assert np.allclose(normals, expected[:, None, :], atol=.001), (smooth, normals, expected)
        frozen = geom.transform(sail, matrix, 1, "Triángulos")
        geom.compare(original, geom.capture_mesh(frozen, Matrix.Identity(4)))
        assert sum(e.use_edge_sharp for e in frozen.edges) == (0 if smooth else 1)
        bpy.data.meshes.remove(frozen)
bpy.data.meshes.remove(sail)

# A rotated child under nonuniform scale contains shear. A fresh standalone
# object's rotation and scale cannot represent its evaluated matrix.
parent = bpy.data.objects.new("Escala", None)
origin = bpy.data.objects.new("Origen", None)
copy = bpy.data.objects.new("Copia", cube.data)
for item in [parent, origin, copy]:
    bpy.context.scene.collection.objects.link(item)
cube.parent = parent
cube.location = (0.3, -1, 2.1)
cube.rotation_euler = (0.41, 0.2, 0.61)
cube.color = (0.8, 0.025, 0.05, 1)
cube.pass_index = 17
for scale in (2.8, -2.8):
    parent.scale = (scale, 0.5, 1.2)
    bpy.context.view_layer.update()
    evaluated = cube.evaluated_get(bpy.context.evaluated_depsgraph_get())
    expected = evaluated.matrix_world.copy()
    studio_light.place_copy(copy, evaluated, origin)
    bpy.context.view_layer.update()
    assert np.allclose(copy.matrix_world, expected, atol=1e-6), (copy.matrix_world, expected)
    assert np.allclose(copy.color, cube.color) and copy.pass_index == 17

# The window covers every possible offset, not just multiples of its size.
side, width = map_compare.SIZE, map_compare.WINDOW
delta = np.zeros((side, side, 4), dtype=np.float32)
assert map_compare.detail(delta.reshape(-1, 4))["error"] == 0
for x, y, channel in [(0, 0, 3), (125, 27, 0), (side-width, side-width, 3)]:
    delta.fill(0)
    delta[::-1][y:y+width, x:x+width, channel] = 0.75
    loc = map_compare.detail(delta.reshape(-1, 4))
    assert loc == {"x": x, "y": y, "size": width, "error": 0.75 if channel == 3 else 0.25}, loc

positions = np.array([[[0, 0, 0], [2, 0, 0], [1, 1, 0]], [[0, 2, 0], [1, 1, 0], [2, 2, 0]]], dtype=float)
normals = np.tile([0.0, 0.0, 1.0], (2, 3, 1))
uv = positions[:, :, :2] / 2
source = (positions, normals, uv)

# Seam duplication, cyclic changes and exporter reordering are harmless.
ordered = tuple(np.roll(a[::-1], 1, axis=1) for a in source)
assert geom.compare(source, ordered)["corners"] == 6


def check(code, change):
    copy = tuple(a.copy() for a in source)
    change(*copy)
    try:
        geom.compare(source, copy)
    except geom.Difference as diff:
        assert diff.code == code, diff
        return
    raise AssertionError("Undetected " + code)


def warp(points, normals, uv):
    points[0, 2, 0] = 1.3


def flip(points, normals, uv):
    points[0] = points[0, ::-1]


def shade(points, normals, uv):
    normals[0, 0, 2] = -1


def move_uv(points, normals, uv):
    uv[0, 1] = [0.2, 0.9]


check("MAP_SHAPE", warp)
check("MAP_WINDING", flip)
check("MAP_NORMALS", shade)
check("MAP_UV", move_uv)
print("Tested face shape, winding, shading and UV coordinates")
