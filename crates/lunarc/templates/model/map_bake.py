"""Flatten selected Principled BSDF channels on a disposable evaluated copy.

An emission bake records unlit values, without shadows or scene lighting in the
albedo. Tangent-space normals use Cycles' normal pass. The destination UV is
separate from the source coordinates until every requested pass is finished.
"""

from math import radians

import bpy
import numpy as np

from map_material import CHANNELS, shader
from studio_light import place_copy


def principled(name):
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    return material, shader(material)[1]


def duplicate(material, source_uv):
    if not material or not material.use_nodes:
        raw, node = principled("Lunarc Default")
        if material:
            node.inputs["Base Color"].default_value = material.diffuse_color
            node.inputs["Roughness"].default_value = material.roughness
            node.inputs["Metallic"].default_value = material.metallic
        return raw
    result = material.copy()
    tree = result.node_tree
    if source_uv:
        # Implicit coordinates must still sample the artist's UV during a
        # multi-material bake, even with a new atlas active for the destination.
        uv = tree.nodes.new("ShaderNodeUVMap")
        uv.uv_map = source_uv
        for node in list(tree.nodes):
            if node.type == "TEX_IMAGE" and not node.inputs["Vector"].is_linked:
                tree.links.new(uv.outputs[0], node.inputs["Vector"])
            elif node.type == "TEX_COORD":
                for link in list(node.outputs["UV"].links):
                    tree.links.new(uv.outputs[0], link.to_socket)
            elif node.type in {"NORMAL_MAP", "UVMAP"} and not node.uv_map:
                node.uv_map = source_uv
    return result


def unwrap(obj, resolution):
    mesh = obj.data
    if len(mesh.uv_layers) >= 8:
        raise ValueError(f"{obj.name!r} necesita una capa UV libre para el atlas temporal.")
    atlas = mesh.uv_layers.new(name="LunarcAtlas", do_init=False)
    name = atlas.name
    mesh.uv_layers.active = atlas
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.mode_set(mode="EDIT")
    try:
        bpy.ops.mesh.reveal()
        bpy.ops.mesh.select_all(action="SELECT")
        result = bpy.ops.uv.smart_project(
            angle_limit=radians(66), margin_method="FRACTION",
            island_margin=min(0.025, 6 / resolution), correct_aspect=False)
        if "FINISHED" not in result:
            raise ValueError("No se pudo crear una UV de destino para hornear.")
    finally:
        bpy.ops.object.mode_set(mode="OBJECT")
    return name


def uniform(nodes, key):
    values = []
    for node in nodes:
        socket = node.inputs[key]
        if socket.is_linked:
            return None
        value = socket.default_value
        values.append(tuple(value) if socket.type == "RGBA" else value)
    return values[0] if values and all(v == values[0] for v in values) else None


def route(material, channel, key, image):
    tree = material.node_tree
    output, node = shader(material)
    target = tree.nodes.new("ShaderNodeTexImage")
    target.image = image
    tree.nodes.active = target
    temporary = [target]
    if channel != "normal":
        emit = tree.nodes.new("ShaderNodeEmission")
        temporary.append(emit)
        socket = node.inputs[key]
        if socket.is_linked:
            source = socket.links[0].from_socket
            if socket.type != "RGBA" and source.type != "VALUE":
                scalar = tree.nodes.new("ShaderNodeMath")
                temporary.append(scalar)
                scalar.operation = "MULTIPLY"
                scalar.inputs[1].default_value = 1
                tree.links.new(source, scalar.inputs[0])
                source = scalar.outputs[0]
            tree.links.new(source, emit.inputs["Color"])
        elif socket.type == "RGBA":
            emit.inputs["Color"].default_value = socket.default_value
        else:
            emit.inputs["Color"].default_value = (socket.default_value,) * 3 + (1,)
        tree.links.new(emit.outputs[0], output.inputs["Surface"])

    def restore():
        for item in temporary:
            tree.nodes.remove(item)
        tree.links.new(node.outputs[0], output.inputs["Surface"])

    return restore


def bake_image(materials, name, resolution, uv_name, key, channel):
    image = bpy.data.images.new(f"{name}_{channel}", resolution, resolution, alpha=True)
    image.colorspace_settings.name = "sRGB" if channel in {"color", "emissive"} else "Non-Color"
    restore = [route(mat, channel, key, image) for mat in materials]
    try:
        result = bpy.ops.object.bake(
            type="NORMAL" if channel == "normal" else "EMIT",
            uv_layer=uv_name, margin=max(2, min(16, resolution // 100)), margin_type="EXTEND",
            normal_space="TANGENT", normal_r="POS_X", normal_g="POS_Y", normal_b="POS_Z",
            use_selected_to_active=False, use_clear=True, target="IMAGE_TEXTURES", save_mode="INTERNAL")
        if "FINISHED" not in result or not image.has_data:
            raise ValueError(f"No se pudo hornear {channel} en {name!r}.")
    finally:
        for callback in restore:
            callback()
    return image


def rgba(color, alpha, resolution):
    """A single RGBA image avoids applying the alpha twice during export."""
    pixels = np.empty(resolution ** 2 * 4, dtype=np.float32)
    color.pixels.foreach_get(pixels)
    mask = np.empty_like(pixels)
    alpha.pixels.foreach_get(mask)
    pixels[3::4] = mask[::4]
    color.pixels.foreach_set(pixels)
    color.update()
    return color


def atlas_material(materials, name, resolution, uv_name):
    nodes = [shader(material)[1] for material in materials]
    material, target = principled(name)
    tree = material.node_tree
    images = {}
    strength = uniform(nodes, "Emission Strength")
    if strength is None:
        raise ValueError(f"Unifica la intensidad de emisión en {name!r} o separa los materiales.")
    target.inputs["Emission Strength"].default_value = strength
    for key, channel in CHANNELS.items():
        if channel == "normal" and not any(node.inputs[key].is_linked for node in nodes):
            continue
        value = uniform(nodes, key)
        if value is not None:
            target.inputs[key].default_value = value
            continue
        images[key] = bake_image(materials, name, resolution, uv_name, key, channel)
    mask = images.pop("Alpha", None)
    if mask:
        # Even a constant Principled color is scene-linear. Bake it to sRGB
        # before combining alpha instead of interpreting linear values as bytes.
        color = images.get("Base Color") or bake_image(materials, name, resolution, uv_name, "Base Color", "color")
        images["Base Color"] = rgba(color, mask, resolution)
    for key, image in images.items():
        image.pack()
        tex = tree.nodes.new("ShaderNodeTexImage")
        tex.image = image
        source = tex.outputs["Color"]
        if key == "Normal":
            normal = tree.nodes.new("ShaderNodeNormalMap")
            tree.links.new(source, normal.inputs["Color"])
            source = normal.outputs["Normal"]
        tree.links.new(source, target.inputs[key])
        if key == "Base Color" and mask:
            tree.links.new(tex.outputs["Alpha"], target.inputs["Alpha"])
    if mask or target.inputs["Alpha"].default_value < 1:
        if hasattr(material, "surface_render_method"):
            material.surface_render_method = "BLENDED"
        else:
            material.blend_method = "BLEND"
    return material, [CHANNELS[k] for k in images] + (["alpha"] if mask else [])


def flatten(mesh, obj, name, resolution):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 2
    scene.cycles.use_denoising = False
    clone = bpy.data.objects.new(name + "_bake", mesh)
    origin = bpy.data.objects.new("Lunarc Origin", None)
    place_copy(clone, obj, origin)
    scene.collection.objects.link(origin)
    scene.collection.objects.link(clone)
    used = sorted({face.material_index for face in mesh.polygons})
    source_uv = next((layer.name for layer in mesh.uv_layers if layer.active_render), None)
    try:
        originals = [mesh.materials[i] if i < len(mesh.materials) else None for i in used]
        materials = [duplicate(mat, source_uv) for mat in originals]
        indices = {slot: n for n, slot in enumerate(used)}
        slots = [indices[face.material_index] for face in mesh.polygons]
        mesh.materials.clear()
        for material in materials:
            mesh.materials.append(material)
        for face, index in zip(mesh.polygons, slots):
            face.material_index = index
        uv_name = unwrap(clone, resolution)
        material, channels = atlas_material(materials, name, resolution, uv_name)
        for other in [layer.name for layer in mesh.uv_layers if layer.name != uv_name]:
            mesh.uv_layers.remove(mesh.uv_layers[other])
        mesh.uv_layers[0].active_render = True
        mesh.materials.clear()
        mesh.materials.append(material)
        for face in mesh.polygons:
            face.material_index = 0
        mesh.update()
        return channels
    finally:
        bpy.data.objects.remove(clone, do_unlink=True)
        bpy.data.objects.remove(origin, do_unlink=True)
