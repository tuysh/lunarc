"""Blender entry point. Exchange data via files, keeping Blender logs out of CLI JSON."""

import json
import sys
import traceback
from pathlib import Path

import bpy

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).parent))

import audit
import examples
import studio_light


def features():
    def operator(op):
        try:
            op.get_rna_type()
            return True
        except (RuntimeError, AttributeError):
            return False

    return {
        "version": bpy.app.version_string,
        "fbx": operator(bpy.ops.export_scene.fbx) and operator(bpy.ops.import_scene.fbx),
        "glb": operator(bpy.ops.export_scene.gltf) and operator(bpy.ops.import_scene.gltf),
        "cycles": bpy.app.build_options.cycles,
    }


def finished(result, operation):
    if "FINISHED" not in result:
        raise ValueError(f"Blender canceló la operación de {operation}.")


def load(path):
    extension = path.suffix.lower()
    if extension == ".blend":
        finished(bpy.ops.wm.open_mainfile(filepath=str(path), load_ui=False, use_scripts=False), "apertura")
        return
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if extension == ".fbx":
        result = bpy.ops.import_scene.fbx(filepath=str(path), use_image_search=False)
    elif extension == ".glb":
        result = bpy.ops.import_scene.gltf(filepath=str(path))
    else:
        raise ValueError("Usa un archivo .blend, .fbx o .glb.")
    finished(result, "importación")


def export(objects, path, *, tangents=False):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    if set(bpy.context.selected_objects) != set(objects):
        raise ValueError("No se pudo seleccionar todo el modelo. Revisa las restricciones de la colección.")
    bpy.context.view_layer.objects.active = objects[0]
    if path.suffix.lower() == ".glb":
        result = bpy.ops.export_scene.gltf(
            # Hidden scene selections survive a window switch. Do not leak them into the map.
            filepath=str(path), export_format="GLB", use_selection=True, use_active_scene=True, export_apply=True,
            export_animations=False, export_cameras=False, export_lights=False,
            export_texcoords=True, export_materials="EXPORT", export_yup=True, export_tangents=tangents,
        )
    else:
        result = bpy.ops.export_scene.fbx(
            filepath=str(path), use_selection=True, object_types={"MESH"},
            global_scale=1.0, apply_unit_scale=True, apply_scale_options="FBX_SCALE_UNITS",
            axis_forward="-Z", axis_up="Y", path_mode="COPY", embed_textures=True,
            use_mesh_modifiers=True, use_triangles=True, bake_anim=False, add_leaf_bones=False,
        )
    finished(result, "exportación")


def roundtrip(objects, output, report, limit):
    export(objects, output)
    if output.stat().st_size > 20_000_000:
        report["issues"].append(audit.issue("UPLOAD_SIZE", "El archivo supera los 20 MB de Open Cloud."))
    load(output)
    reopened, visible = audit.select(None)
    result = audit.inspect(reopened, visible, limit)
    report["issues"].extend(audit.compare(report, result))
    # Keep messages distinct while avoiding duplicates after a successful round trip.
    for item in result["issues"]:
        if item not in report["issues"]:
            report["issues"].append(dict(item, stage="reimport"))
    report["reimport"] = {k: result[k] for k in ("meshCount", "triangles", "bounds")}


def prepare_template():
    # The default Shading workspace saves the builder's home directory inside
    # the .blend, including when Blender runs in the background. Its fixed
    # buffer retains bytes past a shorter replacement. Clear those bytes in
    # our own new templates only. Never change an artist's existing workspace.
    for screen in bpy.data.screens:
        for area in screen.areas:
            for space in area.spaces:
                if space.type == "FILE_BROWSER" and space.params is not None:
                    params = space.params
                    params.directory = b"_" * len(params.directory)
                    params.directory = b"//"


def run(job):
    action = job["action"]
    tools = features()
    if bpy.app.version < (4, 0, 0):
        raise ValueError("Utiliza Blender 4.0 o posterior.")
    if action == "doctor":
        return {"blender": tools, "ok": all(tools[k] for k in ("fbx", "glb", "cycles"))}
    output = Path(job["output"]) if job.get("output") else None
    source = Path(job["source"]) if job.get("source") else None
    decorated = 0
    for path in (source, output):
        if path and path.suffix.lower() in {".fbx", ".glb"} and not tools[path.suffix[1:].lower()]:
            raise ValueError(f"Falta el soporte para {path.suffix} en esta instalación de Blender.")
    if action == "new":
        bpy.ops.wm.read_factory_settings(use_empty=True)
        examples.create(job["template"], job["palette"])
        if job.get("textured"):
            import finishes
            decorated = finishes.apply()
    else:
        load(source)
    if action == "motion":
        import motion
        return {**motion.run(job, tools), "blender": tools}
    if action == "map-scenes":
        import map_selection
        return {**map_selection.catalog(), "blender": tools}
    if action == "map":
        if not tools["glb"]:
            raise ValueError("Activa el soporte de glTF en Blender para preparar un mapa.")
        import map_scene
        report = map_scene.run(job, export, load)
        report["blender"] = tools
        return report
    objects, visible = audit.select(job.get("collection"))
    limit = job.get("maxTriangles", 20000)
    strict = job.get("strict", False)
    report = audit.inspect(objects, visible, limit, exporting=action == "export")
    if decorated:
        report["proceduralMeshes"] = decorated
    if source and source.suffix.lower() == ".blend" and action in {"check", "export"}:
        import map_material
        import map_scene
        for obj, count in map_scene.instances(objects).items():
            report["issues"].append(audit.issue(
                "MAP_INSTANCES", f"Hay {count} instancias sin convertir. Revisa model map --realize-instances "
                "o convierte la geometría en una copia de Blender.", obj.name, error=action == "export"))
        map_scene.modifier_warnings(objects, report)
        graph = bpy.context.evaluated_depsgraph_get()
        for obj in objects:
            material, errors, warnings = map_material.inspect(obj, graph)
            if material.get("toSRGB"):
                report["issues"].append(audit.issue(
                    "MATERIAL_PORTABILITY", "El GLB directo puede oscurecer el color o la emisión lineal. "
                    "Usa model map para convertir las imágenes a sRGB sin cambiar las UV.", obj.name))
            if material["reasons"] or errors:
                details = ", ".join(material["reasons"] + errors)
                report["issues"].append(audit.issue(
                    "MATERIAL_PORTABILITY", f"Revisa {details}. La exportación directa puede cambiar el aspecto. "
                    "Prueba model map --dry-run y, para materiales compatibles, model map --bake 1024.", obj.name))
            for warning in warnings:
                report["issues"].append(audit.issue("MAP_SAMPLING", warning, obj.name))
    report["blender"] = tools
    if source and source.suffix.lower() != ".blend" and source.stat().st_size > 20_000_000:
        report["issues"].append(audit.issue("UPLOAD_SIZE", "El archivo supera los 20 MB de Open Cloud."))
    if action == "preview":
        if not tools["cycles"]:
            raise ValueError("La vista previa necesita una instalación de Blender con Cycles.")
        studio_light.render(objects, output, job["view"], job["size"], job["transparent"], job["samples"])
    elif not audit.blocked(report, strict):
        if action == "new":
            prepare_template()
            finished(bpy.ops.wm.save_as_mainfile(filepath=str(output), compress=True, check_existing=False),
                     "guardado")
        elif action == "export":
            roundtrip(objects, output, report, limit)
    report["ok"] = action == "preview" or not audit.blocked(report, strict)
    return report


def main():
    config = Path(sys.argv[sys.argv.index("--") + 1])
    try:
        report = run(json.loads(config.read_text(encoding="utf-8")))
        text = json.dumps(report, ensure_ascii=False, allow_nan=False)
    except Exception as error:
        traceback.print_exc()
        message = str(error).strip().splitlines()
        text = json.dumps({"ok": False, "error": (message[0] if message else type(error).__name__)[:400]})
    config.with_name("report.json").write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
