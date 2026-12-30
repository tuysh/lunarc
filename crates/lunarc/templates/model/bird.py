"""An original articulated kingfisher. Separate flight feathers expose flipped axes."""

from math import cos, sin, tau

import bpy
from mathutils import Euler, Quaternion, Vector


def skeleton():
    data = bpy.data.armatures.new("Esqueleto")
    rig = bpy.data.objects.new("Martin", data)
    bpy.context.collection.objects.link(rig)
    rig.select_set(True)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="EDIT")

    def bone(name, head, tail, parent=None):
        b = data.edit_bones.new(name)
        b.head, b.tail = head, tail
        if parent:
            b.parent = data.edit_bones[parent]

    bone("Root", (0, 0, 0), (0, 0, .14))
    bone("Pecho", (0, 0, .33), (0, -.16, .61), "Root")
    bone("Cabeza", (0, -.16, .61), (0, -.39, .80), "Pecho")
    bone("Cola", (0, .24, .45), (0, .74, .32), "Pecho")
    for sign, suffix in ((1, ".L"), (-1, ".R")):
        wrist = (sign * .69, .045, .545)
        bone("Ala" + suffix, (sign * .17, -.07, .55), wrist, "Pecho")
        bone("Plumas" + suffix, wrist, (sign * 1.24, .13, .53), "Ala" + suffix)
    bpy.ops.object.mode_set(mode="OBJECT")
    return rig


class Plumage:
    def __init__(self):
        self.vertices = []
        self.faces = []
        self.slots = []
        self.weights = {}

    def ring_mesh(self, bone, slot, rings):
        start, n = len(self.vertices), len(rings[0])
        self.vertices.extend(v for ring in rings for v in ring)
        self.weights.setdefault(bone, []).extend(range(start, len(self.vertices)))

        def face(indices):
            self.faces.append(tuple(start + i for i in indices))
            self.slots.append(slot)

        face(reversed(range(n)))
        for edge in range(len(rings) - 1):
            for i in range(n):
                a, b = edge * n + i, edge * n + (i + 1) % n
                face((a, b, b + n, a + n))
        face(range((len(rings) - 1) * n, len(rings) * n))

    def oval(self, bone, slot, center, radii, pitch=0., steps=12):
        transform = Euler((pitch, 0, 0)).to_matrix()
        x, y, z = radii
        rings = []
        for lat in (-1.43, -1.05, -.52, 0., .52, 1.05, 1.43):
            rings.append([Vector(center) + transform @ Vector((
                x * cos(lat) * cos(tau * i / steps), y * cos(lat) * sin(tau * i / steps), z * sin(lat)
            )) for i in range(steps)])
        self.ring_mesh(bone, slot, rings)

    def taper(self, bone, slot, start, end, width, height, *, tip=.12, steps=8):
        axis = Vector(end) - Vector(start)
        right = axis.cross(Vector((0, 0, 1))).normalized()
        up = axis.normalized().cross(right)
        rings = []
        for t, size in ((0., .76), (.22, 1.), (.72, .79), (1., tip)):
            rings.append([Vector(start) + t * axis + size * (
                width * cos(tau * i / steps) * right + height * sin(tau * i / steps) * up
            ) for i in range(steps)])
        self.ring_mesh(bone, slot, rings)

    def attach(self, rig, palette):
        mesh = bpy.data.meshes.new("Plumaje")
        mesh.from_pydata(self.vertices, [], self.faces)
        mesh.update()
        palette = {"harbor": ("087788", "24c4bc", "ff8f3c"), "alpine": ("235b45", "89c36a", "e7a848"),
                   "dusk": ("54468b", "bb8cdc", "ff7059")}[palette]
        pigments = ("12273b", *palette, "ffefc6", "101820", "ffffff")
        # One mesh, one packed palette, one UV set and one material. Each
        # face uses the middle half of its swatch to avoid bleeding.
        pixels = [tuple((v / 255.) ** 2.2 for v in bytes.fromhex(rgb)) + (1.,) for rgb in pigments]
        image = bpy.data.images.new("Plumaje", width=512, height=64, alpha=False)
        image.colorspace_settings.name = "sRGB"
        row = [v for pixel in pixels + [pixels[0]] for _ in range(64) for v in pixel]
        image.pixels.foreach_set(row * 64)
        image.update()
        image.file_format = "PNG"
        image.filepath_raw = "//Plumaje.png"
        image.pack()
        mat = bpy.data.materials.new("Martín pescador")
        mat.diffuse_color = pixels[1]
        mat.use_nodes = True
        shader = mat.node_tree.nodes.get("Principled BSDF")
        shader.inputs["Roughness"].default_value = .63
        tex = mat.node_tree.nodes.new("ShaderNodeTexImage")
        tex.image = image
        mat.node_tree.links.new(tex.outputs["Color"], shader.inputs["Base Color"])
        mesh.materials.append(mat)
        uv = mesh.uv_layers.new(name="Plumaje")
        for polygon, slot in zip(mesh.polygons, self.slots):
            for n, i in enumerate(polygon.loop_indices):
                t = tau * n / polygon.loop_total
                uv.data[i].uv = ((slot + .5 + .25 * cos(t)) / 8, .5 + .25 * sin(t))
        obj = bpy.data.objects.new("Plumaje", mesh)
        bpy.context.collection.objects.link(obj)
        obj.parent = rig
        obj.modifiers.new("Vuelo", "ARMATURE").object = rig
        for name, indices in self.weights.items():
            obj.vertex_groups.new(name=name).add(indices, 1., "REPLACE")
        obj.select_set(True)


def plumage(rig, palette):
    wing = Plumage()
    wing.oval("Pecho", 1, (0, .057, .49), (.218, .39, .222), -.28)
    wing.oval("Pecho", 3, (0, -.045, .42), (.206, .315, .175), -.24)
    wing.oval("Pecho", 4, (0, -.24, .55), (.174, .145, .15), -.28)
    wing.oval("Cabeza", 1, (0, -.215, .718), (.215, .228, .213))
    wing.oval("Cabeza", 2, (0, -.205, .817), (.192, .217, .137))
    wing.taper("Cabeza", 0, (0, -.387, .719), (0, -.914, .69), .083, .061, tip=.02)
    wing.taper("Cabeza", 3, (0, -.397, .68), (0, -.867, .685), .069, .034, tip=.02)
    for i in range(-2, 3):
        wing.taper("Cola", 1 if i % 2 else 0, (i * .042, .26, .46),
                   (i * .116, .88 - .04 * abs(i), .3), .078, .025, tip=.35)
    for sign, suffix in ((1, ".L"), (-1, ".R")):
        wing.oval("Cabeza", 4, (sign * .161, -.302, .695), (.048, .136, .079), -.38)
        wing.oval("Cabeza", 0, (sign * .175, -.317, .751), (.05, .116, .088))
        wing.oval("Cabeza", 3, (sign * .205, -.334, .757), (.027, .068, .068))
        wing.oval("Cabeza", 5, (sign * .224, -.344, .759), (.029, .054, .055))
        wing.oval("Cabeza", 6, (sign * .244, -.365, .787), (.011, .016, .016), steps=8)
        wing.taper("Cabeza", 2, (sign * .08, -.17, .86), (sign * .09, .145, .8), .073, .057)
        for i in reversed(range(6)):
            wing.taper("Plumas" + suffix, (2, 1, 1, 0, 0, 0)[i],
                       (sign * .64, -.041 + .042 * i, .555 - i * .008),
                       (sign * (1.365 - .059 * i), .057 + .096 * i, .56 - i * .02), .078, .032, tip=.21)
        for i in range(5):
            wing.taper("Ala" + suffix, 0 if i % 2 == 0 else 1, (sign * (.18 + .1 * i), .004, .525),
                       (sign * (.38 + .12 * i), .429 + .032 * i, .443), .09, .031, tip=.43)
        wing.taper("Ala" + suffix, 1, (sign * .124, -.035, .555), (sign * .78, .075, .55), .18, .093, tip=.56)
        wing.taper("Ala" + suffix, 2, (sign * .18, -.131, .59), (sign * .711, -.064, .578), .069, .055)
    wing.attach(rig, palette)


def create(palette):
    scene = bpy.context.scene
    scene.frame_start, scene.frame_end, scene.render.fps, scene.render.fps_base = 1, 31, 30, 1.
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.
    rig = skeleton()
    plumage(rig, palette)
    rig.animation_data_create()

    def rotate(name, axis, angle, frame):
        bone = rig.pose.bones[name]
        rest = bone.bone.matrix_local.to_quaternion()
        bone.rotation_mode = "QUATERNION"
        bone.rotation_quaternion = rest.inverted() @ Quaternion(axis, angle) @ rest
        bone.keyframe_insert(data_path="rotation_quaternion", frame=frame)

    for clip in ("Saludo", "Aleteo"):
        action = bpy.data.actions.new(clip)
        action.use_fake_user = True
        rig.animation_data.action = action
        for frame in range(1, 32):
            phase = tau * (frame - 1) / 30
            wing = 2 * phase
            for side, suffix in ((1, ".L"), (-1, ".R")):
                rotate("Ala" + suffix, (0, 1, 0), -side * (.14 + .685 * sin(wing)), frame)
                rotate("Plumas" + suffix, (0, 1, 0), -side * (.38 * sin(wing - .84) - .12), frame)
            rotate("Cola", (1, 0, 0), .13 * sin(wing - .78), frame)
            rotate("Pecho", (1, 0, 0), .063 * sin(wing - .51), frame)
            rotate("Cabeza", (1, 0, 0), (-.28 * (1 - cos(phase)) if clip == "Saludo" else
                                          -.047 * sin(wing - .53)), frame)
            root = rig.pose.bones["Root"]
            root.location = root.bone.matrix_local.to_quaternion().inverted() @ Vector((0, 0, -.036 * sin(wing)))
            root.keyframe_insert(data_path="location", frame=frame)
        if hasattr(action, "layers"):
            curves = (curve for layer in action.layers for strip in layer.strips
                      for bag in strip.channelbags for curve in bag.fcurves)
        else:
            curves = action.fcurves
        for curve in curves:
            for point in curve.keyframe_points:
                point.interpolation = "LINEAR"
            curve.update()
    scene.frame_set(1)
