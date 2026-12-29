"""Deliberately change one corner without changing totals or the bounding box."""
import sys
from pathlib import Path

import bpy
import numpy as np

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(sys.argv[-1]).resolve()))
import map_geometry as geom

# Blender 4.0 has the API, but the array starts empty on a fresh mesh.
cube = bpy.context.object
corners = geom.corner_normals(cube.data)
assert corners.shape == (len(cube.data.loops), 3)
assert np.allclose(np.linalg.norm(corners, axis=1), 1.0)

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
