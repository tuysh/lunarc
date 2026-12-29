"""A small navigable diorama. Each top-level collection can travel to Studio on its own."""

from math import atan, cos, pi, sin, tau

import bpy
from mathutils import Matrix, Vector

from examples import LIGHTHOUSE_STAIRS
from parts import Workshop


def marker(parent, name, center, dimensions, angle=0):
    empty = bpy.data.objects.new(name, None)
    empty.empty_display_type = "CUBE"
    empty.empty_display_size = 0.5
    empty.location = center
    empty.scale = dimensions
    empty.rotation_euler[1] = angle
    parent.objects.link(empty)
    return empty


def move_to_zone(child, zone, origin=(0, 0, 0), yaw=0, scale=1):
    scene = bpy.context.scene
    zone.children.link(child)
    scene.collection.children.unlink(child)
    transform = Matrix.Translation(origin) @ Matrix.Rotation(yaw, 4, "Z") @ Matrix.Scale(scale, 4)
    for obj in child.objects:
        # Bake the local rotation and scale, keeping the pivot editable.
        obj.location = transform @ obj.location
        obj.data.transform(transform.to_3x3().to_4x4())


def kit(palette):
    shop = Workshop(palette)
    shop.colors.update({
        "rock": "596481", "clay": "CD8155", "sand": "F8CF86", "grass": "84C45B",
        "leaf": "2C9171", "lime": "C8DB62", "sea": "269ABD", "surf": "BDEEE9",
        "deep": "14628F", "coast": "58D6C0", "fir": "19635D", "path": "FFF1BC",
    })
    return shop


def terrain(zone, palette, center, west):
    shop = kit(palette)
    x = center
    cliff = shop.part("Acantilado", "rock", 0.045)
    clay = shop.part("Estratos", "clay", 0.04)
    sand = shop.part("Arena", "sand", 0.04)
    meadow = shop.part("Pradera", "grass", 0.045)
    tree = shop.part("Troncos", "bark")
    pine = shop.part("Pinos", "fir")
    leaves = shop.part("Brotes", "leaf")
    flowers = shop.part("Flores", "lime")
    stones = shop.part("Camino", "path", 0.045)
    for part, start, end, r, top in [
        (cliff, -1.48, -0.45, 4.28, 4.12), (clay, -0.59, -0.02, 4.1, 3.95),
        (sand, -0.04, 0.16, 3.97, 4.05), (meadow, 0.15, 0.34, 4.01, 3.92),
    ]:
        part.beam((x, 0, start), (x, 0, end), r, 14, top, pi / 14)

    for i in range(15):
        a = tau * i / 15
        dx, dy = 3.91 * cos(a), 3.91 * sin(a)
        if abs(dy) > 1.2 or dx * x > 0:
            z = -0.11 + 0.19 * sin(i * 3.46)
            cliff.beam((x + dx, dy, -1.4), (x + dx, dy, z), 0.62, 6, 0.44, a)
            if i % 3 == 0:
                sand.beam((x + dx, dy, z - 0.02), (x + dx, dy, z + 0.09), 0.45, 6, 0.39, a)
        if abs(dy) > 1.33:
            for j in range(3):
                px, py = x + dx * 0.85 + j * 0.08, dy * 0.85
                part = flowers if j == 1 else leaves
                part.beam((px, py, 0.33), (px + (j - 1) * 0.2, py, 0.68 - j * 0.06),
                          0.099, 5, 0.009)
    for i in range(5 if west else 3):
        px = x + (1 if west else -1) * (3.45 - i * 0.65)
        py = 0.13 * sin(i * 3.7)
        stones.box((px, py, 0.354), (0.54, 1.2 - i % 2 * 0.22, 0.058), (0, 0, 0.09 * cos(i)))

    forest = [(-2.24, 1.54, 1.13), (-0.77, 2.64, 0.92), (1.42, 2.67, 0.67),
              (-2.98, -0.45, 0.73), (2.05, -2.28, 0.68)] if west else [
        (2.22, 1.57, 0.87), (2.73, -0.32, 0.59), (-2.2, 2.13, 0.62), (1.48, -2.53, 0.8)]
    for i, (dx, dy, size) in enumerate(forest):
        px, py = x + dx, dy
        tree.beam((px, py, 0.34), (px, py, 0.34 + 1.46 * size), 0.125 * size, 7, 0.09)
        for j in range(3):
            z = 0.34 + (0.49 + 0.55 * j) * size
            (pine if not j else leaves).beam((px, py, z), (px, py, z + 1.24 * size),
                                              (0.99 - 0.18 * j) * size, 7, 0.025, i + j)
    # A square crossing and two narrower strips approximate the grassy island without
    # turning the whole circular coast into an invisible wall.
    for i, (dy, width, depth) in enumerate([(0, 7.64, 3.3), (2.25, 5.5, 1.2), (-2.25, 5.5, 1.2),
                                          (3.08, 3.7, 0.46), (-3.08, 3.7, 0.46)]):
        marker(zone, f"COL_Suelo_{zone.name}_{i}", (x, dy, -0.24), (width, depth, 1.16))
    move_to_zone(shop.finish("Costa"), zone)


def sea(zone, palette):
    shop = kit(palette)
    deep = shop.part("Profundidad", "deep", 0.09)
    water = shop.part("Agua", "sea", 0.07)
    foam = shop.part("Olas", "surf", 0.013)
    coast = shop.part("Orillas", "coast", 0.03)
    red = shop.part("Boyas", "accent", 0.019)
    chalk = shop.part("Flotadores", "chalk", 0.011)
    deep.box((0, 0, -1.42), (26, 14, 1.05))
    water.box((0, 0, -0.92), (25.98, 13.98, 0.44))
    for side in (-1, 1):
        x = 7 * side
        coast.beam((x, 0, -0.8), (x, 0, -0.666), 5.13, 20)
        foam.beam((x, 0, -0.69), (x, 0, -0.635), 4.59, 28)
    for i in range(94):
        x, y = 12 * sin(i * 4.43), 6.44 * cos(i * 2.45)
        if (abs(x) - 7) ** 2 + y ** 2 > 24:
            foam.box((x, y, -0.65), (0.42 + 0.22 * cos(i), 0.078, 0.05), (0, 0, 0.085 * sin(i)))
    for x, y in [(-1.12, -4.1), (1.44, -5.06), (-0.57, 4.75)]:
        red.beam((x, y, -0.76), (x, y, -0.42), 0.27, 8, 0.18)
        chalk.beam((x, y, -0.43), (x, y, -0.25), 0.19, 8, 0.13)
        red.beam((x, y, -0.25), (x, y, -0.12), 0.13, 8, 0.09)
    move_to_zone(shop.finish("Mar"), zone)


def create(palette, lighthouse, bridge, crate):
    scene = bpy.context.scene
    west, crossing, east, coast = [bpy.data.collections.new(n) for n in
                                   ("01 Partida", "02 Puente", "03 Faro", "04 Bahía")]
    for zone in (west, crossing, east, coast):
        scene.collection.children.link(zone)

    terrain(west, palette, -7, True)
    terrain(east, palette, 7, False)
    sea(coast, palette)
    x, y, ground = 7.4, 0.06, 0.34
    move_to_zone(lighthouse(Workshop(palette)), east, (x, y, ground), -pi / 2)
    tower_width = 2.5
    marker(east, "COL_Torre", (x, y, ground + 3.4), (tower_width, tower_width, 6.8))
    for i, (offset, z, width, depth, height) in enumerate(LIGHTHOUSE_STAIRS):
        # The quarter turn maps the prop's local Y to world X. Fill down
        # to the ground and continue under the closed door up to the tower.
        front = x + offset - depth / 2
        back = x - tower_width / 2 if i == len(LIGHTHOUSE_STAIRS) - 1 else front + depth
        rise = z + height / 2
        marker(east, f"COL_Peldaño_{i}", ((front + back) / 2, y, ground + rise / 2),
               (back - front, width, rise))

    move_to_zone(bridge(Workshop(palette)), crossing)
    for i in range(-4, 5):
        x = i * 0.72
        surface = 0.31 + 0.54 * (1 - (x / 3.2) ** 2)
        marker(crossing, f"COL_Puente_{i + 4}", (x, 0, surface - 0.035),
               (0.765, 1.91, 0.21), atan(0.105 * x))
    for side in (-1, 1):
        marker(crossing, f"COL_Baranda_{side}", (0, side, 1.05), (6.42, 0.11, 1.32))

    for i, (x, y, size, angle) in enumerate([(-7.32, -1.96, 0.81, 0.2), (-8.75, -1.54, 0.58, -0.28)]):
        move_to_zone(crate(Workshop(palette)), west, (x, y, 0.34), angle, size)
        box = marker(west, f"COL_Caja_{i}", (x, y, 0.34 + 0.74 * size), (1.96 * size, 1.65 * size, 1.48 * size))
        box.rotation_euler[2] = angle
    start = marker(west, "SPAWN_Salida", (-7.6, 0.04, 0.36), (1.44, 1.44, 0.044))
    start.rotation_euler[2] = -pi / 2
    bpy.context.view_layer.update()
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                view = area.spaces.active
                view.overlay.show_extras = False
                view.region_3d.view_location = (0, 0, 1.8)
                view.region_3d.view_distance = 31
                view.region_3d.view_rotation = Vector((0.42, 1, -0.54)).to_track_quat("-Z", "Y")
