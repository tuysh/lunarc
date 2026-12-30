"""Optional neutral, fixed-camera renders of the artist's selection and the actual GLB."""

import base64
import html
import json
from math import isfinite
from pathlib import Path

import bpy
import numpy as np
from mathutils import Euler, Vector

import audit
import map_place
import studio_light

VIEWS = ("iso", "reverse", "top")
SIZE = 640
SAMPLES = 12
WINDOW = 48


def studio_camera(frame):
    """Map a Blender camera in meters to a Studio camera in studs."""
    # Both cameras look down local -Z with +Y up. Only the world basis changes.
    basis = map_place.AXES @ Euler(frame["rotation"]).to_matrix()
    camera = Vector(map_place.position(frame["camera"], 1 / 0.28))
    center = Vector(map_place.position(frame["center"], 1 / 0.28))
    depth = (camera - center).dot(basis.col[2])
    focus = camera - basis.col[2] * depth
    return {"cframe": list(camera) + [v for row in basis for v in row],
            "focus": list(focus), "span": frame["scale"] / 0.28}


def camera_command(camera):
    # Never interpolate names, paths, or strings from Blender into executable code.
    if not 0.001 <= camera["span"] <= 100000:
        return None
    command = Path(__file__).with_name("studio_camera.luau").read_text(encoding="utf-8")
    for key, width in (("cframe", 12), ("focus", 3), ("span", 1)):
        values = camera[key] if width > 1 else [camera[key]]
        if len(values) != width or not all(isfinite(v) and abs(v) < 3e38 for v in values):
            return None
        command = command.replace("__" + key.upper() + "__", ", ".join(f"{v:.9g}" for v in values))
    return command


def select(job, zones, report):
    batch = job.get("compareEach")
    flag = "--compare-each" if batch else "--compare-mesh"
    choices = []
    seen = set()
    for key in batch or [job["compareMesh"]]:
        matches = [p for z in zones for p in z["meshes"] if key in (p["id"], p["name"])]
        if len(matches) != 1:
            raise ValueError(f"Elige una única malla visible para {key!r} en {flag}. "
                             "Usa un nombre exacto o el ID de esta entrega.")
        item = matches[0]
        if item["id"] in seen:
            raise ValueError(f"La pieza {item['id']} está repetida en {flag}. Revisa el nombre y su ID.")
        seen.add(item["id"])
        choices.append({k: item[k] for k in ("id", "name")})
    if batch:
        report["visualComparisons"] = choices
    else:
        report["visualFocus"] = choices[0]


def references(root, originals, meters, report):
    # Render the original selection before baking, without copying the
    # Blender model or re-running its modifiers for every output file.
    choices = report.get("visualComparisons") or [report.get("visualFocus")]
    references = []
    for index, focus in enumerate(choices):
        objects = [obj for obj in originals if obj.name == focus["name"]] if focus else originals
        if focus and len(objects) != 1:
            raise ValueError(f"No se pudo aislar {focus['id']} en el original.")
        folder = root / f"compare-{index}"
        folder.mkdir()
        references.append((focus, folder, reference(folder, objects, meters)))
    return references


def reference(directory, objects, meters):
    frames = {}
    for view in VIEWS:
        frames[view] = studio_light.render(
            objects, directory / f"source-{view}.png", view, SIZE, True, SAMPLES, meters=meters)
    return frames


def rgba(path):
    image = bpy.data.images.load(str(path), check_existing=False)
    try:
        if tuple(image.size) != (SIZE, SIZE):
            raise ValueError("Resolución inesperada al comparar los renders.")
        values = np.empty(SIZE * SIZE * 4, dtype=np.float32)
        image.pixels.foreach_get(values)
        data = values.reshape((-1, 4))
        data[:, :3] *= data[:, 3:]
        return data
    finally:
        bpy.data.images.remove(image)


def detail(delta):
    """Find the most changed square. Coordinates start at the top left in HTML."""
    score = np.maximum(delta[:, :3].mean(axis=1), delta[:, 3])
    # Blender returns the bottom row first. Include empty pixels in a patch so
    # one noisy pixel on the silhouette cannot win by having no neighbours.
    rows = score.reshape((SIZE, SIZE))[::-1]
    sums = np.zeros((SIZE + 1, SIZE + 1), dtype=np.float64)
    sums[1:, 1:] = rows.cumsum(axis=0, dtype=np.float64).cumsum(axis=1)
    w = WINDOW
    areas = sums[w:, w:] + sums[:-w, :-w] - sums[:-w, w:] - sums[w:, :-w]
    y, x = np.unravel_index(areas.argmax(), areas.shape)
    return {"x": int(x), "y": int(y), "size": w, "error": float(np.clip(areas[y, x] / (w * w), 0, 1))}


def metrics(original, result):
    # Compare premultiplied, display-referred RGB. Transparent background
    # pixels must not dilute the error for narrow meshes or sparse maps.
    before, after = rgba(original), rgba(result)
    selected = (before[:, 3] > 0) | (after[:, 3] > 0)
    count = int(np.count_nonzero(selected))
    if not count:
        return {"pixels": 0, "color": None, "opacity": None, "detail": None}
    delta = np.abs(before - after)
    visible = delta[selected]
    return {"pixels": count, "color": float(np.mean(visible[:, :3])), "opacity": float(np.mean(visible[:, 3])),
            "detail": detail(delta)}


def encoded(path):
    return base64.b64encode(path.read_bytes()).decode("ascii")


def compare(directory, references, separate, report):
    if separate:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        for path in sorted((directory / "zonas").glob("*.glb")):
            if "FINISHED" not in bpy.ops.import_scene.gltf(filepath=str(path)):
                raise ValueError(f"No se pudo abrir {path.name} para la comparación visual.")
    # In a combined delivery the final reimport is already Mapa.glb.
    objects, _ = audit.select(None)
    pieces = []
    for focus, folder, frames in references:
        rows, views = measure_piece(objects, focus, folder, frames)
        if "visualComparisons" in report:
            pieces.append({"id": focus["id"], "name": focus["name"], "views": rows})
            focus["views"] = views
        else:
            report["visual"] = views
    payload = {"pieces": pieces} if pieces else rows
    write_viewer(directory, payload, report.get("visualFocus"))


def measure_piece(objects, focus, folder, frames):
    if focus:
        objects = [obj for obj in objects if obj.name.partition(" ")[0] == focus["id"]]
        if len(objects) != 1:
            raise ValueError(f"No se identificó una única pieza {focus['id']} en el GLB reimportado.")
    data, report = [], []
    for view in VIEWS:
        original = folder / f"source-{view}.png"
        returned = folder / f"returned-{view}.png"
        studio_light.render(objects, returned, view, SIZE, True, SAMPLES, frame=frames[view])
        camera = studio_camera(frames[view])
        numbers = {"view": view, "studioCamera": camera, **metrics(original, returned)}
        data.append(dict(numbers, command=camera_command(camera), original=encoded(original), returned=encoded(returned)))
        report.append(numbers)
    return data, report


def write_viewer(directory, data, focus):
    template = Path(__file__).with_name("compare.html").read_text(encoding="utf-8")
    payload = json.dumps(data, separators=(",", ":"), allow_nan=False).replace("<", "\\u003c")
    text = template.replace("<!-- LUNARC_FRAMES -->", payload)
    if focus:
        label = html.escape(f'{focus["id"]} · {focus["name"]}')
        text = text.replace("<!-- LUNARC_FOCUS -->", f"<strong>{label}</strong><br>")
    (directory / "Comparar.html").write_text(text, encoding="utf-8")
