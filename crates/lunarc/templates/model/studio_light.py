"""Render just the selected meshes in an isolated, neutral Cycles studio."""

import bpy
from mathutils import Vector


def clean_render(path):
    """Drop private text, EXIF and timestamps from our own freshly rendered PNG.

    Blender can record the absolute path of the open file even without visible
    stamps. Copy other chunks verbatim, including color profiles and IDAT.
    """
    raw = path.read_bytes()
    if not raw.startswith(b"\x89PNG\r\n\x1a\n"):
        raise ValueError("Blender no generó un PNG.")
    clean = bytearray(raw[:8])
    offset = 8
    while offset + 12 <= len(raw):
        end = offset + 12 + int.from_bytes(raw[offset:offset + 4], "big")
        if end > len(raw):
            break
        kind = raw[offset + 4:offset + 8]
        if kind not in (b"tEXt", b"zTXt", b"iTXt", b"eXIf", b"tIME"):
            clean.extend(raw[offset:end])
        if kind == b"IEND":
            path.write_bytes(clean)
            return
        offset = end
    raise ValueError("El PNG de Blender está incompleto.")


def place_copy(target, source, origin):
    """Preserve the full evaluated transform, including shear inherited from a parent."""
    # A new object's matrix_world is decomposed into rotation, scale and
    # translation during evaluation. An identity parent with an explicit
    # parent-inverse matrix keeps all affine terms and local texture coordinates.
    target.parent = origin
    target.matrix_parent_inverse = source.matrix_world
    target.color = source.color[:]
    target.pass_index = source.pass_index


def point(camera, target):
    camera.rotation_euler = (target - camera.location).to_track_quat("-Z", "Y").to_euler()


def light(scene, name, center, extent, direction, power, size, color):
    bulb = bpy.data.lights.new(name, "AREA")
    bulb.energy = power * extent ** 2
    bulb.shape = "DISK"
    bulb.size = size * extent
    bulb.color = color
    obj = bpy.data.objects.new(name, bulb)
    scene.collection.objects.link(obj)
    obj.location = center + extent * Vector(direction)
    point(obj, center)


def floor(scene, center, low, extent):
    mesh = bpy.data.meshes.new("Backdrop")
    mesh.from_pydata([(x * extent, y * extent, 0) for x, y in
                      [(-18, -18), (18, -18), (18, 18), (-18, 18)]], [], [(0, 1, 2, 3)])
    material = bpy.data.materials.new("Ceramic")
    material.diffuse_color = (0.58, 0.72, 0.78, 1)
    mesh.materials.append(material)
    obj = bpy.data.objects.new("Backdrop", mesh)
    scene.collection.objects.link(obj)
    obj.location = (center.x, center.y, low - extent * 0.0003)


def render(objects, output, view, resolution, transparent, samples, *, meters=1.0, frame=None):
    active = bpy.context.window.scene
    scene = bpy.data.scenes.new("Lunarc Preview")
    origin = bpy.data.objects.new("Lunarc Origin", None)
    scene.collection.objects.link(origin)
    # Evaluated geometry contains the current frame of rigs and modifiers.
    # Do not render the source scene's compositor, cameras or other collections.
    graph = bpy.context.evaluated_depsgraph_get()
    points = []
    for obj in objects:
        evaluated = obj.evaluated_get(graph)
        mesh = bpy.data.meshes.new_from_object(evaluated, preserve_all_data_layers=True, depsgraph=graph)
        for index, slot in enumerate(evaluated.material_slots):
            if slot.link == "OBJECT" and index < len(mesh.materials):
                mesh.materials[index] = slot.material
        copy = bpy.data.objects.new(obj.name, mesh)
        place_copy(copy, evaluated, origin)
        matrix = evaluated.matrix_world.copy()
        scene.collection.objects.link(copy)
        points.extend(matrix @ v.co for v in mesh.vertices)
    if not points:
        raise ValueError("No hay vértices visibles para la vista previa.")
    low = Vector(min(p[i] for p in points) for i in range(3))
    high = Vector(max(p[i] for p in points) for i in range(3))
    center = (low + high) / 2
    extent = max(high - low)
    if frame:
        center, extent = Vector(frame["center"]) / meters, frame["extent"] / meters
    if extent < 0.00001:
        raise ValueError("La geometría es demasiado pequeña para la vista previa.")

    lens = bpy.data.cameras.new("Preview")
    lens.type = "ORTHO"
    lens.clip_start, lens.clip_end = extent * 0.001, extent * 40
    camera = bpy.data.objects.new("Preview", lens)
    scene.collection.objects.link(camera)
    scene.camera = camera
    angle = 0.38 if high.z - low.z > 1.4 * max(high.x - low.x, high.y - low.y) else 0.62
    direction = {"iso": (0.69, -1, angle), "reverse": (-0.69, 1, angle),
                 "front": (0, -1, 0), "side": (1, 0, 0), "top": (0, 0, 1)}[view]
    camera.location = center + Vector(direction).normalized() * extent * 4
    point(camera, center)
    rotation = camera.rotation_euler.to_matrix()
    projected = [rotation.transposed() @ (p - center) for p in points]
    left, right = min(p.x for p in projected), max(p.x for p in projected)
    bottom, top = min(p.y for p in projected), max(p.y for p in projected)
    camera.location += rotation @ Vector(((left + right) / 2, (top + bottom) / 2, 0))
    lens.ortho_scale = max(right - left, top - bottom) * 1.21
    if frame:
        camera.location = Vector(frame["camera"]) / meters
        camera.rotation_euler = frame["rotation"]
        lens.ortho_scale = frame["scale"] / meters
    reference = {"center": list(center * meters), "extent": extent * meters,
                 "camera": list(camera.location * meters), "rotation": list(camera.rotation_euler),
                 "scale": lens.ortho_scale * meters}

    world = bpy.data.worlds.new("Softbox")
    world.use_nodes = True
    background = world.node_tree.nodes.get("Background")
    background.inputs[0].default_value = (0.75, 0.86, 1, 1)
    background.inputs[1].default_value = 0.42
    scene.world = world
    light(scene, "Key", center, extent, (-1.55, -1.9, 2.55), 260, 1.4, (1, 0.84, 0.68))
    light(scene, "Fill", center, extent, (1.75, -0.4, 1.55), 72, 1.75, (0.71, 0.86, 1))
    light(scene, "Rim", center, extent, (-0.1, 2.2, 1.8), 180, 1.2, (1, 0.92, 0.8))
    if not transparent and view in {"iso", "top"}:
        floor(scene, center, low.z, extent)

    scene.render.engine = "CYCLES"
    if scene.view_settings.view_transform == "AgX":
        scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = -0.55
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.max_bounces = 4
    scene.cycles.seed = 47
    # Some Linux distributions ship Cycles without OpenImageDenoise.
    try:
        import _cycles
        scene.cycles.use_denoising = bool(getattr(_cycles, "with_openimagedenoise", False))
    except ImportError:
        scene.cycles.use_denoising = False
    scene.cycles.filter_width = 2.0
    scene.render.resolution_x = scene.render.resolution_y = resolution
    scene.render.resolution_percentage = 100
    scene.render.film_transparent = transparent
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA" if transparent else "RGB"
    scene.render.filepath = str(output)
    scene.render.use_compositing = False
    scene.render.use_sequencer = False
    scene.render.use_stamp_filename = False
    try:
        bpy.context.window.scene = scene
        # Material nodes can still depend on the source timeline.
        scene.frame_set(active.frame_current, subframe=active.frame_subframe)
        bpy.ops.render.render(write_still=True, scene=scene.name)
        clean_render(output)
    finally:
        bpy.context.window.scene = active
        # Remove only the temporary copies. Never purge the user's data blocks.
        for obj in list(scene.objects):
            data, kind = obj.data, obj.type
            bpy.data.objects.remove(obj, do_unlink=True)
            if data and not data.users:
                {"MESH": bpy.data.meshes, "LIGHT": bpy.data.lights, "CAMERA": bpy.data.cameras}[kind].remove(data)
        bpy.data.scenes.remove(scene)
        bpy.data.worlds.remove(world)
    return reference
