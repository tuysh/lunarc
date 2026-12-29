"""Decide which Blender surfaces can travel directly through glTF to Studio.

Inspect only the shader that feeds the material output. A node elsewhere in
the graph, or an arbitrary texture in the file, proves nothing about a channel.
"""

from math import isfinite

import bpy

import audit


CHANNELS = {
    "Base Color": "color", "Roughness": "roughness", "Metallic": "metalness",
    "Alpha": "alpha", "Normal": "normal", "Emission Color": "emissive",
}
NAMES = {
    "color": "color", "roughness": "rugosidad", "metalness": "metal",
    "alpha": "transparencia", "normal": "normales", "emissive": "emisión",
}


def connection(socket):
    """Follow reroutes, not arbitrary operations that glTF might discard."""
    seen = set()
    while socket and socket.is_linked:
        source = socket.links[0].from_socket
        if source.node.type != "REROUTE":
            return source
        if source.node in seen:
            break
        seen.add(source.node)
        socket = source.node.inputs[0]
    return None


def shader(material):
    tree = material.node_tree
    if not tree or not material.use_nodes:
        return None, None
    output = tree.get_output_node("ALL")
    source = connection(output.inputs.get("Surface")) if output else None
    return output, source.node if source and source.node.type == "BSDF_PRINCIPLED" else None


def direct(socket, channel):
    """Return (image node, selected component) for a direct glTF texture."""
    source = connection(socket)
    if not source:
        return None
    if channel == "normal":
        normal = source.node
        if normal.type != "NORMAL_MAP" or normal.space != "TANGENT" or normal.inputs["Strength"].is_linked:
            return None
        source = connection(normal.inputs["Color"])
    component = None
    if source and channel in {"roughness", "metalness", "alpha"} and source.node.type in {"SEPARATE_COLOR", "SEPRGB"}:
        if getattr(source.node, "mode", "RGB") != "RGB":
            return None
        component = list(source.node.outputs).index(source)
        source = connection(source.node.inputs[0])
    if not source or source.node.type != "TEX_IMAGE" or not source.node.image:
        return None
    if source.name == "Alpha":
        component = 3
    tex = source.node
    uv = connection(tex.inputs["Vector"])
    active_uv = not uv or uv.node.type == "UVMAP" or (uv.node.type == "TEX_COORD" and uv.name == "UV")
    if not active_uv or tex.projection != "FLAT" or tex.image.source not in {"FILE", "GENERATED"}:
        return None
    return tex, component


def used_materials(obj, mesh):
    slots = obj.material_slots
    return [slots[i].material if i < len(slots) else None for i in sorted({p.material_index for p in mesh.polygons})]


def upstream(inputs):
    """Trace connected sockets through groups. Ignore unused, disconnected nodes."""
    pending = [(socket, ()) for socket in inputs if socket.is_linked]
    seen = set()
    while pending:
        socket, groups = pending.pop()
        for link in socket.links:
            if not link.is_valid or link.is_muted:
                continue
            source = link.from_socket
            if (source, groups) in seen:
                continue
            seen.add((source, groups))
            node = source.node
            if node.mute:
                pending.extend((pair.from_socket, groups) for pair in node.internal_links if pair.to_socket == source)
            elif node.type == "GROUP" and node.node_tree and node not in groups:
                for output in node.node_tree.nodes:
                    if output.type == "GROUP_OUTPUT" and output.is_active_output:
                        pending.extend((s, groups + (node,)) for s in output.inputs if s.identifier == source.identifier)
            elif node.type == "GROUP_INPUT" and groups:
                pending.extend((s, groups[:-1]) for s in groups[-1].inputs if s.identifier == source.identifier)
            else:
                yield source
                pending.extend((s, groups) for s in node.inputs if s.is_linked)


def check_inputs(shader_node, mesh, errors):
    # Creating a destination UV must never repair a broken source by accident.
    # Even an image behind a color ramp or a node group can depend on the UV.
    active_uv = next((layer.name for layer in mesh.uv_layers if layer.active_render), None)
    for source in upstream(shader_node.inputs):
        node = source.node
        kind = node.type
        needs_uv = False
        if kind == "TEX_IMAGE":
            if not node.image:
                errors.add("Falta la imagen de un nodo de textura conectado. Asígnala antes de hornear.")
            elif node.image.source not in {"FILE", "GENERATED"}:
                errors.add("Prepara una imagen fija por canal en la copia para secuencias, vídeos o mosaicos UDIM.")
            needs_uv = not connection(node.inputs["Vector"])
        elif kind == "UVMAP" or (kind == "TEX_COORD" and source.name == "UV"):
            needs_uv = True
        elif kind == "NORMAL_MAP" and node.space == "TANGENT":
            needs_uv = True
        elif kind == "OBJECT_INFO" and source.name == "Random":
            errors.add("Object Info → Random cambia al duplicar la pieza. Fija el valor en una copia antes de hornear.")
        elif (kind in {"FRESNEL", "LAYER_WEIGHT", "LIGHT_PATH", "CAMERA"}
              or kind == "TEX_COORD" and source.name in {"Camera", "Window", "Reflection"}
              or kind == "NEW_GEOMETRY" and source.name in {"Backfacing", "Incoming"}):
            errors.add("El material depende de la vista o del rayo. Prepara una textura fija en la copia.")
        elif kind == "ATTRIBUTE" and node.attribute_type in {"OBJECT", "INSTANCER", "VIEW_LAYER"}:
            errors.add("Fija el atributo del objeto, la instancia o la capa como un valor o una imagen en la copia.")
        if needs_uv:
            name = getattr(node, "uv_map", "") or active_uv
            if not name:
                errors.add("El material necesita las UV originales. Despliega la malla en la copia antes de hornear.")
            elif name not in mesh.uv_layers:
                errors.add(f"Falta la UV {name!r} que usa el material. Recupera la capa o corrige el nodo en la copia.")


def assess(material, mesh, channels, reasons, errors, warnings, encode):
    if not material or not material.use_nodes:
        return
    output, node = shader(material)
    if not node:
        errors.add("Usa un Principled BSDF directo o prepara imágenes de los canales en una copia.")
        return
    if any(material.node_tree.get_output_node(engine) != output for engine in ("CYCLES", "EEVEE")):
        errors.add("Hay salidas distintas para cada motor. Usa una sola salida de material para todos en la copia.")
    check_inputs(node, mesh, errors)
    for key in ("Volume", "Displacement"):
        if output.inputs.get(key) and output.inputs[key].is_linked:
            errors.add(f"Convierte {key} a geometría o a mapas PBR antes de exportar.")
    for key in ("Transmission Weight", "Coat Weight", "Subsurface Weight", "Sheen Weight", "Anisotropic IOR Level"):
        if node.inputs.get(key) and (node.inputs[key].is_linked or node.inputs[key].default_value > 0.0001):
            errors.add(f"El efecto {key} no tiene equivalencia directa en SurfaceAppearance. Prepara una aproximación.")
    for socket in node.inputs:
        if socket.is_linked and socket.name not in CHANNELS:
            errors.add(f"Convierte la entrada {socket.name} a un canal compatible de Principled BSDF.")
    for key, channel in CHANNELS.items():
        socket = node.inputs.get(key)
        if not socket or not socket.is_linked:
            continue
        channels.add(channel)
        linked = direct(socket, channel)
        if not linked:
            reasons.add(f"nodos de {NAMES[channel]}")
            continue
        tex, component = linked
        image = tex.image
        if channel == "alpha" and component != 3:
            reasons.add("máscara de transparencia separada")
        if channel == "normal" and component is not None:
            reasons.add("componentes de las normales")
        if channel in {"color", "emissive"}:
            # glTF always decodes base color and emission as sRGB. Comparing
            # the bytes alone misses a linear image exported unchanged.
            space = image.colorspace_settings.name
            working = getattr(getattr(bpy.data, "colorspace", None), "working_space", "Linear Rec.709")
            if component is not None:
                reasons.add(f"un solo componente en {NAMES[channel]}")
            elif space != "sRGB":
                if (space in {"Non-Color", "Raw", "Linear Rec.709"} and working == "Linear Rec.709"
                        and not image.is_float and image.alpha_mode in {"STRAIGHT", "NONE"}):
                    encode.add(channel)
                else:
                    reasons.add(f"conversión de {space} a sRGB en {NAMES[channel]}")
        if channel in {"normal", "roughness", "metalness"} and image.colorspace_settings.name not in {"Non-Color", "Raw"}:
            warnings.add(f"Revisa {NAMES[channel]}. Para datos utiliza Non-Color en lugar de sRGB.")
            reasons.add(f"conversión de espacio de color en {NAMES[channel]}")
        if tex.extension != "REPEAT" or tex.interpolation != "Linear":
            warnings.add(f"Comprueba el muestreo de {NAMES[channel]} en Studio, incluido el borde de las UV.")
        if not image.has_data and not image.packed_file and not image.filepath:
            errors.add(f"Faltan los píxeles de {NAMES[channel]}. Guarda o empaqueta la imagen.")


def inspect(obj, graph):
    evaluated = obj.evaluated_get(graph)
    mesh = evaluated.to_mesh(preserve_all_data_layers=True, depsgraph=graph)
    try:
        materials = used_materials(evaluated, mesh)
        reasons, channels, errors, warnings, encode = set(), set(), set(), set(), set()
        for mat in materials:
            assess(mat, mesh, channels, reasons, errors, warnings, encode)
        if len(materials) > 1:
            reasons.add("varios materiales en una malla")
        if len(mesh.uv_layers) > 1:
            reasons.add("varios conjuntos UV")
        if channels and not mesh.uv_layers:
            reasons.add("texturas sin UV")
        if mesh.uv_layers:
            uv = mesh.uv_layers.active.data
            if any(not isfinite(x) for item in uv for x in item.uv):
                errors.add("Hay coordenadas UV no finitas.")
            elif channels and any(x < -0.00001 or x > 1.00001 for item in uv for x in item.uv):
                reasons.add("UV fuera de 0–1")
        if mesh.color_attributes:
            warnings.add("Hay colores de vértice. Revisa el tinte y la opción Ignore Vertex Colors al importar.")
        appearance = {"channels": sorted(channels), "reasons": sorted(reasons)}
        if encode and not reasons and not errors:
            appearance["toSRGB"] = sorted(encode)
        return appearance, sorted(errors), sorted(warnings)
    finally:
        evaluated.to_mesh_clear()


def plan(objects, report, resolution):
    graph = bpy.context.evaluated_depsgraph_get()
    needs = set()
    for obj, record in zip(objects, report["meshes"]):
        material, errors, warnings = inspect(obj, graph)
        record["appearance"] = material
        for text in errors:
            report["issues"].append(audit.issue("MAP_SHADER", text, obj.name, error=True))
        for text in warnings:
            report["issues"].append(audit.issue("MAP_SAMPLING", text, obj.name))
        if material["reasons"] and not errors:
            needs.add(obj.name)
            if resolution:
                continue
            detail = ", ".join(material["reasons"])
            report["issues"].append(audit.issue(
                "MAP_BAKE_REQUIRED", f"Revisa {detail}. Prueba --bake 1024 en una copia o prepara las imágenes en Blender.",
                obj.name, error=True))
    if resolution and needs:
        report["issues"] = [i for i in report["issues"]
                            if i["object"] not in needs or i["code"] not in {"NO_UV", "MATERIALS"}]
    report["appearance"] = {"requiresBake": len(needs), "baked": 0, "resolution": resolution}
    converted = sum("toSRGB" in record["appearance"] for record in report["meshes"])
    if converted:
        report["appearance"]["srgbMeshes"] = converted
