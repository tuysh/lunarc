"""Original game props for the Lunarc workshop. +Z is up and -Y faces the camera."""

from math import cos, pi, sin, tau

from parts import Workshop

# Local Y, Z, width, depth and height. The landing has its own dimensions.
# Share its true front edge and top with the island colliders.
LIGHTHOUSE_STAIRS = (
    (-2.46, 0.12, 1.42, 0.38, 0.24),
    (-2.14, 0.24, 1.42, 0.38, 0.48),
    (-1.82, 0.36, 1.42, 0.38, 0.72),
    (-1.59, 0.875, 1.23, 0.41, 0.33),
)


def around(angle, radius, z):
    return (radius * sin(angle), -radius * cos(angle), z)


def lighthouse(shop):
    stone = shop.part("01 Basamento", "iron", 0.035, (0, 0, 0))
    stone.tier(0, 0.28, 2.27, 2.22).tier(0.28, 0.34, 2.04, 1.96)
    stone.tier(0.58, 0.28, 1.56, 1.50)
    base = shop.part("02 Escalinata", "stone", 0.022)
    base.tier(0.28, 0.08, 2.12).tier(0.58, 0.12, 2.05).tier(0.82, 0.13, 1.57)
    for y, z, width, depth, height in LIGHTHOUSE_STAIRS:
        base.box((0, y, z), (width, depth, height))
    chalk = shop.part("03 Torre", "chalk", 0.012, (0, 0, 0))
    stripe = shop.part("04 Franjas", "accent", 0.012)
    # The horizontal bands share an exact taper and finish below the balcony.
    def radius(z):
        return 1.52 - 0.099 * z

    heights = (0.95, 2.73, 3.69, 4.68, 5.66, 6.40)
    for i, (z, end) in enumerate(zip(heights, heights[1:])):
        part = stripe if i % 2 else chalk
        part.tier(z, end - z, radius(z), radius(end))
    chalk.tier(6.38, 0.31, 0.90, 1.14)
    teal = shop.part("05 Molduras", "trim", 0.018)
    teal.tier(0.94, 0.09, 1.48).tier(6.17, 0.12, 1.03).tier(6.66, 0.18, 1.35)
    brass = shop.part("06 Herrajes de latón", "gold", 0.008)
    brass.tier(6.81, 0.065, 1.36).tier(0.99, 0.045, 1.49)
    # An arch and recessed wooden door, with a brass handle on the right.
    teal.box((0, -1.29, 1.56), (0.96, 0.27, 1.08))
    teal.beam((0, -1.13, 2.05), (0, -1.43, 2.05), 0.48, 16)
    door = shop.part("07 Puerta", "plank", 0.014, (-0.39, -1.43, 1.04))
    for i in range(-2, 3):
        x = i * 0.149
        h = 1.01 + (0.37 ** 2 - x ** 2) ** 0.5
        door.box((x, -1.444, 1.04 + h / 2), (0.144, 0.065, h))
    for z in (1.21, 1.94):
        teal.box((-0.22, -1.49, z), (0.33, 0.05, 0.08))
    brass.beam((0.22, -1.48, 1.56), (0.22, -1.58, 1.56), 0.071)
    glass = shop.part("08 Ojos de buey", "glass", 0.009)
    for angle, z in [(pi / 2, 1.9), (0, 4.16), (pi / 2, 4.16),
                     (pi, 4.16), (-pi / 2, 4.16), (0, 5.92)]:
        r = radius(z) * cos(pi / 12)
        size = 0.186 if z > 5 else 0.302
        for part, depth, width in [(teal, 0.07, 1.05), (brass, 0.11, 0.88), (glass, 0.14, 0.68)]:
            part.beam(around(angle, r - 0.065, z), around(angle, r + depth, z), size * width, 16)
    rail = shop.part("09 Barandilla", "ink")
    for i in range(12):
        a, b = i * tau / 12 + pi / 12, (i + 1) * tau / 12 + pi / 12
        rail.beam(around(a, 1.27, 6.87), around(a, 1.27, 7.42), 0.032)
        rail.beam(around(a, 1.27, 7.13), around(b, 1.27, 7.13), 0.016)
        brass.beam(around(a, 1.27, 7.42), around(b, 1.27, 7.42), 0.037)
    teal.tier(6.87, 0.29, 0.82, 0.78).tier(7.13, 0.07, 0.84)
    lamp = shop.part("10 Linterna", "light", 0.008)
    lamp.tier(7.2, 0.99, 0.683, sides=8)
    for i in range(8):
        a = pi / 8 + i * pi / 4
        rail.beam(around(a, 0.688, 7.17), around(a, 0.688, 8.20), 0.052)
    brass.tier(7.21, 0.06, 0.745, sides=8).tier(8.09, 0.07, 0.75, sides=8)
    teal.tier(8.16, 0.13, 1.01, 1.025)
    roof = shop.part("11 Tejado de cobre", "roof", 0.014)
    roof.tier(8.28, 0.16, 1.08, 0.76).tier(8.44, 0.43, 0.76, 0.28)
    roof.tier(8.87, 0.14, 0.28, 0.19)
    brass.tier(8.99, 0.095, 0.24).tier(9.08, 0.87, 0.044, 0.031)
    brass.tier(9.95, 0.12, 0.063, 0.02)
    flag = shop.part("12 Banderín", "accent", 0, (0, 0, 9.68))
    flag.add([(x, y + side, z) for side in (-0.014, 0.014)
              for x, y, z in [(0, 0, 9.42), (1.26, 0, 9.64), (0, 0, 9.86)]],
             [(0, 1, 2), (3, 5, 4), (0, 3, 4, 1), (1, 4, 5, 2), (2, 5, 3, 0)])
    return shop.finish("Lighthouse")


def bridge(shop):
    timber = shop.part("01 Travesaños", "bark", 0.016, (0, 0, 0))
    oak = shop.part("02 Tablas claras", "oak", 0.014)
    plank = shop.part("03 Tablas oscuras", "plank", 0.018)
    posts = shop.part("04 Postes", "trim", 0.015)
    caps = shop.part("05 Remates", "roof", 0.013)
    gold = shop.part("06 Anillos de latón", "gold", 0.008)
    cords = shop.part("07 Cuerdas", "rope")
    flags = shop.part("08 Banderines", "accent")
    fittings = shop.part("09 Clavijas", "iron")
    stone = shop.part("10 Pilares de piedra", "stone", 0.025)

    def deck(x):
        return 0.31 + 0.54 * (1 - (x / 3.2) ** 2)

    for i in range(-8, 9):
        x = i * 0.39
        angle = 0.105 * x
        surface = deck(x)
        length = 1.94 + 0.07 * cos(i * 13.4)
        (plank if i % 3 == 0 else oak).box((x, 0, surface), (0.38, length, 0.135), (0, angle, 0))
        for side in (-1, 1):
            y = side * 0.68
            timber.box((x, y, surface - 0.15), (0.42, 0.19, 0.18), (0, angle, 0))
            fittings.beam((x, y, surface + 0.06), (x, y, surface + 0.085), 0.028, 6)
    for side in (-1, 1):
        y = side * 1.015
        for x in (-3.12, 0, 3.12):
            h = deck(x)
            bottom = h - 0.4 if x == 0 else 0
            top = h + 1.24
            posts.beam((x, y, bottom), (x, y, top), 0.129)
            caps.beam((x, y, top - 0.06), (x, y, top + 0.09), 0.158, 8, 0.10)
            gold.beam((x, y, top + 0.09), (x, y, top + 0.16), 0.076, 8, 0.039)
            for j in (0, 0.087, 0.52):
                cords.beam((x, y, h + 0.51 + j), (x, y, h + 0.58 + j), 0.145, 10)
            gold.beam((x, y, top - 0.1), (x, y, top - 0.04), 0.155)
            if x:
                stone.box((x, y, 0.12), (0.39, 0.38, 0.24))
        for start in (-3.12, 0):
            for rail in (0.58, 1.08):
                last = None
                for i in range(13):
                    t = i / 12
                    x = start + t * 3.12
                    z = deck(x) + rail - 0.29 * sin(pi * t)
                    point = (x, y, z)
                    if last:
                        cords.beam(last, point, 0.031, 7)
                    last = point
                    if rail < 1 and i % 3 == 0 and i not in (0, 12):
                        cords.beam(point, (x, y, z + 0.5), 0.023, 6)
                        if i == 6:
                            flags.add([(x + dx, y + side * dy, z + dz)
                                       for dy in (0.034, 0.058)
                                       for dx, dz in [(-0.14, 0.5), (0.14, 0.5), (0, 0.17)]],
                                      [(0, 1, 2), (3, 5, 4), (0, 3, 4, 1),
                                       (1, 4, 5, 2), (2, 5, 3, 0)])
    timber.box((0, 0, deck(0) - 0.27), (0.28, 2.33, 0.18))
    return shop.finish("Bridge")


def crate(shop):
    box = shop.part("01 Cuerpo", "plank", 0.025, (0, 0, 0))
    wood = shop.part("02 Listones", "oak", 0.01)
    frame = shop.part("03 Marco", "trim", 0.016)
    edge = shop.part("04 Refuerzos", "roof", 0.005)
    brass = shop.part("05 Remaches", "gold", 0.006)
    iron = shop.part("06 Cierre", "iron", 0.01)
    emblem = shop.part("07 Brújula", "pearl", 0.003)
    accent = shop.part("08 Norte", "accent", 0.006)
    rope = shop.part("09 Asas", "rope")
    box.box((0, 0, 0.72), (1.82, 1.42, 1.38))
    for x in (-0.75, -0.25, 0.25, 0.75):
        wood.box((x, 0, 1.422), (0.477, 1.42, 0.064))
    for i in range(7):
        x = (i - 3) * 0.247
        for side in (-1, 1):
            wood.box((x, side * 0.711, 0.72), (0.23, 0.06, 1.28))
    for side in (-1, 1):
        for z in (0.08, 1.38):
            frame.box((0, side * 0.753, z), (1.98, 0.122, 0.16))
            frame.box((side * 0.935, 0, z), (0.12, 1.45, 0.16))
        for x in (-0.82, 0.82):
            edge.box((x, side * 0.77, 0.73), (0.18, 0.14, 1.46))
            for z in (0.085, 0.27, 1.19, 1.38):
                brass.beam((x, side * 0.837, z), (x, side * 0.87, z), 0.04)
        edge.box((side * 0.82, 0, 1.455), (0.18, 1.55, 0.082))
        for y in (-0.47, 0.47):
            frame.box((side * 0.933, y, 0.73), (0.1, 0.17, 1.21))
            brass.beam((side * 0.95, y, 0.89), (side * 1.016, y, 0.89), 0.093)
        last = None
        for i in range(11):
            y = 0.47 * (i / 5 - 1)
            a = sin(pi * i / 10)
            point = (side * (1.016 + 0.084 * a), y, 0.89 - 0.245 * a)
            if last:
                rope.beam(last, point, 0.051, 8)
            last = point
        iron.box((0, side * 0.82, 1.33), (0.22, 0.07, 0.27))
        brass.box((0, side * 0.864, 1.31), (0.102, 0.039, 0.13))
        # Inlaid compass rose on both faces.
        frame.beam((0, side * 0.73, 0.68), (0, side * 0.786, 0.68), 0.412, 16)
        brass.beam((0, side * 0.785, 0.68), (0, side * 0.807, 0.68), 0.371, 16)
        edge.beam((0, side * 0.805, 0.68), (0, side * 0.825, 0.68), 0.33, 16)
        for i in range(4):
            angle = i * pi / 2 + 0.32
            (accent if not i else emblem).add([
                (sin(angle) * length + cos(angle) * width, side * y,
                 0.68 + cos(angle) * length - sin(angle) * width)
                for y in (0.827, 0.855)
                for length, width in ((0.031, -0.078), (0.3, 0), (0.031, 0.078))
            ], [(0, 1, 2), (3, 5, 4), (0, 3, 4, 1), (1, 4, 5, 2), (2, 5, 3, 0)])
        brass.beam((0, side * 0.844, 0.68), (0, side * 0.876, 0.68), 0.066, 12)
    return shop.finish("Crate")


def create(template, palette):
    if template == "bird":
        import bird
        return bird.create(palette)
    if template == "calibration":
        import calibration
        return calibration.create(palette)
    if template == "island":
        import island
        return island.create(palette, lighthouse, bridge, crate)
    builders = {"lighthouse": lighthouse, "crate": crate, "bridge": bridge}
    builders[template](Workshop(palette))
