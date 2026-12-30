"""Choose a Blender timeline state before looking up layer collections."""

import bpy

import audit

CONVERTIBLE = {"CURVE", "FONT", "SURFACE"}


def catalog():
    scenes = []
    for scene in sorted(bpy.data.scenes, key=lambda s: s.name):
        scenes.append({
            "name": scene.name, "active": scene == bpy.context.scene,
            "frame": scene.frame_current, "start": scene.frame_start, "end": scene.frame_end,
            "objects": len(scene.objects),
            "markers": [{"name": m.name, "frame": m.frame}
                        for m in sorted(scene.timeline_markers, key=lambda m: (m.frame, m.name))],
        })
    return {"ok": True, "schemaVersion": 1, "scenes": scenes}


def activate(job):
    if (name := job.get("scene")) is not None:
        matches = [s for s in bpy.data.scenes if s.name == name]
        if len(matches) != 1:
            raise ValueError(f"Elige una escena única con --scene. Revisa {name!r} con --list-scenes.")
        if matches[0] != bpy.context.scene:
            bpy.context.window.scene = matches[0]
    scene = bpy.context.scene
    # A freshly switched background scene may not have a dependency graph
    # yet. Build it before changing time. Otherwise Blender can evaluate the
    # new transforms but hand new_from_object the *saved* material slots.
    bpy.context.evaluated_depsgraph_get()
    if (frame := job.get("frame")) is not None:
        scene.frame_set(frame)
        if scene.frame_current != frame:
            raise ValueError("Blender no pudo activar el fotograma elegido.")
    elif job.get("staticSnapshot") or job.get("scene") is not None:
        scene.frame_set(scene.frame_current, subframe=scene.frame_subframe)
    bpy.context.view_layer.update()
    return {
        "scene": scene.name, "frame": scene.frame_current, "subframe": scene.frame_subframe,
        "viewLayer": bpy.context.view_layer.name, "staticSnapshot": bool(job.get("staticSnapshot")),
        "collection": job.get("collection"), "omittedObjects": 0, "hiddenObjects": 0,
        "sourceObjects": 0, "animatedObjects": 0,
    }


def layers(layer, *, hidden=False):
    if hidden or (not layer.exclude and layer.is_visible and not layer.collection.hide_render):
        yield layer
        for child in layer.children:
            yield from layers(child, hidden=hidden)


def groups(job, state):
    root = bpy.context.view_layer.layer_collection
    collection = job.get("collection")
    if collection:
        matches = [g for g in layers(root) if g.collection.name == collection]
        if not matches:
            hidden = next((g for g in layers(root, hidden=True) if g.collection.name == collection), None)
            if hidden:
                count = len(hidden.collection.all_objects)
                state.update(sourceObjects=count, omittedObjects=count, hiddenObjects=count)
            return [], set(), "MAP_COLLECTION"
        root = matches[0]
    graph = bpy.context.evaluated_depsgraph_get()

    def visible_in(branches):
        return {obj for layer in branches for obj in layer.collection.objects
                if obj.visible_get() and not obj.evaluated_get(graph).hide_render}

    candidates = [(collection or "Escena", visible_in([root]))]
    for branch in sorted(root.children, key=lambda g: g.collection.name):
        candidates.append((branch.collection.name, visible_in(layers(branch))))
    selected, visible, seen = [], set(), {}
    for name, entries in candidates:
        visible.update(entries)
        objects, helpers = [], []
        for obj in sorted(entries, key=lambda item: item.name):
            if obj.type == "MESH" or (job.get("convertCurves") and obj.type in CONVERTIBLE):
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
    total = len(root.collection.all_objects)
    state.update(sourceObjects=total, hiddenObjects=total - len(visible), omittedObjects=total - len(seen),
                 animatedObjects=sum(audit.animated(obj) for obj in seen))
    if not job.get("convertCurves") and any(obj.type in CONVERTIBLE for obj in visible):
        return [], visible, "MAP_CURVES"
    if not any(objects for _, objects, _ in selected):
        return [], visible, "MAP_EMPTY"
    return selected, visible, None


def empty(job, state, code):
    message = {
        "MAP_EMPTY": "No hay mallas visibles en la selección del mapa. Revisa --scene, --frame y la colección.",
        "MAP_COLLECTION": f"Falta la colección visible {state['collection']!r} en la vista activa.",
        "MAP_CURVES": "Hay curvas, superficies o texto. Revisa su resolución y usa --convert-curves en una copia estática.",
    }[code]
    # A failed selection is still a useful report. Do not invent a bounding
    # box at the origin or publish an empty directory.
    return {**state, "ok": False, "schemaVersion": 1, "dryRun": bool(job.get("dryRun")),
            "meshes": [], "meshCount": 0, "triangles": 0, "zones": [], "collisions": 0, "spawns": 0,
            "issues": [audit.issue(code, message, error=True)]}
