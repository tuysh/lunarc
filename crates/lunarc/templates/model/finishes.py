"""Editable coastal finishes that exercise the static-map baking workflow."""

import bpy

from parts import linear

# Name, texture scale in generated space, roughness range, bump distance in meters.
RECIPES = {
    "01 Base": ("Esmalte de la base", (8, 8, 8), (0.30, 0.60), 0.004),
    "01 Cuerpo": ("Madera de cedro", (1.8, 5, 14), (0.49, 0.78), 0.009),
    "02 Tablas claras": ("Roble al sol", (28, 2, 7), (0.39, 0.74), 0.012),
    "03 Tablas oscuras": ("Tablas salinas", (24, 1.6, 8), (0.46, 0.81), 0.010),
    "07 Puerta": ("Vetas de nogal", (3, 9, 1.5), (0.36, 0.71), 0.008),
    "03 Torre": ("Estuco del faro", (8, 8, 16), (0.57, 0.90), 0.014),
    "04 Franjas": ("Pintura marina", (6, 6, 9), (0.31, 0.66), 0.004),
    "Agua": ("Mareas", (5, 8, 1), (0.14, 0.39), 0.055),
}


def finish(obj, recipe):
    name, scale, roughness, distance = recipe
    material = obj.data.materials[0].copy()
    obj.data.materials[0] = material
    material.name = name
    tree = material.node_tree
    shader = tree.nodes.get("Principled BSDF")
    color = tuple(shader.inputs["Base Color"].default_value)

    def node(kind, label, x, y):
        item = tree.nodes.new("ShaderNode" + kind)
        item.label = label
        item.location = (x, y)
        return item

    coord = node("TexCoord", "Coordenadas locales", -1260, 160)
    direction = node("VectorMath", "Dirección y tamaño", -1050, 160)
    direction.operation = "MULTIPLY"
    direction.inputs[1].default_value = scale
    tree.links.new(coord.outputs["Generated"], direction.inputs[0])
    noise = node("TexNoise", name, -820, 160)
    noise.inputs["Scale"].default_value = 1.0
    noise.inputs["Detail"].default_value = 3
    noise.inputs["Roughness"].default_value = 0.63
    noise.inputs["Distortion"].default_value = 0.36
    tree.links.new(direction.outputs[0], noise.inputs["Vector"])

    ramp = node("ValToRGB", "Tonos", -545, 320)
    tree.links.new(noise.outputs["Fac"], ramp.inputs[0])
    low, high = ramp.color_ramp.elements
    low.position, high.position = 0.30, 0.70
    middle = ramp.color_ramp.elements.new(0.51)
    if obj.name == "Agua":
        low.color, middle.color, high.color = linear("12649D"), linear("20A2C1"), linear("7EE5DA")
    else:
        # Keep the selected palette visible under the wood grain and paint.
        dark = 0.59 if name.startswith("Estuco") else 0.40
        low.color = tuple(v * dark for v in color[:3]) + (1.0,)
        middle.color = color
        high.color = tuple(v + (1 - v) * 0.22 for v in color[:3]) + (1.0,)
    tree.links.new(ramp.outputs["Color"], shader.inputs["Base Color"])
    scalar = node("MapRange", "Rugosidad", -510, -4)
    scalar.inputs["To Min"].default_value, scalar.inputs["To Max"].default_value = roughness
    tree.links.new(noise.outputs["Fac"], scalar.inputs["Value"])
    tree.links.new(scalar.outputs["Result"], shader.inputs["Roughness"])
    bump = node("Bump", "Relieve fino", -465, -315)
    bump.inputs["Distance"].default_value = distance
    bump.inputs["Strength"].default_value = 0.4
    tree.links.new(noise.outputs["Fac"], bump.inputs["Height"])
    tree.links.new(bump.outputs["Normal"], shader.inputs["Normal"])


def apply():
    count = 0
    for obj in bpy.context.scene.objects:
        recipe = RECIPES.get(obj.name.partition(".")[0])
        if obj.type == "MESH" and recipe:
            finish(obj, recipe)
            count += 1
    return count
