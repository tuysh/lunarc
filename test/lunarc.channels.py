"""Channel-level negative controls for generated Blender fixtures."""
import json
from pathlib import Path
import struct
import sys

sys.dont_write_bytecode = True
source, directory = sys.argv[-2:]
sys.path.insert(0, source)
import audit
import driver
import map_channels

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
