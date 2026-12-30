"""Skeletal and skinning checks before baking a take."""

import math

import bpy

from audit import issue, missing, textures


def hierarchy(rig):
    return {b.name: b.parent.name if b.parent else None for b in rig.data.bones}


def r15(rig, problems):
    # DCC hierarchy for character bodies. This is not a retargeter or
    # an avatar marketplace validator.
    parents = {"Root": None, "HumanoidRootNode": "Root", "LowerTorso": "HumanoidRootNode",
               "UpperTorso": "LowerTorso", "Head": "UpperTorso"}
    for side in ("Left", "Right"):
        for limb, base, tip in (("Arm", "UpperTorso", "Hand"), ("Leg", "LowerTorso", "Foot")):
            upper, lower = side + "Upper" + limb, side + "Lower" + limb
            parents.update({upper: base, lower: upper, side + tip: lower})
    actual = hierarchy(rig)
    for name, parent in parents.items():
        if name not in actual or parent != actual[name]:
            message = f"R15 requiere {name} bajo {parent}." if parent else "R15 requiere Root como raíz."
            problems.append(issue("MOTION_R15", message, name, error=True))


def weights(mesh, rig, problems, used):
    groups = {group.index: group.name for group in mesh.vertex_groups
              if group.name in rig.data.bones and rig.data.bones[group.name].use_deform}
    empty = over = off = maximum = 0
    for vertex in mesh.data.vertices:
        linked = [g for g in vertex.groups if g.group in groups and g.weight > 0]
        used.update(groups[g.group] for g in linked)
        maximum = max(maximum, len(linked))
        if not linked:
            empty += 1
        elif len(linked) > 4:
            over += 1
        elif abs(1 - sum(g.weight for g in linked)) > .001:
            off += 1
    for count, code, message, error in (
        (empty, "MOTION_NO_WEIGHTS", "sin huesos deformantes. Asigna sus pesos.", True),
        (over, "MOTION_INFLUENCES", "con más de cuatro influencias. Revisa Limit Total y normaliza.", True),
        (off, "MOTION_NORMALIZE", "con pesos que no suman uno. Revisa Normalize All.", False),
    ):
        if count:
            problems.append(issue(code, f"Vértices {message} Total {count}.", mesh.name, error=error))
    return maximum


def images(meshes):
    return {img for ob in meshes for slot in ob.material_slots for img in textures(slot.material, set())}


def review(job, rig, problems):
    tree = hierarchy(rig)
    roots = [name for name, parent in tree.items() if parent is None]
    if len(roots) != 1:
        problems.append(issue("MOTION_ROOT", "Usa una sola raíz y revisa la jerarquía.", error=True))
    if job["target"] == "r15":
        r15(rig, problems)
    if job.get("anchor") and job["anchor"] not in tree:
        problems.append(issue("MOTION_ANCHOR", "El hueso de referencia no pertenece al rig.", error=True))
    if len({name.casefold() for name in tree}) != len(tree):
        problems.append(issue("MOTION_NAMES", "Dos huesos se distinguen solo por sus mayúsculas."))
    scale = rig.matrix_world.to_scale()
    if any(not math.isfinite(v) or v <= 0 for v in scale) or max(scale) - min(scale) > .0001:
        problems.append(issue("MOTION_SCALE", "El rig necesita una escala positiva y uniforme.", error=True))
    meshes = []
    max_weights = vertices = triangles = 0
    used = set()
    hidden = 0
    if not job["rigOnly"]:
        for obj in sorted(bpy.context.view_layer.objects, key=lambda o: o.name):
            if obj.type != "MESH":
                continue
            skins = [mod for mod in obj.modifiers if mod.type == "ARMATURE" and mod.object == rig]
            if not skins:
                if obj.parent == rig and obj.visible_get() and not obj.hide_render:
                    problems.append(issue("MOTION_ATTACHMENT", "La pieza sin Armature se omite. Revisa su vínculo.", obj.name))
                continue
            if not obj.visible_get() or obj.hide_render:
                hidden += 1
                continue
            meshes.append(obj)
            if (len(skins) != 1 or not skins[0].show_viewport or not skins[0].show_render
                    or not skins[0].use_vertex_groups or skins[0].use_bone_envelopes
                    or any(m.type == "ARMATURE" and m.object != rig for m in obj.modifiers)):
                problems.append(issue("MOTION_SKIN", "Usa un solo modificador Armature activo con grupos de vértices.",
                                      obj.name, error=True))
            if obj.data.shape_keys and len(obj.data.shape_keys.key_blocks) > 1:
                problems.append(issue("MOTION_SHAPES", "Las formas clave requieren una entrega separada. "
                                      "Revisa una copia del rig o usa --rig-only para FBX.", obj.name, error=True))
            if len(obj.modifiers) > 1:
                problems.append(issue("MOTION_MODIFIERS", "Revisa los demás modificadores antes de transferir los pesos.", obj.name))
            count = sum(len(face.vertices) - 2 for face in obj.data.polygons)
            if not 0 < count <= 20000:
                problems.append(issue("MOTION_GEOMETRY", "La malla debe tener de 1 a 20000 triángulos.", obj.name, error=True))
            triangles += count
            vertices += len(obj.data.vertices)
            if vertices > 150_000:
                raise ValueError("Para esta revisión usa hasta 150 000 vértices o --rig-only en FBX.")
            max_weights = max(max_weights, weights(obj, rig, problems, used))
        if not meshes:
            problems.append(issue("MOTION_MESH", "Falta una malla visible con pesos. Si ya tienes el rig en Studio, "
                                  "prueba --rig-only para FBX.", error=True))
    if hidden:
        problems.append(issue("MOTION_HIDDEN", f"Se omiten {hidden} mallas ocultas del rig. Revisa su visibilidad."))
    maps = images(meshes)
    if any(missing(img) for img in maps):
        problems.append(issue("MOTION_TEXTURE", "Hay imágenes sin vincular. Empaquétalas antes de exportar.", error=True))
    for obj in meshes:
        if not obj.data.uv_layers and images([obj]):
            problems.append(issue("MOTION_UV", "La malla tiene texturas sin coordenadas UV.", obj.name, error=True))
    info = {"name": rig.name, "bones": len(tree), "roots": roots,
            "joints": [{"name": name, "parent": parent} for name, parent in tree.items()],
            "meshes": len(meshes), "images": len(maps), "vertices": vertices, "triangles": triangles, "maxWeights": max_weights,
            "unweightedBones": sorted(set(tree) - used) if meshes else [], "hidden": hidden}
    return info, meshes
