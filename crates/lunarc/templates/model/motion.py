"""Bake one skeletal clip, verify that take on disk, and report measured drift."""

import hashlib
import math
from pathlib import Path

import bpy

import audit
import map_selection
import motion_clip as clips
import motion_io
import motion_measure as measure
import motion_rig as skeleton

MM = 1.
DEGREES = .5


def mismatch(record):
    return record["mm"] > MM or record["degrees"] > DEGREES


def playback(job, report, sample, anchor, offsets):
    problems = report["issues"]
    motion = measure.trajectory(sample["joints"], anchor)
    report["sample"] = {"anchor": anchor, "count": len(offsets), "poses": len(sample["points"]), **motion}
    if sample["scales"]:
        problems.append(audit.issue("MOTION_STRETCH", "Hay escalas o estiramientos animados. "
                                    "Hornea la pose sin deformar los ejes.", sample["scales"][0], error=True))
    if job["loop"] and mismatch(motion["closure"]):
        problems.append(audit.issue("MOTION_LOOP", "El inicio y el final no coinciden. Revisa la última clave "
                                    "de rotación y posición o el intervalo.", error=True))
    if job["inPlace"] and motion["path"]["horizontalMm"] > MM:
        problems.append(audit.issue("MOTION_SLIDE", "El hueso de referencia se desplaza en el plano horizontal. "
                                    "Revisa la traslación o elige otro --anchor.", anchor, error=True))
    poses = sample["joints"]
    if not any((p - poses[0][name][0]).length > .00001 or measure.degrees(q, poses[0][name][1]) > .001
               for pose in poses.values() for name, (p, q) in pose.items()):
        problems.append(audit.issue("MOTION_STILL", "No se detecta movimiento en las muestras. Revisa la acción."))


def verify(job, report, path, sample, offsets, fps):
    # Reopening destroys references to original Blender IDs. Keep only
    # copied vectors, quaternions, strings and scalar measurements.
    rig, meshes = motion_io.reload(path, *fps)
    first, last = rig.animation_data.action.frame_range
    problems = report["issues"]
    images = skeleton.images(meshes)
    if report["rig"]["images"] and (not images or any(audit.missing(img) for img in images)):
        problems.append(audit.issue("MOTION_TEXTURE", "La reimportación perdió las texturas. "
                                    "Revisa el material y su imagen de color base.", error=True))
    elif len(images) < report["rig"]["images"]:
        problems.append(audit.issue("MOTION_MAPS", "Hay menos imágenes al reimportar. Comprueba los canales "
                                    "empaquetados y las conexiones del material."))
    duration = (last - first) / measure.rate()
    expected = report["end"] - report["start"]
    report["take"] = {"start": first, "end": last, "seconds": round(duration, 7), "meshes": len(meshes),
                      "bones": len(rig.data.bones), "images": len(images), "fps": round(measure.rate(), 7)}
    if not math.isclose(duration, expected / measure.rate(), abs_tol=.0001) or abs(duration - report["duration"]) > .0001:
        problems.append(audit.issue("MOTION_DURATION", "Cambió el tiempo del clip. Revisa los fps y el intervalo.", error=True))
    if skeleton.hierarchy(rig) != {joint["name"]: joint["parent"] for joint in report["rig"]["joints"]}:
        problems.append(audit.issue("MOTION_TREE", "La reimportación cambió los nombres o padres de los huesos.",
                                    error=True))
    if len(meshes) != report["rig"]["meshes"] or any(obj.find_armature() != rig for obj in meshes):
        problems.append(audit.issue("MOTION_BIND", "Cambió la cantidad de mallas o se perdió su vínculo con el rig.",
                                    error=True))
    if audit.blocked(report, False):
        return
    readback = measure.observe(rig, meshes, first, expected, offsets)
    measured = measure.compare(sample, readback, report["start"])
    errors = measured.pop("joints")
    for joint in report["rig"]["joints"]:
        joint["error"] = errors[joint["name"]]
    report["reimport"] = measured
    if measured["restMm"] > MM or readback["scales"] or mismatch(measured["frames"]):
        problems.append(audit.issue("MOTION_POSE", "Cambió el reposo o la pose al volver a abrir el archivo. "
                                    "Prueba el otro formato y revisa los ejes y la escala.", error=True))
    if measured["surfaceMm"] is not None and measured["surfaceMm"] > MM:
        problems.append(audit.issue("MOTION_SURFACE", "Cambió la superficie deformada. Revisa los pesos, "
                                    "Preserve Volume y los modificadores.", error=True))
    if mismatch(measured["between"]):
        problems.append(audit.issue("MOTION_INTERPOLATION", "Hay diferencias entre fotogramas. Revisa las curvas "
                                    "principales y la interpolación del clip importado."))
    if job["loop"] or job["inPlace"]:
        motion = measure.trajectory(readback["joints"], report["sample"]["anchor"])
        if ((job["loop"] and mismatch(motion["closure"])) or
                (job["inPlace"] and motion["path"]["horizontalMm"] > MM)):
            problems.append(audit.issue("MOTION_PLAYBACK", "Cambió el cierre o desplazamiento tras reimportar.", error=True))


def run(job, tools):
    map_selection.activate(job)
    scene = bpy.context.scene
    base = {"schemaVersion": 1, "scene": scene.name, "fps": round(measure.rate(), 7)}
    if job["list"]:
        return {**base, **clips.catalog(scene)}
    fmt = job["format"]
    if not tools[fmt]:
        raise ValueError(f"Falta el importador o exportador de {fmt.upper()} de Blender.")
    rig = clips.choose(job["armature"])
    name, start, end = clips.prepare(job, rig, scene)
    problems = []
    info, objects = skeleton.review(job, rig, problems)
    report = {
        **base, "ok": False, "mode": "timeline" if job["timeline"] else "action", "clip": name,
        "format": fmt, "target": job["target"], "start": start, "end": end,
        "duration": round((end - start) / measure.rate(), 7), "metersPerUnit": measure.unit(),
        "loop": job["loop"], "inPlace": job["inPlace"], "rigOnly": job["rigOnly"], "rig": info,
        "dryRun": not job.get("output"), "strict": job["strict"], "issues": problems,
    }
    if audit.blocked(report, False):
        return report
    offsets = measure.frames(start, end)
    sample = measure.observe(rig, objects, start, end - start, offsets)
    playback(job, report, sample, job["anchor"] or info["roots"][0], offsets)
    if audit.blocked(report, job["strict"]):
        return report
    path = Path(job["output"]) if job.get("output") else Path(__file__).with_suffix("." + fmt)
    fps = scene.render.fps, scene.render.fps_base
    try:
        motion_io.export(rig, objects, path, name, measure.unit(), job["timeline"])
        if path.stat().st_size > 128 * 1024**2:
            raise ValueError("El archivo temporal supera 128 MiB. Divide la animación o reduce las texturas.")
        digest = hashlib.sha256()
        with path.open("rb") as f:
            for block in iter(lambda: f.read(1024 * 1024), b""):
                digest.update(block)
        report["sha256"] = digest.hexdigest()
        verify(job, report, path, sample, offsets, fps)
    except (RuntimeError, ValueError, OSError) as exc:
        problems.append(audit.issue("MOTION_CONVERSION", f"Revisa la conversión a {fmt.upper()}. {str(exc)[:240]}",
                                    error=True))
    report["ok"] = not audit.blocked(report, job["strict"])
    return report
