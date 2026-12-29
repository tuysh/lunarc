"""Split a static scene by collection without moving the shared origin."""

from math import isfinite
from pathlib import Path

import bpy

import audit
import map_channels
import map_geometry
import map_material
import map_place


def layers(layer):
    if not layer.exclude and layer.is_visible and not layer.collection.hide_render:
        yield layer
        for child in layer.children:
            yield from layers(child)


def visible_in(branches):
    return {obj for layer in branches for obj in layer.collection.objects
            if obj.visible_get() and not obj.hide_render}


def groups(collection):
    root = bpy.context.view_layer.layer_collection
    if collection:
        group = next((g for g in layers(root) if g.collection.name == collection), None)
        if group is None:
            raise ValueError(f"Falta la colección visible {collection!r} en la vista activa.")
        root = group
    candidates = [(collection or "Escena", visible_in([root]))]
    for branch in sorted(root.children, key=lambda g: g.collection.name):
        candidates.append((branch.collection.name, visible_in(layers(branch))))
    selected = []
    visible = set()
    seen = {}
    for name, entries in candidates:
        visible.update(entries)
        objects, helpers = [], []
        for obj in sorted(entries, key=lambda item: item.name):
            if obj.type == "MESH":
                objects.append(obj)
            elif obj.type == "EMPTY" and obj.name.startswith(("COL_", "SPAWN_")):
                helpers.append(obj)
            else:
                continue
            if obj in seen:
                raise ValueError(f"{obj.name!r} pertenece a dos zonas, {seen[obj]!r} y {name!r}. "
                                 "Pon cada pieza en una sola zona en la copia.")
            seen[obj] = name
        if objects or helpers:
            selected.append((name, objects, helpers))
    if not any(objects for _, objects, _ in selected):
        raise ValueError("No hay mallas visibles en la selección del mapa.")
    return selected, visible


def extent(items):
    low = [min(item["bounds"]["min"][i] for item in items) for i in range(3)]
    high = [max(item["bounds"]["max"][i] for item in items) for i in range(3)]
    return {"min": low, "max": high, "size": [b - a for a, b in zip(low, high)]}


def record(zone_id, number, obj, stats, factor):
    spec = map_place.bounds(stats["bounds"], factor)
    spec.update(id=f"{zone_id}_{number:04d}", name=obj.name, color=map_place.color(obj),
                triangles=stats["triangles"], pivot=map_place.position(stats["pivot"], factor))
    return spec


def plan(grouped, report, factor, zones_only):
    records = {mesh["name"]: mesh for mesh in report["meshes"]}
    separate = zones_only or sum(bool(objects) for _, objects, _ in grouped) > 1
    zones = []
    for index, (name, objects, helpers) in enumerate(grouped, 1):
        zone_id = f"Z{index:03d}"
        parts = [record(zone_id, n, o, records[o.name], factor) for n, o in enumerate(objects, 1)]
        for obj, part in zip(objects, parts):
            if max(part["size"]) > 2048:
                report["issues"].append(audit.issue(
                    "MAP_PART_SIZE", "Divide esta pieza o revisa la escala. La maqueta admite hasta 2048 studs por eje.",
                    obj.name, error=True))
        stamps = [map_place.marker(o, factor) for o in helpers]
        filename = f"zonas/{zone_id}.glb" if separate else "Mapa.glb"
        zones.append({
            "id": zone_id, "name": name, "file": filename if objects else None,
            "meshCount": len(parts), "triangles": sum(m["triangles"] for m in parts),
            "meshes": parts, "markers": stamps,
            "studs": map_place.bounds(extent([records[o.name] for o in objects]), factor) if objects else None,
        })
    return zones


def bake(objects, specs, meters, materials, appearance, geometry):
    """Make unparented, axis-aligned copies of evaluated meshes in a temporary collection."""
    graph = bpy.context.evaluated_depsgraph_get()
    baked = []
    for obj, part in zip(objects, specs):
        evaluated = obj.evaluated_get(graph)
        mesh = bpy.data.meshes.new_from_object(evaluated, preserve_all_data_layers=True, depsgraph=graph)
        for i, slot in enumerate(evaluated.material_slots):
            if i < len(mesh.materials) and slot.link == "OBJECT":
                mesh.materials[i] = slot.material
        matrix = evaluated.matrix_world.copy()
        surface = materials[obj.name]
        before = map_geometry.capture_mesh(mesh, matrix, meters, uv=not surface["reasons"])
        if surface["reasons"]:
            import map_bake
            surface["baked"] = map_bake.flatten(mesh, evaluated, part["id"], appearance["resolution"])
            appearance["baked"] += 1
            atlas = map_geometry.capture_mesh(mesh, matrix, meters)
            map_geometry.compare(before, atlas)
            before = atlas
            graph = bpy.context.evaluated_depsgraph_get()
        geometry[part["id"]] = before
        name = f"{part['id']} {obj.name}"
        frozen = map_geometry.transform(mesh, matrix, meters, name)
        bpy.data.meshes.remove(mesh)
        copy = bpy.data.objects.new(name, frozen)
        copy.location = matrix.translation * meters
        baked.append(copy)
    return baked


def verify(path, expected, load, report, limit, geometry):
    load(path)
    objects, visible = audit.select(None)
    returned = audit.inspect(objects, visible, limit)
    issues = audit.compare(expected, returned)
    graph = bpy.context.evaluated_depsgraph_get()
    stats = {"corners": 0, "uvCorners": 0, "maxPositionErrorMeters": 0, "maxNormalAngle": 0, "maxUVError": 0}
    for obj in objects:
        key = obj.name.partition(" ")[0]
        if key not in geometry:
            issues.append(audit.issue("MAP_ID", "Se perdió el identificador de una malla.", obj.name, error=True))
            continue
        try:
            delta = map_geometry.compare(geometry[key], map_geometry.capture(obj, graph))
            stats["corners"] += delta["corners"]
            if delta["maxUVError"] is not None:
                stats["uvCorners"] += delta["corners"]
            for metric in ("maxPositionErrorMeters", "maxNormalAngle", "maxUVError"):
                stats[metric] = max(stats[metric], delta[metric] or 0)
        except map_geometry.Difference as error:
            issues.append(audit.issue(error.code, str(error), obj.name, error=True))
    parts = {m["name"].partition(" ")[0]: m for m in returned["meshes"]}
    for original in expected["meshes"]:
        key = original["name"].partition(" ")[0]
        part = parts.get(key)
        if not part or any(abs(a - b) > 0.001 + 0.00001 * abs(a) for side in ("min", "max")
                           for a, b in zip(original["bounds"][side], part["bounds"][side])):
            issues.append(audit.issue("MAP_POSITION", "La posición de la malla cambió al reimportar.",
                                      original["name"], error=True))
    for issue in issues + returned["issues"]:
        report["issues"].append(dict(issue, stage=path.name))
    return dict({k: returned[k] for k in ("meshCount", "triangles", "bounds")}, geometry=stats)


def generate(job, report, grouped, meters, export, load):
    directory = Path(job["output"])
    directory.mkdir()
    bpy.context.view_layer.update()
    if job.get("compare"):
        import map_compare
        originals = [obj for _, objects, _ in grouped for obj in objects]
        frames = map_compare.reference(directory.parent, originals, meters)
    all_objects = []
    batches = []
    materials = {mesh["name"]: mesh["appearance"] for mesh in report["meshes"]}
    geometry = {}
    for zone, (_, objects, _) in zip(report["zones"], grouped):
        if objects:
            copies = bake(objects, zone["meshes"], meters, materials, report["appearance"], geometry)
            batches.append((zone, copies))
            all_objects.extend(copies)
    scene = bpy.context.scene
    collection = bpy.data.collections.new("Lunarc GLB")
    scene.collection.children.link(collection)
    for obj in all_objects:
        collection.objects.link(obj)
    # Coordinates in the GLB are already meters. Never scale the same coordinates twice.
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1
    bpy.context.view_layer.update()
    limit = report["maxTriangles"]
    outputs = []
    if not job.get("zonesOnly") and len(batches) > 1:
        batches.append((report, all_objects))
    for target, copies in batches:
        path = directory / target["file"]
        path.parent.mkdir(exist_ok=True)
        expected = audit.inspect(copies, copies, limit)
        if expected["triangles"] != target["triangles"]:
            raise ValueError(f"Las copias de {path.name} no conservan la geometría. Revisa los modificadores.")
        actual = map_place.bounds(expected["bounds"], 1 / 0.28)
        if any(abs(a - b) > 0.005 + 0.00001 * abs(a) for side in ("center", "size")
               for a, b in zip(actual[side], target["studs"][side])):
            raise ValueError(f"Cambió la escala o la posición de {path.name} al evaluar los modificadores.")
        export(copies, path)
        target["channels"] = map_channels.verify(path, copies, report)
        target["bytesGLB"] = path.stat().st_size
        if target["bytesGLB"] > 20_000_000:
            report["issues"].append(audit.issue("UPLOAD_SIZE", "Supera 20 MB para Open Cloud. "
                                                "Considera dividir la colección o usar --zones-only.", path.name))
        outputs.append((target, path, expected))

    # Opening a GLB replaces the active scene. From this point on, use only plain data.
    for target, path, expected in outputs:
        target["reimport"] = verify(path, expected, load, report, limit, geometry)
    if len(batches) == 1 and not job.get("zonesOnly"):
        report["reimport"] = batches[0][0]["reimport"]
        report["channels"] = batches[0][0]["channels"]
    if not audit.blocked(report, job.get("strict")):
        if job.get("compare"):
            report["visual"] = map_compare.compare(directory, frames, job.get("zonesOnly"))
        map_place.write(directory, report["zones"])


def run(job, export, load):
    grouped, visible = groups(job.get("collection"))
    items = [o for _, objects, _ in grouped for o in objects]
    report = audit.inspect(items, visible, job.get("maxTriangles", 20000), exporting=True)
    map_material.plan(items, report, job.get("bake"))
    units = bpy.context.scene.unit_settings
    meters = units.scale_length if units.system != "NONE" else 1
    factor = job.get("studsPerUnit")
    if factor is None:
        factor = meters / 0.28
    else:
        meters = factor * 0.28
    if not isfinite(factor) or not 0 < factor <= 1_000_000:
        raise ValueError("Usa un número finito y positivo de studs por unidad, hasta 1000000.")
    zones_only = job.get("zonesOnly", False)
    dry_run = job.get("dryRun", False)
    zones = plan(grouped, report, factor, zones_only)
    stamps = [m for z in zones for m in z["markers"]]
    report.update(schemaVersion=1, zones=zones, studsPerUnit=factor, metersPerUnit=meters, scaleUnit="Meter",
                  axes=["X", "Z", "-Y"], studs=map_place.bounds(report["bounds"], factor),
                  file=None if zones_only else "Mapa.glb", zonesOnly=zones_only, dryRun=dry_run,
                  collisions=sum(m["class"] == "Part" for m in stamps),
                  spawns=sum(m["class"] == "SpawnLocation" for m in stamps))
    if not dry_run and not audit.blocked(report, job.get("strict")):
        generate(job, report, grouped, meters, export, load)
    report["ok"] = not audit.blocked(report, job.get("strict"))
    return report
