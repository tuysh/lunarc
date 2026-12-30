"""Bake exactly one take and verify the file with fresh Blender data."""

from contextlib import contextmanager
import json
import struct

import bpy


def finish(result):
    if "FINISHED" not in result:
        raise ValueError("Blender no pudo convertir la animación.")


def prepare_glb(path, clip, scale):
    # Blender exports scene coordinates as-is. A glTF unit is a metre.
    # Keep inverse bind data in the same local basis. Convert the entire
    # tree at its static, non-joint roots without introducing helper bones.
    blob = path.read_bytes()
    length = struct.unpack_from("<I", blob, 12)[0]
    content = json.loads(blob[20:20 + length])
    animations = content.get("animations", [])
    skins = content.get("skins", [])
    if len(animations) != 1 or not skins or any(not s.get("joints") for s in skins):
        raise ValueError("El GLB necesita una pista y una malla con pesos. Revisa el modificador Armature.")
    if any("bufferView" not in image for image in content.get("images", [])):
        raise ValueError("Se detectaron texturas externas al GLB. Empaqueta las imágenes.")
    track = animations[0]
    joints = {i for skin in skins for i in skin["joints"]}
    targets = {c["target"].get("node") for c in track["channels"]}
    if not joints.intersection(targets):
        raise ValueError("El GLB no incluye canales animados sobre los huesos.")
    track["name"] = clip
    if abs(scale - 1.) > 1e-6:
        for i in content["scenes"][content.get("scene", 0)]["nodes"]:
            node = content["nodes"][i]
            if i in joints or i in targets or "matrix" in node:
                raise ValueError("La raíz necesita una conversión de unidades. Usa FBX o una copia en metros.")
            node["scale"] = [v * scale for v in node.get("scale", [1.] * 3)]
            if "translation" in node:
                node["translation"] = [v * scale for v in node["translation"]]
    chunk = json.dumps(content, ensure_ascii=False, separators=(",", ":"), allow_nan=False).encode()
    chunk += b" " * (-len(chunk) % 4)
    rest = blob[20 + length:]
    path.write_bytes(struct.pack("<4sIII4s", b"glTF", 2, 20 + len(chunk) + len(rest), len(chunk), b"JSON")
                     + chunk + rest)


@contextmanager
def bind_pose(rig, only):
    """Write a true rest transform for bones in an FBX with no skin binding.

    FBX writes each bone's default local pose at the current time. Without
    skin clusters, readers use those defaults as the rest pose. Put the time
    *outside* the exported interval into rest mode, then let the exporter
    evaluate all animation frames normally.
    """
    if not only:
        yield
        return
    scene = bpy.context.scene
    marker = scene.frame_start - 1

    def toggle(s, *args):
        if s == scene:
            mode = "REST" if s.frame_current == marker else "POSE"
            if rig.data.pose_position != mode:
                rig.data.pose_position = mode

    handlers = bpy.app.handlers.frame_change_pre
    handlers.append(toggle)
    try:
        scene.frame_set(marker)
        yield
    finally:
        handlers.remove(toggle)
        rig.data.pose_position = "POSE"
        scene.frame_set(scene.frame_start)


def export(rig, meshes, path, name, scale, timeline):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in [rig, *meshes]:
        obj.select_set(True)
        if not obj.select_get():
            raise ValueError("El rig y las mallas deben poder seleccionarse.")
    bpy.context.view_layer.objects.active = rig
    bpy.context.scene.frame_set(bpy.context.scene.frame_start)
    if path.suffix == ".fbx":
        import motion_fbx
        bpy.context.scene.name = name
        with bind_pose(rig, not meshes), motion_fbx.portable():
            finish(bpy.ops.export_scene.fbx(
                filepath=str(path), use_selection=True, object_types={"MESH", "ARMATURE"},
                apply_unit_scale=True, apply_scale_options="FBX_SCALE_UNITS", axis_forward="-Z", axis_up="Y",
                use_space_transform=True, bake_space_transform=False, add_leaf_bones=False, bake_anim=True,
                bake_anim_use_all_bones=True, bake_anim_use_all_actions=False, bake_anim_use_nla_strips=False,
                bake_anim_force_startend_keying=True, bake_anim_step=1., bake_anim_simplify_factor=0.,
                path_mode="COPY", embed_textures=True))
        blob = path.read_bytes()
        if any(p and p.encode() in blob for p in (bpy.data.filepath, str(path.parent))):
            raise ValueError("La copia FBX conserva rutas locales. Usa GLB o revisa el exportador de Blender.")
        return
    props = bpy.ops.export_scene.gltf.get_rna_type().properties
    modes = set(props["export_animation_mode"].enum_items.keys()) if "export_animation_mode" in props else set()
    if "SCENE" not in modes and (timeline or "ACTIVE_ACTIONS" not in modes):
        raise ValueError("Para hornear la línea de tiempo en GLB actualiza Blender o elige FBX.")
    options = {
        "export_animation_mode": "SCENE" if "SCENE" in modes else "ACTIVE_ACTIONS",
        "export_anim_scene_split_object": False, "export_optimize_animation_size": False,
        "export_anim_slide_to_zero": True, "export_leaf_bone": False,
        "export_nla_strips_merged_animation_name": name, "export_rest_position_armature": True,
    }
    finish(bpy.ops.export_scene.gltf(
        filepath=str(path), use_selection=True, use_active_scene=True, export_format="GLB", export_yup=True,
        export_skins=True, export_animations=True, export_frame_range=True, export_frame_step=1,
        export_force_sampling=True, **{k: v for k, v in options.items() if k in props}))
    prepare_glb(path, name, scale)


def reload(path, fps, fps_base):
    # No leftover actions, NLA strips, evaluation settings or linked objects.
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps, scene.render.fps_base = fps, fps_base
    if path.suffix.lower() == ".fbx":
        finish(bpy.ops.import_scene.fbx(filepath=str(path), use_anim=True, anim_offset=1.,
                                        ignore_leaf_bones=False, automatic_bone_orientation=False,
                                        use_image_search=False))
    else:
        props = bpy.ops.import_scene.gltf.get_rna_type().properties
        options = {"disable_bone_shape": True} if "disable_bone_shape" in props else {}
        finish(bpy.ops.import_scene.gltf(filepath=str(path), bone_heuristic="BLENDER",
                                         merge_vertices=False, **options))
    rigs = [obj for obj in scene.objects if obj.type == "ARMATURE"]
    if len(rigs) != 1 or not rigs[0].animation_data or not rigs[0].animation_data.action:
        raise ValueError("El archivo reimportado no tiene un rig único con animación activa.")
    controls = {b.custom_shape for b in rigs[0].pose.bones if b.custom_shape}
    return rigs[0], [obj for obj in scene.objects if obj.type == "MESH" and obj not in controls]
