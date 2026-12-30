"""Inspect evaluated scene meshes, including the geometry produced by modifiers."""

from collections import Counter
from math import isfinite
from pathlib import Path

import bpy


def select(collection):
    scene = bpy.context.scene
    candidates = scene.objects
    if collection:
        group = bpy.data.collections.get(collection)
        if not group or group not in scene.collection.children_recursive:
            raise ValueError(f"No hay una colección {collection!r} en la escena activa.")
        candidates = group.all_objects
    visible = [item for item in candidates if item.visible_get() and not item.hide_render]
    meshes = sorted((item for item in visible if item.type == "MESH"), key=lambda obj: obj.name)
    if not meshes:
        raise ValueError("No hay mallas visibles. Revisa la escena, la colección y los objetos ocultos.")
    return meshes, visible


def issue(code, message, name=None, *, error=False):
    return {
        "code": code, "message": message, "object": name,
        "severity": "error" if error else "warning",
    }


def textures(material, seen):
    if not material or not material.node_tree:
        return set()
    result = set()
    tree = material.node_tree
    if tree in seen:
        return result
    seen.add(tree)
    for node in tree.nodes:
        if node.type == "GROUP" and node.node_tree:
            result.update(textures(node, seen))
        elif node.type == "TEX_IMAGE" and node.image:
            result.add(node.image)
    return result


def missing(image):
    if image.packed_file or image.source in {"GENERATED", "VIEWER"}:
        return False
    return not Path(bpy.path.abspath(image.filepath_from_user(), library=image.library)).is_file()


def geometry(mesh, matrix, name, limit, issues):
    points = [matrix @ vertex.co for vertex in mesh.vertices]
    if not points or any(not isfinite(coord) for point in points for coord in point):
        raise ValueError(f"Vértices vacíos o coordenadas no válidas en {name!r}.")
    low = [min(point[i] for point in points) for i in range(3)]
    high = [max(point[i] for point in points) for i in range(3)]
    mesh.calc_loop_triangles()
    count = len(mesh.loop_triangles)
    if count == 0:
        issues.append(issue("EMPTY_MESH", "La malla no contiene caras.", name, error=True))
    elif count > limit:
        issues.append(issue("TRIANGLE_LIMIT", f"{count} triángulos superan el límite de {limit} por malla.",
                            name, error=True))
    # FBX and GLB split vertices on UV seams and hard edges. Compare positions
    # instead of indices to avoid reporting an open border along each seam.
    keys = [tuple(round(c, 6) for c in point) for point in points]
    edges = Counter()
    for polygon in mesh.polygons:
        for i, j in polygon.edge_keys:
            a, b = keys[i], keys[j]
            edges[(a, b) if a < b else (b, a)] += 1
    boundary = sum(n == 1 for n in edges.values())
    if boundary:
        issues.append(issue("OPEN_EDGES", f"{boundary} bordes abiertos. Revisa la continuidad de la superficie.", name))
    flat = sum(triangle.area <= 1e-12 for triangle in mesh.loop_triangles)
    if flat:
        issues.append(issue("DEGENERATE", f"Hay {flat} triángulos sin área. Revisa las caras y los vértices.", name))
    return low, high, count


def scan(obj, graph, limit, issues):
    evaluated = obj.evaluated_get(graph)
    matrix = evaluated.matrix_world
    mesh = evaluated.to_mesh(preserve_all_data_layers=True, depsgraph=graph)
    if mesh is None:
        raise ValueError(f"No se pudo evaluar {obj.name!r}.")
    try:
        low, high, count = geometry(mesh, matrix, obj.name, limit, issues)
        if not mesh.uv_layers:
            issues.append(issue("NO_UV", "Falta el mapa UV. Despliega la malla antes de añadir texturas.", obj.name))
        used = {face.material_index for face in mesh.polygons}
        materials = [slot.material for i, slot in enumerate(evaluated.material_slots) if i in used and slot.material]
        if len(materials) > 1:
            issues.append(issue("MATERIALS", "Usa un material por malla o comprueba cómo divide las caras el importador.",
                                obj.name))
        images = {image for material in materials for image in textures(material, set())}
        for image in sorted(images, key=lambda item: item.name):
            if missing(image):
                issues.append(issue("MISSING_TEXTURE", f"Falta la textura {image.name!r}. Vincúlala o empaquétala.",
                                    obj.name, error=True))
        determinant = matrix.to_3x3().determinant()
        if abs(determinant) <= 1e-15:
            issues.append(issue("ZERO_SCALE", "La transformación aplasta algún eje.", obj.name, error=True))
        elif determinant < 0:
            issues.append(issue("MIRRORED", "La escala invierte las normales. Revisa la orientación.", obj.name))
        elif any(abs(abs(v) - 1) > 0.0001 for v in matrix.to_scale()):
            issues.append(issue("SCALE", "Hay una escala pendiente. Revisa las medidas y el rig antes de aplicarla.",
                                obj.name))
        return {
            "name": obj.name, "vertices": len(mesh.vertices), "triangles": count,
            "materials": len(materials), "uvSets": len(mesh.uv_layers), "textures": len(images),
            "bounds": {"min": low, "max": high}, "pivot": list(matrix.translation),
        }
    finally:
        evaluated.to_mesh_clear()


def animated(obj):
    animation = obj.animation_data
    if animation and (animation.action or animation.nla_tracks or animation.drivers):
        return True
    if obj.type == "MESH" and (obj.find_armature() or obj.data.shape_keys):
        return True
    return bool(obj.parent and animated(obj.parent))


def inspect(objects, visible, limit, exporting=False, *, snapshot=False):
    graph = bpy.context.evaluated_depsgraph_get()
    issues = []
    records = [scan(obj, graph, limit, issues) for obj in objects]
    low = [min(item["bounds"]["min"][i] for item in records) for i in range(3)]
    high = [max(item["bounds"]["max"][i] for item in records) for i in range(3)]
    rigs = [obj for obj in visible if obj.type == "ARMATURE"]
    if snapshot:
        if rigs or any(obj.type == "MESH" and (obj.find_armature() or obj.data.shape_keys)
                       for obj in objects):
            issues.append(issue("RIGGED", "Solo se conserva la pose evaluada del fotograma. "
                                "El esqueleto, los pesos y las formas clave no se transfieren al mapa."))
    elif rigs or any(animated(obj) for obj in objects):
        issues.append(issue("RIGGED", "Se detectó un rig, animación o formas clave. Para un rig de Blender "
                            "prueba model motion --list. Para formas clave revisa la exportación en Blender.",
                            error=exporting))
    if any(o.type in {"CURVE", "CURVES", "FONT", "SURFACE", "META", "VOLUME"} or o.is_instancer for o in visible):
        issues.append(issue("NON_MESH", "Hay curvas, instancias u otros objetos sin convertir. Solo se procesan mallas.",
                            error=exporting))
    return {
        "meshes": records,
        "meshCount": len(records),
        "triangles": sum(item["triangles"] for item in records),
        "maxTriangles": limit,
        "armatures": len(rigs),
        "bounds": {"min": low, "max": high, "size": [high[i] - low[i] for i in range(3)]},
        "issues": issues,
    }


def blocked(report, strict):
    return any(item["severity"] == "error" or strict for item in report["issues"])


def compare(source, exported):
    """Compare the returned file with the entire selection, across exporter splits."""
    issues = []
    if source["triangles"] != exported["triangles"]:
        issues.append(issue("ROUNDTRIP_TRIANGLES", "Cambió el total de triángulos al reimportar.", error=True))
    if source["meshCount"] != exported["meshCount"]:
        issues.append(issue("ROUNDTRIP_MESHES", "El exportador dividió o agrupó mallas. Revisa la separación por material."))
    span = max(source["bounds"]["size"])
    tolerance = max(0.00001, span * 0.0001)
    for side in ("min", "max"):
        before, after = source["bounds"][side], exported["bounds"][side]
        if any(abs(a - b) > tolerance for a, b in zip(before, after)):
            issues.append(issue("ROUNDTRIP_BOUNDS", "Cambió el tamaño, la orientación o la posición al reimportar.",
                                error=True))
            break
    if any(item["textures"] for item in source["meshes"]) and not any(
        item["textures"] for item in exported["meshes"]
    ):
        issues.append(issue("ROUNDTRIP_TEXTURES", "No se encontraron texturas al reimportar.", error=True))
    return issues
