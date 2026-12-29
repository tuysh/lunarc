"""Closed, low-poly solids, batched by material and editable part."""

from math import cos, pi, radians, sin, tau

import bmesh
import bpy
from mathutils import Euler, Vector


PALETTES = {
    "harbor": ("E85236", "167E83", "104553", "FFD36B"),
    "alpine": ("E39929", "408473", "133D40", "FFE2A0"),
    "dusk": ("DE5169", "6652AE", "24224E", "FDC459"),
}

TINTS = {
    "ink": "1D3045", "iron": "456377", "stone": "94A9B1", "chalk": "F2E5C6",
    "plank": "B76432", "oak": "E4994D", "bark": "64373A", "rope": "E7BE83",
    "pearl": "FFF5D9", "light": "FFD065", "glass": "64C7DC", "jade": "54AF85",
}


def linear(hex_value):
    def channel(value):
        v = int(value, 16) / 255.0
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4

    return tuple(channel(hex_value[i:i + 2]) for i in (0, 2, 4)) + (1.0,)


def paint(name, color):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    mat.diffuse_color = linear(color)
    surface = mat.node_tree.nodes.get("Principled BSDF")
    surface.inputs["Base Color"].default_value = mat.diffuse_color
    surface.inputs["Roughness"].default_value = 0.47
    if name in {"gold", "iron", "ink", "trim"}:
        surface.inputs["Metallic"].default_value = 0.32
    if name == "light":
        emission = surface.inputs.get("Emission Color") or surface.inputs.get("Emission")
        if emission:
            emission.default_value = mat.diffuse_color
            surface.inputs["Emission Strength"].default_value = 2.5
    return mat


class Part:
    """A single Roblox mesh with a single material and a useful local origin."""

    def __init__(self, material, bevel, pivot):
        self.material = material
        self.bevel = bevel
        self.pivot = pivot
        self.points = []
        self.faces = []

    def add(self, vertices, faces):
        start = len(self.points)
        self.points.extend(Vector(vertex) for vertex in vertices)
        self.faces.extend(tuple(start + i for i in face) for face in faces)
        return self

    def box(self, center, size, angle=(0, 0, 0)):
        rotation = Euler(angle).to_matrix()
        origin = Vector(center)
        points = [
            origin + rotation @ Vector((x * size[0], y * size[1], z * size[2])) / 2
            for z in (-1, 1)
            for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1))
        ]
        return self.add(points, [
            (0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4),
            (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7),
        ])

    def beam(self, start, end, radius, sides=8, top=None, turn=0):
        """A circular or tapered post between two points, including both caps."""
        a, b = Vector(start), Vector(end)
        rotation = Vector((0, 0, 1)).rotation_difference((b - a).normalized())
        points = []
        for center, r in [(a, radius), (b, radius if top is None else top)]:
            for i in range(sides):
                angle = turn + tau * i / sides
                points.append(center + rotation @ Vector((cos(angle) * r, sin(angle) * r, 0)))
        faces = [tuple(reversed(range(sides))), tuple(range(sides, sides * 2))]
        for i in range(sides):
            j = (i + 1) % sides
            faces.append((i, j, j + sides, i + sides))
        return self.add(points, faces)

    def tier(self, base, height, radius, top=None, sides=12):
        return self.beam((0, 0, base), (0, 0, base + height), radius, sides, top, pi / sides)

    def finish(self, name, collection):
        origin = Vector(self.pivot) if self.pivot is not None else Vector((
            (min(p.x for p in self.points) + max(p.x for p in self.points)) / 2,
            (min(p.y for p in self.points) + max(p.y for p in self.points)) / 2,
            min(p.z for p in self.points),
        ))
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata([v - origin for v in self.points], [], self.faces)
        mesh.materials.append(self.material)
        bm = bmesh.new()
        bm.from_mesh(mesh)
        bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
        if self.bevel:
            bmesh.ops.bevel(bm, geom=list(bm.edges), offset=self.bevel, segments=1,
                            affect="EDGES", clamp_overlap=True)
        bm.to_mesh(mesh)
        bm.free()
        mesh.update()
        obj = bpy.data.objects.new(name, mesh)
        obj.location = origin
        collection.objects.link(obj)
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj


class Workshop:
    def __init__(self, palette):
        self.parts = {}
        self.colors = dict(TINTS)
        self.colors.update(zip(("accent", "roof", "trim", "gold"), PALETTES[palette]))
        self.materials = {}

    def part(self, name, color, bevel=0, pivot=None):
        if color not in self.materials:
            self.materials[color] = paint(color, self.colors[color])
        self.parts[name] = Part(self.materials[color], bevel, pivot)
        return self.parts[name]

    def finish(self, name):
        scene = bpy.context.scene
        collection = bpy.data.collections.new(name)
        scene.collection.children.link(collection)
        for label, part in self.parts.items():
            part.finish(label, collection)
        bpy.context.view_layer.update()
        # An atlas per mesh. Nothing is linked to a local texture folder.
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.smart_project(angle_limit=radians(64), island_margin=0.01)
        bpy.ops.object.mode_set(mode="OBJECT")
        bpy.ops.object.select_all(action="DESELECT")
        scene.unit_settings.system = "METRIC"
        scene.unit_settings.scale_length = 1.0
        # Arrange an immediately useful viewport when opening the .blend interactively.
        objects = list(collection.objects)
        height = max((o.matrix_world @ Vector(v)).z for o in objects for v in o.bound_box)
        span = max(max(o.dimensions) for o in objects)
        for screen in bpy.data.screens:
            for area in screen.areas:
                if area.type == "VIEW_3D":
                    view = area.spaces.active
                    view.shading.color_type = "MATERIAL"
                    view.overlay.show_floor = False
                    view.region_3d.view_location = (0, 0, height / 2)
                    view.region_3d.view_distance = max(span * 1.55, height * 1.8)
                    view.region_3d.view_rotation = Vector((-0.6, 1, -0.47)).to_track_quat("-Z", "Y")
                    view.region_3d.view_perspective = "ORTHO"
        return collection
