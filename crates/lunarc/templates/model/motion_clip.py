"""Select one Blender action or an explicit scene mix. Never change a saved file."""

import math
import re

import bpy
from mathutils import Matrix

import motion_measure as measure

BONE_PATH = re.compile(r'^pose\.bones\["((?:[^"\\]|\\.)*)"\]')


def channels(action):
    # Blender 4.4 introduced slotted actions. Iterating action.fcurves there
    # can silently analyze only the first slot.
    if hasattr(action, "layers"):
        return (curve for layer in action.layers for strip in layer.strips
                for bag in strip.channelbags for curve in bag.fcurves)
    return iter(action.fcurves)


def targets(action):
    return {bpy.utils.unescape_identifier(m.group(1)) for curve in channels(action)
            if not curve.mute and (m := BONE_PATH.match(curve.data_path))}


def armatures():
    return sorted((obj for obj in bpy.context.view_layer.objects if obj.type == "ARMATURE"),
                  key=lambda obj: obj.name)


def eligible(obj):
    return obj.visible_get() and not obj.hide_render


def catalog(scene):
    clips = []
    for action in sorted(bpy.data.actions, key=lambda a: a.name):
        names = targets(action)
        if names:
            lo, hi = action.frame_range
            clips.append({"name": action.name, "start": lo, "end": hi, "bones": len(names),
                          "slots": len(getattr(action, "slots", ())) or 1})
    rigs = []
    for obj in armatures():
        data = obj.animation_data
        rigs.append({"name": obj.name, "bones": len(obj.data.bones), "visible": eligible(obj),
                     "active": data.action.name if data and data.action else None,
                     "nla": len(data.nla_tracks) if data else 0})
    return {"ok": True, "mode": "list", "start": scene.frame_start, "end": scene.frame_end,
            "armatures": rigs, "clips": clips}


def choose(name):
    rigs = [obj for obj in armatures() if eligible(obj) and (not name or obj.name == name)]
    if len(rigs) != 1:
        raise ValueError("Elige un único objeto Armature visible con --armature NOMBRE. Consulta --list.")
    rig = rigs[0]
    if not rig.data.bones or len(rig.data.bones) > 1024:
        raise ValueError("Para esta revisión usa un esqueleto con entre 1 y 1024 huesos.")
    if rig.data.pose_position != "POSE":
        raise ValueError("Activa Pose Position en los datos del rig para evaluar la animación.")
    if rig.mode != "OBJECT":
        bpy.context.view_layer.objects.active = rig
        bpy.ops.object.mode_set(mode="OBJECT")
    return rig


def isolate(rig, name):
    matches = [a for a in bpy.data.actions if a.name == name]
    if len(matches) != 1 or not (bones := targets(matches[0])):
        raise ValueError("Elige una acción esquelética única con --action NOMBRE. Consulta --list.")
    action = matches[0]
    if len(getattr(action, "slots", ())) > 1:
        raise ValueError("La acción tiene varias ranuras. Usa --timeline o separa la del rig en una copia.")
    missing = sorted(bones.difference(rig.pose.bones.keys()))
    if missing:
        raise ValueError(f"La acción requiere el hueso {missing[0]!r}. Revisa el esqueleto con --armature.")
    data = rig.animation_data_create()
    # Do not inherit rotations from the previously active clip when
    # switching to a sparse action. Leave constraints and drivers in place.
    switching = data.action != action or (data.use_nla and len(data.nla_tracks))
    data.use_nla = False
    if switching:
        data.action = None
        for bone in rig.pose.bones:
            bone.matrix_basis = Matrix.Identity(4)
    data.action = action
    if hasattr(action, "slots") and action.slots:
        data.action_slot = action.slots[0]
    data.action_blend_type = "REPLACE"
    data.action_influence = 1.
    return action


def prepare(job, rig, scene):
    if job["timeline"]:
        name = scene.name
        lo, hi = scene.frame_start, scene.frame_end
    else:
        if not job["clip"]:
            raise ValueError("Elige --action NOMBRE o --timeline. Usa --list para ver las acciones.")
        action = isolate(rig, job["clip"])
        name = action.name
        lo, hi = action.frame_range
    lo, hi = math.floor(lo), math.ceil(hi)
    start, end = job["frames"] or (lo, hi)
    if start < lo or end > hi or not 0 <= start < end <= 1_048_574:
        raise ValueError(f"Usa dos fotogramas distintos dentro de {lo}–{hi} con inicio no negativo.")
    if end - start > 7200 or (end - start + 1) * len(rig.data.bones) > 1_000_000:
        raise ValueError("Recorta con --frames INICIO,FIN. Se revisan hasta 7200 intervalos y un millón de poses de hueso.")
    # Set both ends twice if needed. Blender clamps end against start.
    scene.frame_start = 0
    scene.frame_end = end
    scene.frame_start = start
    scene.frame_step = 1
    scene.use_preview_range = False
    if scene.render.frame_map_old != scene.render.frame_map_new:
        raise ValueError("El remapeo temporal de la escena cambia la duración. Hornea a tiempo real en una copia.")
    measure.moment(start)
    bpy.context.view_layer.update()
    return name, start, end
