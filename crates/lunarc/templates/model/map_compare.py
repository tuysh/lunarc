"""Optional neutral, fixed-camera renders of the artist's selection and the actual GLB."""

import base64
import html
import json
from pathlib import Path

import bpy
import numpy as np

import audit
import studio_light

VIEWS = ("iso", "reverse", "top")
SIZE = 640
SAMPLES = 12
WINDOW = 48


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


def compare(directory, frames, separate, focus=None):
    if separate:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        for path in sorted((directory / "zonas").glob("*.glb")):
            if "FINISHED" not in bpy.ops.import_scene.gltf(filepath=str(path)):
                raise ValueError(f"No se pudo abrir {path.name} para la comparación visual.")
    # In a combined delivery the final reimport is already Mapa.glb.
    objects, _ = audit.select(None)
    if focus:
        objects = [obj for obj in objects if obj.name.partition(" ")[0] == focus["id"]]
        if len(objects) != 1:
            raise ValueError("No se identificó una única pieza en el GLB reimportado para --compare-mesh.")
    data, report = [], []
    for view in VIEWS:
        original = directory.parent / f"source-{view}.png"
        returned = directory.parent / f"returned-{view}.png"
        studio_light.render(objects, returned, view, SIZE, True, SAMPLES, frame=frames[view])
        numbers = {"view": view, **metrics(original, returned)}
        data.append(dict(numbers, original=encoded(original), returned=encoded(returned)))
        report.append(numbers)
    template = Path(__file__).with_name("compare.html").read_text(encoding="utf-8")
    text = template.replace("<!-- LUNARC_FRAMES -->", json.dumps(data, separators=(",", ":"), allow_nan=False))
    if focus:
        label = html.escape(f'{focus["id"]} · {focus["name"]}')
        text = text.replace("<!-- LUNARC_FOCUS -->", f"<strong>{label}</strong><br>")
    (directory / "Comparar.html").write_text(text, encoding="utf-8")
    return report
