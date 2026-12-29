"""Convert static bounds and authored Blender empties to script-free Roblox XML."""

from itertools import count
from math import isfinite
from xml.etree import ElementTree as ET

from mathutils import Matrix

# Blender right-handed Z-up -> glTF/Studio right-handed Y-up.
AXES = Matrix(((1, 0, 0), (0, 0, 1), (0, -1, 0)))
IDENTITY = [1, 0, 0, 0, 1, 0, 0, 0, 1]


def position(point, factor):
    x, y, z = point
    return [x * factor, z * factor, -y * factor]


def bounds(data, factor):
    a, b = (position(data[k], factor) for k in ("min", "max"))
    return {
        "center": [(x + y) / 2 for x, y in zip(a, b)],
        "size": [abs(x - y) for x, y in zip(a, b)],
    }


def marker(obj, factor):
    if obj.type != "EMPTY" or not obj.name.startswith(("COL_", "SPAWN_")):
        return None
    if obj.empty_display_type != "CUBE":
        raise ValueError(f"{obj.name!r} debe ser un Empty de tipo Cube para definir sus dimensiones.")
    matrix = obj.matrix_world
    linear = matrix.to_3x3()
    size = [axis.length * 2 * obj.empty_display_size * factor for axis in linear.col]
    rotation = AXES @ linear.normalized() @ AXES.transposed()
    values = [x for row in rotation for x in row]
    center = position(matrix.translation, factor)
    if not all(isfinite(n) for n in center + size + values) or not all(0.001 <= n <= 2048 for n in size):
        raise ValueError(f"{obj.name!r} necesita dimensiones entre 0,001 y 2048 studs para la maqueta.")
    if abs(rotation.determinant() - 1) > 1e-5 or not rotation.is_orthogonal:
        raise ValueError(f"{obj.name!r} tiene reflexión o cizallamiento. Revisa su transformación en una copia.")
    spawn = obj.name.startswith("SPAWN_")
    if spawn and rotation[1][1] < 0.9999:
        raise ValueError(f"Coloca {obj.name!r} horizontal y con el eje Z hacia arriba.")
    return {
        "name": obj.name, "class": "SpawnLocation" if spawn else "Part",
        "center": center, "size": [size[0], size[2], size[1]], "rotation": values,
    }


def color(obj):
    if not obj.active_material:
        return 0x89B4C1

    def channel(c):
        c = min(1, max(0, c))
        return round(255 * (c * 12.92 if c < 0.0031308 else 1.055 * c ** (1 / 2.4) - 0.055))

    r, g, b = (channel(c) for c in obj.active_material.diffuse_color[:3])
    return (r << 16) + (g << 8) + b


def prop(properties, tag, key, value):
    ET.SubElement(properties, tag, name=key).text = str(value)


def vector(parent, values):
    for axis, value in zip("XYZ", values):
        ET.SubElement(parent, axis).text = f"{value:.9g}"


class Document:
    def __init__(self):
        self.root = ET.Element("roblox", version="4")
        self.ids = count()

    def item(self, parent, kind, name):
        result = ET.SubElement(parent, "Item", {"class": kind, "referent": str(next(self.ids))})
        props = ET.SubElement(result, "Properties")
        prop(props, "string", "Name", "".join(c for c in name if c.isprintable()))
        return result

    def box(self, parent, spec, rgb, transparency, solid):
        kind = spec.get("class", "Part")
        part = self.item(parent, kind, spec["name"])
        props = part.find("Properties")
        prop(props, "bool", "Anchored", "true")
        prop(props, "bool", "CanCollide", "true" if solid else "false")
        prop(props, "bool", "CanTouch", "true" if kind == "SpawnLocation" else "false")
        prop(props, "bool", "CastShadow", "false")
        prop(props, "float", "Transparency", transparency)
        prop(props, "Color3uint8", "Color3uint8", rgb)
        frame = ET.SubElement(props, "CoordinateFrame", name="CFrame")
        vector(frame, spec["center"])
        for index, value in enumerate(spec.get("rotation", IDENTITY)):
            ET.SubElement(frame, f"R{index // 3}{index % 3}").text = f"{value:.9g}"
        vector(ET.SubElement(props, "Vector3", name="size"), spec["size"])
        if kind == "SpawnLocation":
            prop(props, "int", "Duration", 0)
            prop(props, "bool", "Neutral", "true")

    def save(self, file):
        ET.indent(self.root)
        ET.ElementTree(self.root).write(file, encoding="utf-8")


def write(directory, zones):
    """The place and standalone collider model contain no scripts, geometry IDs or external references."""
    place = Document()
    workspace = place.item(place.root, "Workspace", "Workspace")
    preview = place.item(workspace, "Model", "Maqueta")
    has_boxes = any(m["class"] == "Part" for z in zones for m in z["markers"])
    has_markers = any(z["markers"] for z in zones)
    if has_markers:
        colliders = Document()
        collision_root = colliders.item(colliders.root, "Model", "Colisiones")
        local_root = place.item(workspace, "Model", "Colisiones")

    for zone in zones:
        if zone["meshes"]:
            parent = place.item(preview, "Model", zone["name"])
            for mesh in zone["meshes"]:
                # Avoid invalid thickness on planar meshes. Never stretch the authored markers.
                dimensions = [max(0.05, value) for value in mesh["size"]]
                spec = dict(mesh, size=dimensions)
                place.box(parent, spec, mesh["color"], 0.52 if has_boxes else 0.2, not has_boxes)
        if zone["markers"]:
            group = colliders.item(collision_root, "Model", zone["name"])
            local_group = place.item(local_root, "Model", zone["name"])
            for spec in zone["markers"]:
                spawn = spec["class"] == "SpawnLocation"
                rgb = 0x23CE94 if spawn else 0x5D89EF
                place.box(local_group, spec, rgb, 0.05 if spawn else 0.46, True)
                colliders.box(group, spec, rgb, 0.5 if spawn else 1, True)
    place.save(directory / "Maqueta.rbxlx")
    if has_markers:
        colliders.save(directory / "Colisiones.rbxmx")
