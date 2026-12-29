"""Channel-level negative controls for generated Blender fixtures."""
import json
from pathlib import Path
import struct
import sys

import numpy as np

sys.dont_write_bytecode = True
source, directory = sys.argv[-2:]
sys.path.insert(0, source)
import audit
import driver
import map_channels
import map_material

folder = Path(directory)


def check(test, updates):
    driver.load(folder / (test + ".blend"))
    model = audit.select(None)[0][0]
    model.name = "Z001_0001 " + model.name
    data = (folder / test / "Mapa.glb").read_bytes()
    length = int.from_bytes(data[12:16], "little")
    binary = data[20 + length:]
    for mutate, expected in updates:
        doc = json.loads(data[20:20 + length])
        mutate(doc["materials"][0])
        text = json.dumps(doc).encode()
        text += b" " * (-len(text) % 4)
        body = struct.pack("<I", len(text)) + b"JSON" + text + binary
        file = folder / "changed.glb"
        file.write_bytes(b"glTF" + struct.pack("<II", 2, len(body) + 12) + body)
        report = {"issues": []}
        map_channels.verify(file, [model], report)
        assert len(report["issues"]) == 1, (test, expected, report)
        issue = report["issues"][0]
        assert issue["code"] == "MAP_CHANNEL" and issue["severity"] == "error" and expected in issue["message"], issue


def change_roughness(material):
    pbr = material["pbrMetallicRoughness"]
    pbr["metallicRoughnessTexture"] = pbr["baseColorTexture"]


check("pbr", [(lambda m: m.pop("normalTexture"), "normales"),
              (change_roughness, "rugosidad"),
              (lambda m: m["pbrMetallicRoughness"].update(metallicFactor=0.25), "metal")])
check("alpha", [(lambda m: m.update(alphaMode="OPAQUE"), "transparencia")])

driver.load(folder / "tint" / "Mapa.glb")
_, shader = map_material.shader(audit.select(None)[0][0].active_material)
image = map_material.direct(shader.inputs["Base Color"], "color")[0].image
pixels = np.empty(len(image.pixels), dtype=np.float32)
image.pixels.foreach_get(pixels)
rgb = pixels.reshape(-1, 4)[:, :3]
red = rgb[rgb[:, 0] > 0.75]  # Ignore unused pixels outside the UV islands.
assert len(red) > 0.15 * len(rgb), len(red)
# This byte-backed PNG stores the scene-linear tint (0.8, 0.025, 0.05) in sRGB.
assert np.max(np.abs(red * 255 - (231, 44, 63))) <= 1, np.mean(red, axis=0)
