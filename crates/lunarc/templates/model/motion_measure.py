"""Compare bone frames and deformed points, independent of a file's bind axes."""

import math

import bpy
from mathutils.kdtree import KDTree


def moment(frame):
    whole = math.floor(frame)
    bpy.context.scene.frame_set(whole, subframe=frame - whole)


def rate():
    settings = bpy.context.scene.render
    return settings.fps / settings.fps_base


def unit():
    settings = bpy.context.scene.unit_settings
    return settings.scale_length if settings.system != "NONE" else 1.


def location(matrix):
    return matrix.translation * unit()


def degrees(a, b):
    # The relative quaternion avoids acos(dot) precision loss near 1.
    delta = a.rotation_difference(b)
    return math.degrees(2 * math.atan2(math.hypot(delta.x, delta.y, delta.z), abs(delta.w)))


def frames(start, end):
    # Bound animation costs. Keep integer samples and their immediate half
    # frames separate so interpolation drift is not hidden by exact keys.
    span = end - start
    keys = {round(span * k / min(span, 120)) for k in range(min(span, 120) + 1)}
    keys.update(round(span * n / 8) for n in range(9))
    return sorted(keys | {k + .5 for k in keys if k < span})


def deformed(graph, meshes):
    points = []
    for obj in meshes:
        visible = obj.evaluated_get(graph)
        world = visible.matrix_world
        scale = unit()
        if len(points) + len(visible.data.vertices) > 150_000:
            raise ValueError("La muestra supera 150 000 vértices. Usa una copia más pequeña.")
        points.extend((world @ v.co) * scale for v in visible.data.vertices)
    if any(not math.isfinite(v) for p in points for v in p):
        raise ValueError("La malla contiene posiciones no finitas.")
    return points


def observe(rig, meshes, first, span, offsets):
    # A bone can be reoriented by an importer. Compare its world pivot and
    # the rotation it applies relative to the original world rest frame.
    moment(first)
    base = rig.matrix_world.copy()
    bind = {bone.name: base @ bone.matrix_local for bone in rig.data.bones}
    rest = {name: location(b) for name, b in bind.items()}
    joints, points, scales = {}, {}, set()
    shape_frames = {round(span * i / 8) for i in range(9)}
    for offset in offsets:
        moment(first + offset)
        graph = bpy.context.evaluated_depsgraph_get()
        evaluated = rig.evaluated_get(graph)
        pose = joints[offset] = {}
        for bone in evaluated.pose.bones:
            matrix = evaluated.matrix_world @ bone.matrix
            delta = matrix @ bind[bone.name].inverted()
            if any(not math.isfinite(v) for row in delta for v in row):
                raise ValueError("Transformación no finita en la pose. Revisa curvas y escalas.")
            if max(abs(v - 1.) for v in delta.to_scale()) > .0005:
                scales.add(bone.name)
            pose[bone.name] = location(matrix), delta.to_quaternion().normalized()
        if meshes and offset in shape_frames:
            points[offset] = deformed(graph, meshes)
    return {"joints": joints, "rest": rest, "points": points, "scales": sorted(scales)}


def peak(first, second, records=None, frame=None):
    peak_mm = peak_deg = 0.
    joint_mm = joint_deg = 0
    for index, name in enumerate(first, 1):
        a, qa = first[name]
        b, qb = second[name]
        distance = (a - b).length * 1000
        angle = degrees(qa, qb)
        if records is not None:
            record = records[name]
            if distance > record["mm"]:
                record["frameMm"], record["mm"] = frame, distance
            if angle > record["degrees"]:
                record["frameDegrees"], record["degrees"] = frame, angle
        if distance > peak_mm:
            peak_mm, joint_mm = distance, index
        if angle > peak_deg:
            peak_deg, joint_deg = angle, index
    return {"mm": round(peak_mm, 5), "degrees": round(peak_deg, 5),
            "jointMm": joint_mm, "jointDegrees": joint_deg}


def trajectory(poses, root):
    first, last = poses[min(poses)], poses[max(poses)]
    path = [pose[root][0] - first[root][0] for pose in poses.values()]
    return {
        "closure": peak(first, last),
        "path": {
            "horizontalMm": round(max(math.hypot(p.x, p.y) for p in path) * 1000, 5),
            "verticalMm": round(max(abs(p.z) for p in path) * 1000, 5),
            "endMm": round(path[-1].length * 1000, 5),
        },
    }


def distance(a, b):
    # Hard edges and seams split vertices on export. Use nearest positions
    # in both directions rather than assuming the indices still match.
    if not a or not b:
        raise ValueError("No se encontró la malla deformada.")
    tree = KDTree(len(b))
    for i, point in enumerate(b):
        tree.insert(point, i)
    tree.balance()
    count = min(len(a), 1024)
    return 1000 * max(tree.find(a[i * len(a) // count])[2] for i in range(count))


def compare(source, imported, first):
    keys = {"mm": 0., "degrees": 0., "frameMm": first, "frameDegrees": first,
            "jointMm": 0, "jointDegrees": 0}
    mid = dict(keys)
    joints = {name: {"mm": 0., "degrees": 0., "frameMm": first, "frameDegrees": first}
              for name in source["rest"]}
    for t, pose in source["joints"].items():
        error = peak(pose, imported["joints"][t], joints, first + t)
        record = mid if t % 1 else keys
        for metric, label in (("mm", "Mm"), ("degrees", "Degrees")):
            if error[metric] > record[metric]:
                record[metric] = error[metric]
                record["frame" + label] = first + t
                record["joint" + label] = error["joint" + label]
    mesh_error = 0.
    mesh_frame = first
    for t, a in source["points"].items():
        b = imported["points"][t]
        delta = max(distance(a, b), distance(b, a))
        if delta > mesh_error:
            mesh_error, mesh_frame = delta, first + t
    rest = max((point - imported["rest"][name]).length for name, point in source["rest"].items())
    for record in joints.values():
        record["mm"] = round(record["mm"], 5)
        record["degrees"] = round(record["degrees"], 5)
    return {"joints": joints, "frames": keys, "between": mid, "restMm": round(1000 * rest, 5),
            "surfaceMm": round(mesh_error, 5) if source["points"] else None,
            "surfaceFrame": mesh_frame, "surfaceSamples": len(source["points"])}
