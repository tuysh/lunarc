"""Compare oriented triangle corners, not just bounding boxes and totals.

Records contain positions in meters, world-space unit normals and optional UVs.
Index buffers need not match: glTF splits vertices at seams and hard edges.
"""

import bpy
import numpy as np
from mathutils.kdtree import KDTree


class Difference(ValueError):
    def __init__(self, code, message):
        super().__init__(message)
        self.code = code


def columns(items, key, length, dtype=np.float32):
    flat = np.empty(len(items) * length, dtype=dtype)
    items.foreach_get(key, flat)
    return flat.reshape((-1, length))


def corner_normals(mesh):
    # 4.0 exposes corner_normals before populating it. From 4.1 on
    # calculation is automatic and calc_normals_split no longer exists.
    if hasattr(mesh, "calc_normals_split"):
        mesh.calc_normals_split()
    if len(mesh.corner_normals) != len(mesh.loops):
        raise Difference("MAP_NORMALS", "Faltan normales en las esquinas de la malla.")
    return columns(mesh.corner_normals, "vector", 3)


def triangle_normals(mesh, loops, linear):
    """Match the normals Cycles uses when a flat polygon bends.

    A single corner of a non-planar n-gon can belong to triangles with
    different normals. Blender's corner array has only the polygon average
    there. Keep the artist's split normals on smooth faces.
    """
    values = corner_normals(mesh)[loops]
    if len(mesh.loop_triangles) != len(mesh.polygons):
        flat = ~columns(mesh.polygons, "use_smooth", 1, np.bool_)[:, 0]
        flat &= columns(mesh.polygons, "loop_total", 1, np.int32)[:, 0] > 3
        if flat.any():
            selected = flat[columns(mesh.loop_triangles, "polygon_index", 1, np.int32)[:, 0]]
            normals = columns(mesh.loop_triangles, "normal", 3)
            selected &= np.any(normals, axis=1)
            values[selected] = normals[selected, None, :]
    world = values @ np.linalg.inv(linear)
    world /= np.maximum(np.linalg.norm(world, axis=2, keepdims=True), 1e-15)
    return world


def capture_mesh(mesh, matrix, meters=1.0, *, uv=True):
    mesh.calc_loop_triangles()
    frame = np.asarray(matrix, dtype=np.float64)
    linear = frame[:3, :3]
    vertices = columns(mesh.vertices, "co", 3)
    loops = columns(mesh.loop_triangles, "loops", 3, np.int32)
    if np.linalg.det(linear) < 0:
        loops = loops[:, (0, 2, 1)]
    indices = columns(mesh.loops, "vertex_index", 1, np.int32)[:, 0]
    positions = (vertices @ linear.T + frame[:3, 3]) * meters
    normals = triangle_normals(mesh, loops, linear)
    uvs = columns(mesh.uv_layers.active.data, "uv", 2)[loops] if uv and mesh.uv_layers else None
    return positions[indices[loops]], normals.astype(np.float32), uvs


def capture(obj, graph, meters=1.0, *, uv=True):
    evaluated = obj.evaluated_get(graph)
    mesh = evaluated.to_mesh(preserve_all_data_layers=True, depsgraph=graph)
    try:
        return capture_mesh(mesh, evaluated.matrix_world, meters, uv=uv)
    finally:
        evaluated.to_mesh_clear()


def ordered(before, after, eps):
    """Match the same oriented faces under reordering or cyclic permutations."""
    source = before[0]
    actual = after[0]
    if source.shape != actual.shape:
        raise Difference("MAP_TRIANGLES", "Cambió el número de triángulos de la pieza.")
    if not len(source):
        raise Difference("MAP_TRIANGLES", "La pieza no tiene caras para comparar.")
    if np.max(np.abs(source - actual)) <= eps:
        return after
    # Loop order is usually stable. When a writer groups primitives differently,
    # match spatially and require a one-to-one assignment of triangle corners.
    tree = KDTree(len(actual))
    for i, center in enumerate(actual.mean(axis=1)):
        tree.insert(center, i)
    tree.balance()
    taken = set()
    order = np.empty((len(source), 3), dtype=np.int64)
    indices = np.arange(3)
    for i, center in enumerate(source.mean(axis=1)):
        best, reverse = None, False
        for _, j, _ in tree.find_range(center, eps * 2):
            if j in taken:
                continue
            for first in range(3):
                corners = (indices + first) % 3
                if np.max(np.abs(source[i] - actual[j, corners])) > eps:
                    if np.max(np.abs(source[i] - actual[j, (first - indices) % 3])) <= eps:
                        reverse = True
                    continue
                score = np.max(np.abs(before[1][i] - after[1][j, corners]))
                if before[2] is not None and after[2] is not None:
                    score += np.max(np.abs(before[2][i] - after[2][j, corners]))
                if best is None or score < best[0]:
                    best = score, j, corners
        if best is None:
            if reverse:
                raise Difference("MAP_WINDING", "Se invirtió la orientación de una cara. Revisa las escalas negativas.")
            raise Difference("MAP_SHAPE", "Cambió una cara o la triangulación. Revisa los modificadores y los polígonos no planos.")
        _, j, corners = best
        taken.add(j)
        order[i] = j * 3 + corners
    return tuple(a.reshape(-1, a.shape[-1])[order] if a is not None else None for a in after)


def compare(before, after):
    positions, normals, uv = before
    tolerance = max(0.000005, np.max(np.abs(positions)) * 0.0000005)
    actual, returned, other_uv = ordered(before, after, tolerance)
    if not all(np.all(np.isfinite(a)) for a in (positions, normals, actual, returned)):
        raise Difference("MAP_SHAPE", "Hay coordenadas o normales no finitas.")
    normal_delta = np.linalg.norm(normals - returned, axis=2)
    max_angle = float(np.degrees(2 * np.arcsin(min(1.0, float(np.max(normal_delta)) / 2))))
    if max_angle > 0.5:
        raise Difference("MAP_NORMALS", f"Cambió el sombreado. Diferencia máxima en las normales de {max_angle:.2f}°.")
    uv_error = None
    if uv is not None:
        if other_uv is None or not np.all(np.isfinite(other_uv)):
            raise Difference("MAP_UV", "Se perdió el mapa UV o hay valores no válidos.")
        uv_error = float(np.max(np.abs(uv - other_uv)))
        if not uv_error <= 0.00002:
            raise Difference("MAP_UV", f"Cambió la UV de una esquina en {uv_error:.6g}. Revisa el canal de textura.")
    return {"corners": len(positions) * 3, "maxPositionErrorMeters": float(np.max(np.abs(positions - actual))),
            "maxNormalAngle": max_angle, "maxUVError": uv_error}


def keep_normal_seams(mesh, triangles, normals):
    """Keep small but intentional splits that Blender can otherwise average.

    A loop runs from its vertex to the next corner of the face. Compare the
    normals at both ends of an edge, ordered by vertex index, even when more
    than two faces share that edge. A triangulated smooth surface stays smooth.
    """
    edges = columns(mesh.loops, "edge_index", 1, np.int32)[:, 0]
    flip = (triangles > np.roll(triangles, -1, axis=1)).reshape(-1)
    ends = np.stack((normals, np.roll(normals, -1, axis=1)), axis=2).reshape((-1, 2, 3))
    ends[flip] = ends[flip, ::-1]
    reference = np.empty(len(mesh.edges), dtype=np.int32)
    reference[edges] = np.arange(len(edges))
    split = np.max(np.abs(ends - ends[reference[edges]]), axis=(1, 2)) > 1e-5
    sharp = np.zeros(len(mesh.edges), dtype=np.bool_)
    sharp[edges[split]] = True
    mesh.edges.foreach_set("use_edge_sharp", sharp)


def transform(mesh, matrix, meters, name):
    """Freeze the evaluated triangulation before applying non-uniform scale.

    Blender recalculates smooth normals on transformed polygons and can choose
    another diagonal for a skewed quad. Write the original corners explicitly,
    including the inverse-transpose transformation of split normals.
    """
    linear = np.asarray(matrix, dtype=np.float64)[:3, :3]
    mesh.calc_loop_triangles()
    loops = columns(mesh.loop_triangles, "loops", 3, np.int32)
    if np.linalg.det(linear) < 0:
        loops = loops[:, (0, 2, 1)]
    indices = columns(mesh.loops, "vertex_index", 1, np.int32)[:, 0]
    positions = columns(mesh.vertices, "co", 3) @ linear.T * meters
    result = bpy.data.meshes.new(name)
    result.from_pydata(positions.tolist(), [], indices[loops].tolist())
    # The preflight or the atlas guarantees a single material, even when the
    # artist has unused slots ahead of the one that actually colors the faces.
    slot = mesh.polygons[0].material_index
    if slot < len(mesh.materials) and mesh.materials[slot]:
        result.materials.append(mesh.materials[slot])
    for layer in mesh.uv_layers:
        created = result.uv_layers.new(name=layer.name, do_init=False)
        created.data.foreach_set("uv", columns(layer.data, "uv", 2)[loops].flatten())
    for attr in mesh.color_attributes:
        colors = columns(attr.data, "color", 4)
        if attr.domain == "CORNER":
            colors = colors[loops]
        created = result.color_attributes.new(name=attr.name, type=attr.data_type, domain=attr.domain)
        created.data.foreach_set("color", colors.flatten())
    if mesh.color_attributes:
        result.color_attributes.active_color_index = mesh.color_attributes.active_color_index
        result.color_attributes.render_color_index = mesh.color_attributes.render_color_index

    corners = triangle_normals(mesh, loops, linear)
    result.polygons.foreach_set("use_smooth", np.ones(len(result.polygons), dtype=np.bool_))
    if hasattr(result, "use_auto_smooth"):
        result.use_auto_smooth = True
    keep_normal_seams(result, indices[loops], corners)
    result.normals_split_custom_set(corners.reshape((-1, 3)).tolist())
    result.update()
    return result
