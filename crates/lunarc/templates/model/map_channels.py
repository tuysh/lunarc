"""Check each material's glTF bindings and packed image channels before import.

A glTF image can carry several independent signals. Count and compare signals,
not files: metalness is blue, roughness is green and opacity is albedo alpha.
Only embedded data from the GLB we just generated is read.
"""
import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory

import bpy
import numpy as np

import audit
import map_material


def pixels(image, component):
    width, height = image.size
    if not 0 < max(width, height) <= 4096 or min(width, height) <= 0:
        raise ValueError("Comprueba la resolución de la textura. Se admiten de 1 a 4096 píxeles por eje.")
    values = np.empty(width * height * 4, dtype=np.float32)
    image.pixels.foreach_get(values)
    matrix = values.reshape((-1, 4))
    if component is None:
        data = matrix[:, :3]
    elif component == "gray":
        if np.max(np.abs(matrix[:, 0] - matrix[:, 1])) > 0.002 or np.max(np.abs(matrix[:, 0] - matrix[:, 2])) > 0.002:
            raise ValueError("Elige un canal de la imagen RGB o usa una imagen de escala de grises.")
        data = matrix[:, 0]
    else:
        data = matrix[:, component]
    if not np.all(np.isfinite(data)):
        raise ValueError("Hay píxeles no finitos.")
    quantized = np.rint(255 * np.clip(data, 0.0, 1.0)).astype(np.uint8)
    return {"width": width, "height": height, "sha256": hashlib.sha256(quantized.tobytes()).hexdigest()}


def describe(material, cache):
    if not material or not material.use_nodes:
        if not material:
            return {}, {}
        return {"color": list(material.diffuse_color[:3]), "roughness": [material.roughness],
                "metalness": [material.metallic]}, {}
    _, node = map_material.shader(material)
    maps, factors = {}, {}
    for key, channel in map_material.CHANNELS.items():
        socket = node.inputs[key]
        if socket.is_linked:
            linked = map_material.direct(socket, channel)
            if not linked:
                raise ValueError(f"No hay una imagen directa en {map_material.NAMES[channel]}.")
            tex, component = linked
            if component is None and channel in {"roughness", "metalness"}:
                component = "gray"
            cache_key = tex.image, component
            if cache_key not in cache:
                cache[cache_key] = pixels(tex.image, component)
            maps[channel] = cache[cache_key]
            value = [1.0] * (3 if channel in {"color", "emissive"} else 1)
            if channel == "normal":
                value = [map_material.connection(socket).node.inputs["Strength"].default_value]
        elif channel == "normal":
            continue
        elif socket.type == "RGBA":
            value = list(socket.default_value[:3])
        else:
            value = [socket.default_value]
        if channel == "emissive":
            value = [n * node.inputs["Emission Strength"].default_value for n in value]
        factors[channel] = value
    return factors, maps


def binding(material, channel):
    pbr = material.get("pbrMetallicRoughness", {})
    if channel == "normal":
        texture = material.get("normalTexture", {})
        return texture, None, [texture.get("scale", 1)]
    if channel == "emissive":
        strength = material.get("extensions", {}).get("KHR_materials_emissive_strength", {}).get("emissiveStrength", 1)
        return material.get("emissiveTexture", {}), None, [n * strength for n in material.get("emissiveFactor", [0] * 3)]
    if channel in {"roughness", "metalness"}:
        rough = channel == "roughness"
        return (pbr.get("metallicRoughnessTexture", {}), 1 if rough else 2,
                [pbr.get("roughnessFactor" if rough else "metallicFactor", 1)])
    color = pbr.get("baseColorFactor", [1] * 4)
    if channel == "alpha":
        if material.get("alphaMode", "OPAQUE") == "OPAQUE":
            return {}, 3, [1]
        return pbr.get("baseColorTexture", {}), 3, [color[3]]
    return pbr.get("baseColorTexture", {}), None, color[:3]


def read_image(stream, start, doc, texture, component, cache, temp):
    if texture.get("texCoord", 0) != 0 or texture.get("extensions"):
        raise ValueError("La textura requiere una transformación o una UV distinta de la primera.")
    idx = doc["textures"][texture["index"]]["source"]
    cache_key = idx, component
    if cache_key in cache:
        return cache[cache_key]
    image = doc["images"][idx]
    if "uri" in image or "bufferView" not in image:
        raise ValueError("El GLB no incorpora la imagen.")
    view = doc["bufferViews"][image["bufferView"]]
    suffix = {"image/png": ".png", "image/jpeg": ".jpg"}.get(image.get("mimeType"))
    if view.get("buffer", 0) or not suffix:
        raise ValueError("La textura del GLB debe ser una imagen PNG o JPEG integrada.")
    stream.seek(start + view.get("byteOffset", 0))
    source = Path(temp) / f"texture{idx}{suffix}"
    source.write_bytes(stream.read(view["byteLength"]))
    decoded = bpy.data.images.load(str(source), check_existing=False)
    try:
        cache[cache_key] = pixels(decoded, component)
    finally:
        bpy.data.images.remove(decoded)
        source.unlink()
    return cache[cache_key]


def verify_binding(stream, start, doc, target, reference, cache, temp):
    expected, maps = reference
    for channel, factor in expected.items():
        texture, component, actual = binding(target, channel)
        label = map_material.NAMES[channel]
        if len(factor) != len(actual) or any(abs(before - after) > 0.0001 for before, after in zip(factor, actual)):
            raise ValueError(f"Cambió el factor de {label} al exportar.")
        if channel not in maps:
            continue
        if "index" not in texture:
            raise ValueError(f"Falta la imagen de {label} en el GLB.")
        returned = read_image(stream, start, doc, texture, component, cache, temp)
        if returned != maps[channel]:
            raise ValueError(f"Cambiaron los píxeles o la resolución de {label} al exportar.")


def verify(path, objects, report):
    sources = {obj.name.partition(" ")[0]: obj for obj in objects}
    stats = {"materials": 0, "textureChannels": 0, "embeddedImages": 0, "byMesh": {k: [] for k in sources}}
    with path.open("rb") as stream, TemporaryDirectory(dir=path.parent) as temp:
        header = stream.read(20)
        if header[:4] != b"glTF" or header[16:] != b"JSON":
            raise ValueError("Falta la cabecera de glTF.")
        doc = json.loads(stream.read(int.from_bytes(header[12:16], "little")))
        start = stream.tell() + 8
        stats["embeddedImages"] = len(doc.get("images", []))
        source_cache, exported_cache = {}, {}
        for node in doc["nodes"]:
            if "mesh" not in node:
                continue
            key = node.get("name", "").partition(" ")[0]
            obj = sources.pop(key, None)
            if not obj:
                raise ValueError("El GLB contiene una malla sin identificador o repetida.")
            primitives = doc["meshes"][node["mesh"]]["primitives"]
            try:
                if len(primitives) != 1:
                    raise ValueError("Se exportó más de una primitiva por pieza. Revisa los materiales.")
                primitive = primitives[0]
                if not obj.data.materials:
                    continue
                if "material" not in primitive:
                    raise ValueError("La malla perdió su material.")
                target = doc["materials"][primitive["material"]]
                reference = describe(obj.data.materials[0], source_cache)
                verify_binding(stream, start, doc, target, reference, exported_cache, temp)
                stats["materials"] += 1
                stats["textureChannels"] += len(reference[1])
                stats["byMesh"][key] = sorted(reference[1])
            except (ValueError, RuntimeError, KeyError, IndexError) as exc:
                report["issues"].append(dict(audit.issue(
                    "MAP_CHANNEL", f"{exc} Revisa las imágenes del material y sus conexiones.",
                    obj.name, error=True), stage=path.name))
        if sources:
            raise ValueError("Faltan mallas en el GLB exportado.")
    return stats
