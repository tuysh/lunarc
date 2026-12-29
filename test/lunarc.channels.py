"""Channel-level negative controls for generated Blender fixtures."""
import hashlib
import json
from io import BytesIO
from pathlib import Path
import struct
import sys

import numpy as np
import bpy

sys.dont_write_bytecode = True
source, directory = sys.argv[-2:]
sys.path.insert(0, source)
import audit
import driver
import map_channels
import map_material

folder = Path(directory)


def check(test, updates, *, primitive=False):
    driver.load(folder / (test + ".blend"))
    model = audit.select(None)[0][0]
    model.name = "Z001_0001 " + model.name
    data = (folder / test / "Mapa.glb").read_bytes()
    length = int.from_bytes(data[12:16], "little")
    binary = data[20 + length:]
    for mutate, expected in updates:
        doc = json.loads(data[20:20 + length])
        mutate(doc["meshes"][0]["primitives"][0] if primitive else doc["materials"][0])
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
check("pbr", [(lambda p: p["attributes"].pop("TANGENT"), "tangentes"),
              (lambda p: p["attributes"].update(TANGENT=p["attributes"]["NORMAL"]), "tangentes")],
      primitive=True)
check("alpha", [(lambda m: m.update(alphaMode="OPAQUE"), "transparencia")])


def tangent_controls():
    data = (folder / "pbr" / "Mapa.glb").read_bytes()
    length = int.from_bytes(data[12:16], "little")
    doc = json.loads(data[20:20 + length])
    primitive = doc["meshes"][0]["primitives"][0]
    accessor = doc["accessors"][primitive["attributes"]["TANGENT"]]
    start = 28 + length
    offset = start + doc["bufferViews"][accessor["bufferView"]].get("byteOffset", 0) + accessor.get("byteOffset", 0)
    for values in ((0, 0, 0, 1), (1, 0, 0, 0), (float("nan"), 0, 0, -1)):
        stream = BytesIO(data)
        stream.seek(offset)
        stream.write(struct.pack("<4f", *values))
        try:
            map_channels.verify_tangents(stream, start, doc, primitive)
        except ValueError as error:
            assert "Tangentes" in str(error)
        else:
            raise AssertionError("Invalid tangent accepted")

    driver.load(folder / "pbr.blend")
    addons = bpy.context.preferences.addons
    initial = list(addons.keys())

    def interrupt(objects, path, *, tangents):
        assert tangents and "map_channels" in addons.keys()
        raise InterruptedError

    try:
        map_channels.export_glb(audit.select(None)[0], None, interrupt)
    except InterruptedError:
        assert list(addons.keys()) == initial
    else:
        raise AssertionError("Export failure was ignored")


tangent_controls()


def color_controls(name, shared):
    # Known sRGB bytes of the two swatches, independent of the converter.
    # Check the full alpha plane and both packed signals against the source.
    driver.load(folder / (name + ".blend"))
    material = audit.select(None)[0][0].active_material
    factors, maps = map_channels.describe(material, {})
    shader = map_material.shader(material)[1]
    image = map_material.direct(shader.inputs["Base Color"], "color")[0].image
    values = np.empty(len(image.pixels), dtype=np.float32)
    image.pixels.foreach_get(values)
    rgb = values.reshape(-1, 4)[:, :3]
    expected = np.where((rgb[:, 0] > 0.5)[:, None], [231, 112, 56], [38, 196, 170]).astype(np.uint8)
    assert len(expected) == 128 * 128
    digest = dict(width=128, height=128, sha256=hashlib.sha256(expected.tobytes()).hexdigest())
    maps["color"] = digest
    if shared:
        maps["emissive"] = digest
    with (folder / name / "Mapa.glb").open("rb") as stream:
        length = int.from_bytes(stream.read(20)[12:16], "little")
        doc = json.loads(stream.read(length))
        map_channels.verify_binding(stream, stream.tell() + 8, doc, doc["materials"][0], (factors, maps), {}, folder)


color_controls("linear", False)
color_controls("shared-linear", True)

# Exercise both segments of the transfer function and all 256 alpha levels.
source = bpy.data.images.new("Lineal", 256, 1, alpha=True)
source.colorspace_settings.name = "Non-Color"
values = np.repeat(np.arange(256, dtype=np.float32) / 255, 4)
source.pixels.foreach_set(values)
encoded = map_channels.encode_srgb(source)
converted = np.array(encoded.pixels[:]).reshape(-1, 4)
assert np.array_equal(np.rint(converted[:, 3] * 255), np.arange(256))
rgb = converted[:, :3]
assert np.array_equal(np.rint(rgb[:3, 0] * 255), [0, 13, 22])
decoded = np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)
assert np.max(np.abs(decoded - values.reshape(-1, 4)[:, :3])) < 0.0045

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
