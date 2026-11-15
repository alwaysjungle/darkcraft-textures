"""Charming Castle from the CL01 image (castle silhouette assembly): a ruined fairy-tale castle
on a rock crag, routed the Bloodborne way.

Route (Bloodborne principles: one hub lamp, a main loop that opens a shortcut back to it,
vertical progression with the landmark always in view, an optional path that pays off with a
second shortcut, three lamps, two bosses):
  bastion start -> two-arch viaduct -> LOWER COURT (lamp 1; its gatehouse is barred from the far
  side) -> double grand stair up the retaining wall -> gabled HOUSE TERRACE (alleys, a house to
  walk through) -> stair onto the two-tier ARCADE deck -> INNER COURT gardens (the gatehouse
  lever: shortcut down to lamp 1) -> round WATCHTOWER beside it -> stair to the CHAPEL terrace
  (lamp 2; boss 1 in the nave) -> KEEP terrace -> up through the BROKEN CROWN (lamp 3 at its
  foot; final boss on the top floor). Optional: the long WEST CLIFF STAIR from the bastion to
  the conical tower, whose gate opens from the keep side (shortcut 2).

Writes level JSON in the levelimport schema: kit_catalog (box / cylinder / cone / extrude /
gable parts; material "AIR" carves), pieces, zones, rooms, markers, lights, and CL46 = the crag
heightfield. Metres, +Y up, south = +Z, yaw degrees.
Run: python levels/castle_gen.py  ->  levels/castle_cl01.json
"""
import json
import math
import random

random.seed(11)
kits, kit_ids, pieces, zones, rooms, markers, lights = {}, {}, [], [], [], [], []

STONE, PALE, PAVE, PLASTER, BRICK, SLATE, OAK, IRON, MOSS, AIR = "MT01", "MT02", "MT05", "MT04", "MT07", "MT10", "MT11", "MT12", "MT06", "AIR"


# ---------------------------------------------------------------- parts and placement
def B(cx, cy, cz, sx, sy, sz, mt=STONE):
    return {"shape": "box", "center": [cx, cy, cz], "size": [sx, sy, sz], "material": mt}


def CYL(cx, cy, cz, r, h, mt=STONE):
    return {"shape": "cylinder", "center": [cx, cy, cz], "radius": r, "height": h, "material": mt}


def CONE(cx, cy, cz, r, h, mt=SLATE):
    return {"shape": "cone", "center": [cx, cy, cz], "radius": r, "height": h, "material": mt}


def EXT(poly, depth, mt=AIR):
    return {"shape": "extrude", "polygon": [[round(x, 3), round(y, 3)] for x, y in poly], "depth": depth, "material": mt}


def GAB(w, l, rise, mt=SLATE):
    return {"shape": "gable", "width": w, "length": l, "rise": rise, "thickness": 0.5, "material": mt}


def kit(name, parts):
    key = json.dumps(parts, sort_keys=True)
    if key not in kit_ids:
        kid = f"K{len(kit_ids) + 1:04d}"
        kit_ids[key] = kid
        kits[kid] = {"id": kid, "name": name, "parts": parts}
    return kit_ids[key]


def place(zone, name, parts, x, y, z, rot=0.0):
    pieces.append({"id": f"P{len(pieces) + 1:05d}", "kit": kit(name, parts), "zone": zone, "pos": [x, y, z], "rot_y_deg": round(rot, 3), "scale": 1.0, "material_overrides": {}, "damage_state": 0})


def zone(zid, x0, x1, y0, y1, z0, z1):
    zones.append({"id": zid, "bounds_min": [x0, y0, z0], "bounds_max": [x1, y1, z1]})


def along(x0, z0, x1, z1):
    """Length, midpoint and yaw that turns local +X onto the segment."""
    dx, dz = x1 - x0, z1 - z0
    return math.hypot(dx, dz), (x0 + x1) / 2, (z0 + z1) / 2, math.degrees(math.atan2(-dz, dx))


def arch_poly(w, spring, y0=0.0, pointed=False, n=10):
    """An opening in local XY: straight jambs from y0 to `spring`, then a round (or pointed) head."""
    pts = [(-w / 2, y0), (w / 2, y0)]
    r = w / 2
    for i in range(n + 1):
        a = math.pi * i / n
        if pointed:
            # two arcs of radius w meeting at the crown
            t = i / n
            x = w / 2 - w * t
            k = 1 - abs(2 * t - 1)
            y = spring + w * 0.85 * math.sin(math.pi / 2 * k) if True else 0
            pts.append((x, spring + (y - spring)))
        else:
            pts.append((r * math.cos(a), spring + r * math.sin(a)))
    return pts


# ---------------------------------------------------------------- builders
def wall(zn, x0, z0, x1, z1, y0, h, t=2.0, mt=STONE, cren=False, holes=()):
    """A straight wall; `holes` are (u, width, y, height) openings along it (u from its start)."""
    L, mx, mz, rot = along(x0, z0, x1, z1)
    parts = [B(0, h / 2, 0, L, h, t, mt)]
    for u, w, hy, hh in holes:
        parts.append(B(u - L / 2, hy + hh / 2, 0, w, hh, t + 1, AIR))
    if cren:
        n = int(L // 2.5)
        for i in range(n):
            parts.append(B(-L / 2 + (i + 0.5) * L / n, h + 0.75, 0, 1.2, 1.5, t, mt))
    place(zn, "Wall", parts, mx, y0, mz, rot)


def buttresses(zn, x0, z0, x1, z1, y0, h, out, every=9.0, mt=STONE):
    """Stepped buttresses on a wall face; `out` = which side (+1/-1 along the wall normal)."""
    L, mx, mz, rot = along(x0, z0, x1, z1)
    n = max(1, int(L // every))
    for i in range(n + 1):
        u = -L / 2 + L * i / n
        parts = [B(u, h * 0.4, out * 1.8, 2.2, h * 0.8, 2.0, mt), B(u, h * 0.85, out * 1.3, 2.0, h * 0.3, 1.2, mt)]
        place(zn, "Buttress", parts, mx, y0, mz, rot)


def floor(zn, x0, x1, z0, z1, y, mt=PAVE, holes=()):
    """Paving slab (top at y) over a rect minus hole rects (x0, x1, z0, z1)."""
    xs = sorted({x0, x1, *[c for h in holes for c in (h[0], h[1]) if x0 < c < x1]})
    zs = sorted({z0, z1, *[c for h in holes for c in (h[2], h[3]) if z0 < c < z1]})
    for i in range(len(xs) - 1):
        for j in range(len(zs) - 1):
            cx, cz = (xs[i] + xs[i + 1]) / 2, (zs[j] + zs[j + 1]) / 2
            if any(h[0] <= cx <= h[1] and h[2] <= cz <= h[3] for h in holes):
                continue
            w, d = xs[i + 1] - xs[i], zs[j + 1] - zs[j]
            place(zn, "Floor", [B(0, -0.25, 0, w, 0.5, d, mt)], cx, y, cz)


def terrace(zn, x0, x1, z0, z1, y, depth, sides="nsew", parapet=1.2, gaps=None, holes=()):
    """A level terrace: paving, retaining walls `depth` m down on the listed sides, parapets."""
    gaps = gaps or {}
    floor(zn, x0, x1, z0, z1, y, holes=holes)
    edges = {"n": (x0, z0, x1, z0), "s": (x1, z1, x0, z1), "w": (x0, z1, x0, z0), "e": (x1, z0, x1, z1)}
    for s in sides:
        ax, az, bx, bz = edges[s]
        L = math.hypot(bx - ax, bz - az)
        wall(zn, ax, az, bx, bz, y - depth, depth + parapet, 2.0, holes=[(u, w, depth - 1, parapet + 3) for u, w in gaps.get(s, [])])


def stair(zn, x, z, y0, rise, dirx, dirz, width=4.0, guard=True, mt=PAVE):
    """A straight flight from its foot (x, z, y0) climbing `rise` m along (dirx, dirz):
    0.5 m risers, 1 m goings (27 deg), with stringer walls."""
    n = int(round(rise / 0.5))
    run = n * 1.0
    rot = math.degrees(math.atan2(-dirx, -dirz))  # local -Z onto the climb
    parts = []
    for k in range(n):
        parts.append(B(0, (k + 1) * 0.25, run / 2 - (k + 0.5), width, (k + 1) * 0.5, 1.0, mt))
    if guard:
        for sx in (-1, 1):
            for k in range(0, n, 2):
                parts.append(B(sx * (width / 2 + 0.5), (k + 1) * 0.5 / 2 + 0.6, run / 2 - (k + 1), 1.0, (k + 1) * 0.5 + 1.2, 2.0, STONE))
    cx, cz = x + dirx * run / 2, z + dirz * run / 2
    place(zn, "Straight_flight", parts, cx, y0, cz, rot)
    return x + dirx * run, z + dirz * run, y0 + rise


def landing(zn, x0, x1, z0, z1, y, support=8.0):
    place(zn, "Floor", [B(0, -0.25, 0, x1 - x0, 0.5, z1 - z0, PAVE), B(0, -support / 2 - 0.5, 0, x1 - x0, support, z1 - z0, STONE)], (x0 + x1) / 2, y, (z0 + z1) / 2)


def house(zn, x, z, y, w, d, h, rot=0.0, ruined=False):
    """A gabled house: timber base course, plaster upper floors, a steep slate roof, door and windows."""
    parts = [B(0, 1.0, 0, w, 2.0, d, STONE), B(0, 2 + (h - 2) / 2, 0, w, h - 2, d, PLASTER)]
    for sx in (-1, 1):
        for sz in (-1, 1):
            parts.append(B(sx * (w / 2 - 0.25), h / 2 + 1, sz * (d / 2 - 0.25), 0.5, h - 2, 0.5, OAK))
    parts.append(B(0, h / 2 + 0.5, 0, w - 2, h - 1, d - 2, AIR))  # hollow, with a floor left at the base
    parts.append(B(0, 1.5, d / 2, 1.5, 3.0, 2.0, AIR))  # door (south / local +Z)
    parts.append(B(0, 1.5, -d / 2, 1.5, 3.0, 2.0, AIR))  # back door: houses are walk-through
    for wy in (4.0, h - 2.0):
        for wx in (-w / 4, w / 4):
            parts.append(B(wx, wy, d / 2, 1.0, 1.5, 2.0, AIR))
    rise = w * 0.75
    if ruined:
        parts.append(GAB(w + 1, d * 0.55, rise))
        parts[-1] = {**parts[-1]}
        place(zn, "House", parts, x, y, z, rot)
        place(zn, "Roof", [GAB(w + 1, d * 0.55, rise)], x, y + h, z - d * 0.2, rot)
        return
    place(zn, "House", parts, x, y, z, rot)
    place(zn, "Roof", [GAB(w + 1, d + 1, rise), B(0, -0.25, 0, w, 0.5, d, OAK)], x, y + h, z, rot)


def arcade(zn, x0, z0, x1, z1, y0, tier_h, tiers, depth, bay=6.0, deck=True):
    """Tiers of round arches through a thick wall (a gallery / viaduct), a walkable deck on top."""
    L, mx, mz, rot = along(x0, z0, x1, z1)
    h = tier_h * tiers
    parts = [B(0, h / 2, 0, L, h, depth, STONE)]
    n = max(1, int(L // bay))
    for t in range(tiers):
        for i in range(n):
            u = -L / 2 + (i + 0.5) * L / n
            w = L / n - 1.6
            parts.append(EXT([(u + px, t * tier_h + py) for px, py in arch_poly(w, tier_h - w / 2 - 0.6, 0.0 if t == 0 else 0.6)], depth + 1))
        # a gallery floor between tiers (open arches both faces, walk inside)
        parts.append(B(0, t * tier_h + tier_h - 0.0, 0, L - 2, 0.6, depth - 1.0, STONE))
    if deck:
        for s in (-1, 1):
            parts.append(B(0, h + 0.6, s * (depth / 2 - 0.5), L, 1.2, 1.0, PALE))
    place(zn, "Arcade", parts, mx, y0, mz, rot)


def round_tower(zn, x, z, y0, r, h, roof="cone", broken=False):
    parts = [CYL(0, h / 2, 0, r, h, STONE), CYL(0, h / 2 + 0.5, 0, r - 1.5, h - 1.0, AIR)]
    for k in range(int(h // 6)):
        a = k * 2.1
        parts.append(B(math.cos(a) * r, 4 + k * 6, math.sin(a) * r, 2.5, 2.2, 2.5, AIR))
    for k in range(1, int(h // 6)):
        parts.append(CYL(0, k * 6, 0, r - 1.4, 0.5, OAK))  # floors
        parts.append(B(r * 0.35, k * 6, 0, 2.2, 1.0, 2.2, AIR))  # hatch for the ladder line
    parts.append(B(0, 1.5, r, 2.0, 3.0, 3.0, AIR))  # door (south)
    if broken:
        for k in range(5):
            a = k * 1.3 + 0.4
            parts.append(B(math.cos(a) * r, h - 2 - k * 1.5, math.sin(a) * r, 5, 6 + k * 2, 5, AIR))
    place(zn, "Tower", parts, x, y0, z)
    if roof == "cone":
        place(zn, "Roof", [CONE(0, r * 1.1, 0, r + 1.2, r * 2.2), CYL(0, 0.25, 0, r + 0.6, 0.5, STONE)], x, y0 + h, z)
    elif roof == "crown":
        place(zn, "Roof", [B(math.cos(a) * r, 0.9, math.sin(a) * r, 1.6, 1.8, 1.6, STONE) for a in [i * math.pi / 6 for i in range(12)]], x, y0 + h, z)


def chapel(zn, x, z, y, w, l, h):
    """Gothic chapel: nave with pointed windows and a steep roof, twin facade towers, a rear
    spire tower with pinnacles. Faces south (+Z)."""
    parts = [B(0, h / 2, 0, w, h, l, PALE), B(0, h / 2 + 0.5, 0, w - 3, h - 1, l - 3, AIR)]
    for k in range(int(l // 6)):
        zz = -l / 2 + 3 + k * 6
        for sx in (-1, 1):
            parts.append(B(sx * w / 2, h * 0.55, zz, 2.0, h * 0.5, 2.2, AIR))
    parts.append(EXT(arch_poly(4.0, 5.5), 3.0) | {"shape": "extrude"})
    parts[-1]["polygon"] = [[px, py] for px, py in arch_poly(4.0, 5.5)]
    place(zn, "Chapel", parts, x, y, z)
    # the door through the facade (local +Z face): a carved archway
    place(zn, "Chapel_door", [EXT(arch_poly(4.0, 5.0), 4.0)], x, y, z + l / 2)
    place(zn, "Roof", [GAB(w + 1.5, l + 1, w * 1.1)], x, y + h, z)
    for sx in (-1, 1):
        tx = x + sx * (w / 2 + 1.5)
        place(zn, "Tower", [B(0, (h + 10) / 2, 0, 6, h + 10, 6, PALE), CONE(0, h + 10 + 4, 0, 3.6, 8, SLATE)], tx, y, z + l / 2 - 3)
    sz = z - l / 2 + 5
    place(zn, "Spire_tower", [B(0, (h + 22) / 2, 0, 10, h + 22, 10, PALE), B(0, (h + 22) / 2 + 2, 0, 7, h + 20, 7, AIR)], x, y, sz)
    place(zn, "Spire", [CONE(0, 19, 0, 5.5, 38, SLATE)], x, y + h + 22, sz)
    for sx in (-1, 1):
        for szz in (-1, 1):
            place(zn, "Pinnacle", [CONE(0, 4, 0, 1.0, 8, PALE)], x + sx * 5, y + h + 22, sz + szz * 5)


def broken_crown(zn, x, z, y, s, h):
    """The shattered keep: a great square tower, hollow, with floors every 12 m, its top torn
    away on the east and front faces (the 'broken crown')."""
    parts = [B(0, h / 2, 0, s, h, s, STONE), B(0, h / 2 + 0.5, 0, s - 4, h - 1, s - 4, AIR)]
    for fy in range(12, int(h), 12):
        parts.append(B(0, fy, 0, s - 4, 0.6, s - 4, OAK))
        # stair hole by the west wall on alternate sides
        parts.append(B(-s / 2 + 5, fy, (s / 4) * (1 if (fy // 12) % 2 else -1), 4.5, 1.0, 9.0, AIR))
    parts.append(EXT(arch_poly(4.0, 4.5), 4.0))
    parts[-1]["polygon"] = [[px, py] for px, py in arch_poly(4.0, 4.5)]
    for k in range(7):
        parts.append(B(s / 2 - 2 - k * 1.5, h - 6 - k * 4.5, s / 2 - 1, 6 + k, 14 + k * 3, 5, AIR))
        parts.append(B(s / 2 - 1, h - 10 - k * 3.5, -s / 2 + 3 + k * 2.5, 5, 12 + k * 2, 6, AIR))
    place(zn, "Crown", parts, x, y, z)
    # the door (south face) and interior flights between the floors (straight, alternating)
    place(zn, "Crown_door", [EXT(arch_poly(3.5, 4.0), 5.0)], x, y, z + s / 2)
    for fy in range(0, int(h) - 12, 12):
        sgn = 1 if (fy // 12) % 2 == 0 else -1
        stair(zn, x - s / 2 + 5, z + sgn * (s / 4 + 6), y + fy + 0.5, 12.0 if fy + 12 < h else 6.0, 0, -sgn, width=4.0, guard=False)
    # a jagged crest on the surviving faces
    for k in range(10):
        place(zn, "Crest", [B(0, 1.5 + (k % 3) * 1.5, 0, 2.0, 3 + (k % 3) * 3, 2.0, STONE)], x - s / 2 + 1 + k * 1.9, y + h, z - s / 2 + 1)


# ---------------------------------------------------------------- the castle
# Z01 bastion: the round start terrace on a spur (bottom left of CL01)
BX, BZ = -115.0, 92.0
zone("Z01_bastion", -140, -90, -20, 6, 66, 118)
place("Z01_bastion", "Floor", [CYL(0, -0.25, 0, 20, 0.5, PAVE), CYL(0, -8.5, 0, 19.5, 16, STONE)], BX, 0, BZ)
for i in range(16):
    a0, a1 = i * math.tau / 16, (i + 1) * math.tau / 16
    if i in (0,):  # the viaduct leaves eastward
        continue
    if i == 12:  # north gate to the west cliff stair
        wall("Z01_bastion", BX + 21 * math.cos(a0), BZ + 21 * math.sin(a0), BX + 21 * math.cos(a1), BZ + 21 * math.sin(a1), -18, 19.4, 2.0, cren=True, holes=[(4.1, 3.0, 18.0, 3.4)])
        continue
    wall("Z01_bastion", BX + 21 * math.cos(a0), BZ + 21 * math.sin(a0), BX + 21 * math.cos(a1), BZ + 21 * math.sin(a1), -18, 19.4, 2.0, cren=True)
    if i % 2 == 0:
        a = (a0 + a1) / 2
        place("Z01_bastion", "Buttress", [B(0, 7, 0, 3, 14, 3), B(0, 15, 0, 2.2, 3, 2.2)], BX + 23.5 * math.cos(a), -18, BZ + 23.5 * math.sin(a))
markers.append({"kind": "player_start", "id": "START", "pos": [BX - 2, 0, BZ + 8], "rot_y_deg": -55.0})
lights.append({"kind": "point", "pos": [BX, 1.0, BZ], "flicker": 0.1})

# Z02 viaduct: two great arches over the gully into the lower court
zone("Z02_viaduct", -96, -40, -40, 6, 80, 104)
place("Z02_viaduct", "Floor", [B(0, -0.25, 0, 52, 0.5, 7, PAVE), B(0, -12.5, 0, 52, 24, 6, STONE),
                               EXT([(px - 13, py - 24.5) for px, py in arch_poly(20, 14)], 8), EXT([(px + 13, py - 24.5) for px, py in arch_poly(20, 14)], 8),
                               B(0, 0.6, 3.5, 52, 1.2, 1.0, PALE), B(0, 0.6, -3.5, 52, 1.2, 1.0, PALE)], -68, 0, 92)
for px in (-94, -68, -42):
    place("Z02_viaduct", "Pier", [B(0, -20, 0, 7, 40, 9, STONE), B(0, -38, 0, 10, 4, 12, STONE)], px, 0, 92)

# Z03 lower court: the hub (lamp 1), ruined houses, the barred gatehouse in the curtain wall
zone("Z03_lower_court", -40, 82, -12, 30, 58, 126)
terrace("Z03_lower_court", -40, 80, 60, 124, 0, 30, sides="sew", gaps={"w": [(29.5, 7.0)]})
house("Z03_lower_court", -24, 112, 0, 8, 9, 9, rot=10, ruined=True)
house("Z03_lower_court", 18, 114, 0, 9, 8, 10, rot=-8)
house("Z03_lower_court", 40, 76, 0, 8, 10, 8, rot=90, ruined=True)
round_tower("Z03_lower_court", 66, 104, 0, 5, 14, roof="none", broken=True)
markers.append({"kind": "checkpoint", "id": "LAMP1", "pos": [4, 0, 96], "rot_y_deg": 0})
lights.append({"kind": "point", "pos": [4, 1.2, 96], "flicker": 0.12})
# the curtain wall north of the court (y 0 -> 28 + parapet) with buttresses, the gatehouse at x 60
wall("Z03_lower_court", -10, 60, 120, 60, 0, 29.4, 4.0, cren=True, holes=[(70.0, 5.0, 0.0, 6.0)])
buttresses("Z03_lower_court", -10, 60, 120, 60, 0, 26, 1, every=10)
place("Z03_lower_court", "Gatehouse", [B(-6, 9, 0, 6, 18, 8), B(6, 9, 0, 6, 18, 8), B(0, 14, 0, 6, 8, 8),
                                       CONE(-6, 21, 0, 4.2, 6), CONE(6, 21, 0, 4.2, 6), EXT(arch_poly(5.0, 4.0), 10)], 60, 0, 63)
place("Z03_lower_court", "Portcullis", [B(-2.0 + k * 0.8, 3.0, 0, 0.25, 6.0, 0.25, IRON) for k in range(6)] + [B(0, 1.5 + k * 1.5, 0, 5.0, 0.25, 0.25, IRON) for k in range(4)], 60, 0, 66)
markers.append({"kind": "shortcut", "id": "GATE1", "pos": [60, 0, 67], "rot_y_deg": 0, "notes": "barred; the lever is at the top of the passage in the inner court"})
# the passage behind it: a straight flight up through the curtain to the inner court
stair("Z03_lower_court", 60, 56, 0.0, 28.0, 0, -1, width=4.0, guard=False)
rooms.append({"bounds_min": [57, 0, 0], "bounds_max": [63, 4, 58], "floor_y": 0, "ceiling_y": 31})

# Z04 the double grand stair against the house terrace's retaining wall
zone("Z04_grand_stair", -60, -8, -2, 20, 54, 66)
x, z, y = stair("Z04_grand_stair", -12, 59, 0.0, 8.0, -1, 0)
landing("Z04_grand_stair", x - 6, x, 56, 62, y)
x, z, y = stair("Z04_grand_stair", x - 6, 59, y, 8.0, -1, 0)
landing("Z04_grand_stair", x - 6, x, 54, 62, y, support=16)

# Z05 the house terrace (cut into the hill, retaining wall to the court)
zone("Z05_houses", -96, -8, 10, 40, -28, 58)
terrace("Z05_houses", -95, -10, -26, 56, 16, 16, sides="sw", gaps={"s": [(36.0, 10.0)]})
rows = [(-84, 44), (-70, 46), (-56, 43), (-36, 45), (-22, 44), (-84, 22), (-66, 20), (-48, 23), (-30, 21), (-82, 2), (-62, 0), (-40, 3)]
for i, (hx, hz) in enumerate(rows):
    house("Z05_houses", hx, hz, 16, 8 + (i % 3), 9 + (i % 2), 9 + (i % 4) * 1.5, rot=(i * 7) % 15 - 7, ruined=(i in (3, 7, 10)))
for (ex, ez) in [(-60, 32), (-28, 10), (-76, 12), (-44, 36)]:
    markers.append({"kind": "enemy", "id": f"E_H{ex}", "pos": [ex, 16, ez], "rot_y_deg": 0})
markers.append({"kind": "item", "id": "I_H1", "pos": [-62, 16.5, 0], "rot_y_deg": 0})
lights.append({"kind": "point", "pos": [-52, 18, 33], "flicker": 0.0})

# Z06 the two-tier arcade across the hill (deck at y 28) and the stair up onto it
zone("Z06_arcade", -96, -8, 14, 40, -30, -8)
arcade("Z06_arcade", -95, -22, -10, -22, 16, 6.0, 2, 8.0, bay=6.0)
x, z, y = stair("Z06_arcade", -60, -14, 16.0, 12.0, -1, 0, width=4.0)
landing("Z06_arcade", x - 6, x, -20, -12, y, support=12)
markers.append({"kind": "enemy", "id": "E_A1", "pos": [-40, 28.5, -22], "rot_y_deg": 90})
lights.append({"kind": "point", "pos": [-30, 29.5, -22], "flicker": 0.0})

# Z07 inner court: balustraded garden terraces, the two-tier arcade house along the north,
# houses on the east curtain, the gatehouse lever (shortcut down to lamp 1)
zone("Z07_inner_court", -10, 120, 24, 50, -62, 58)
terrace("Z07_inner_court", -10, 118, -60, 56, 28, 28, sides="e", holes=[(56, 64, -6, 4)])
for (gx, gz) in [(20, 30), (50, 30), (20, 6), (84, 30)]:
    place("Z07_inner_court", "Garden", [B(0, 0.6, 0, 18, 1.2, 14, PALE), B(0, 0.75, 0, 16, 1.5, 12, "MT09"), B(0, 1.2, 0, 18.5, 0.0001, 14.5, PALE)], gx, 28, gz)
place("Z07_inner_court", "Well", [CYL(0, 0.75, 0, 2.2, 1.5, PALE), CYL(0, 1.0, 0, 1.4, 2.0, AIR), B(-1.6, 2.5, 0, 0.5, 3, 0.5, OAK), B(1.6, 2.5, 0, 0.5, 3, 0.5, OAK), B(0, 4.2, 0, 4.0, 0.5, 1.2, OAK)], 35, 28, 18)
arcade("Z07_inner_court", 0, -55, 80, -55, 28, 6.0, 2, 10.0, bay=8.0)
for i, hz in enumerate((-30, -10, 10, 30, 46)):
    house("Z07_inner_court", 110, hz, 28, 9, 10, 10 + (i % 3) * 2, rot=-90, ruined=(i == 2))
markers.append({"kind": "shortcut", "id": "LEVER1", "pos": [60, 28, 6], "rot_y_deg": 180, "notes": "lever: opens the gatehouse portcullis down to lamp 1"})
markers.append({"kind": "elite", "id": "EL_C", "pos": [40, 28, 0], "rot_y_deg": 0})
for (ex, ez) in [(75, 40), (90, -20), (10, -40)]:
    markers.append({"kind": "enemy", "id": f"E_C{ex}", "pos": [ex, 28, ez], "rot_y_deg": 0})
markers.append({"kind": "item", "id": "I_C1", "pos": [84, 29.5, 30], "rot_y_deg": 0})

# Z08 the round watchtower (damaged crown) in the inner court's north-east
zone("Z08_watchtower", 84, 112, 26, 80, -56, -24)
round_tower("Z08_watchtower", 98, -40, 28, 8.0, 46.0, roof="crown", broken=True)
markers.append({"kind": "item", "id": "I_T1", "pos": [98, 64.5, -40], "rot_y_deg": 0})

# Z09 the chapel terrace (lamp 2) and the gothic chapel (boss 1 in the nave)
zone("Z09_chapel", -20, 52, 26, 120, -126, -50)
x, z, y = stair("Z09_chapel", 106, -58, 28.0, 12.0, -1, 0, width=4.0)
landing("Z09_chapel", x - 6, x, -61, -53, y, support=12)
terrace("Z09_chapel", -20, 50, -125, -60, 40, 12, sides="nes", gaps={"s": [(0.0, 0.0)]})
chapel("Z09_chapel", 14, -98, 40, 16, 40, 18)
rooms.append({"bounds_min": [7, 40, -116], "bounds_max": [21, 56, -79], "floor_y": 40, "ceiling_y": 56})
markers.append({"kind": "checkpoint", "id": "LAMP2", "pos": [14, 40, -70], "rot_y_deg": 0})
markers.append({"kind": "boss", "id": "BOSS1", "pos": [14, 40, -98], "rot_y_deg": 0, "notes": "the chapel nave"})
lights.append({"kind": "point", "pos": [14, 41.2, -70], "flicker": 0.12})
lights.append({"kind": "point", "pos": [14, 46, -98], "flicker": 0.0})

# Z10 the keep terrace (raised high on retaining walls behind the arcade) and the conical tower
zone("Z10_keep", -112, -18, 30, 90, -126, -24)
x, z, y = stair("Z10_keep", -16, -64, 40.0, 8.0, 0, -1, width=4.0)
landing("Z10_keep", -22, -12, z - 6, z, y, support=10)
terrace("Z10_keep", -110, -20, -125, -26, 48, 34, sides="nwse", gaps={"e": [(17.0, 8.0)], "w": [(91.0, 4.0)]})
round_tower("Z10_keep", -104, -34, 48, 5.0, 30.0, roof="cone")
for (bx_, bz_) in [(-90, -60), (-40, -50), (-30, -110)]:
    place("Z10_keep", "Keep_block", [B(0, 9, 0, 14, 18, 12, STONE), B(0, 9.5, 0, 11, 17, 9, AIR), B(0, 1.5, 6, 2.5, 3, 3, AIR)], bx_, 48, bz_)
    place("Z10_keep", "Roof", [GAB(15, 13, 9)], bx_, 66, bz_)
markers.append({"kind": "enemy", "id": "E_K1", "pos": [-60, 48, -45], "rot_y_deg": 0})
markers.append({"kind": "item", "id": "I_K1", "pos": [-104, 63, -34], "rot_y_deg": 0})

# Z11 the broken crown: lamp 3 at its foot, the final boss on its top floor
zone("Z11_crown", -80, -50, 46, 120, -100, -66)
broken_crown("Z11_crown", -65, -85, 48, 24, 60)
markers.append({"kind": "checkpoint", "id": "LAMP3", "pos": [-65, 48, -66], "rot_y_deg": 0})
markers.append({"kind": "boss", "id": "BOSS2", "pos": [-65, 96.5, -85], "rot_y_deg": 0, "notes": "final: the crown's top floor"})
lights.append({"kind": "point", "pos": [-65, 49.2, -66], "flicker": 0.12})

# Z12 optional: the long west cliff stair from the bastion's north gate to the conical tower
zone("Z12_west_stair", -140, -112, -4, 52, -40, 72)
x, z, y = -127.0, 70.0, 0.0
for k in range(4):
    x, z, y = stair("Z12_west_stair", x, z, y, 12.0, 0, -1, width=4.0)
    if k < 3:
        landing("Z12_west_stair", x - 3, x + 3, z - 4, z, y, support=14)
        z -= 4
landing("Z12_west_stair", -129, -110, z - 6, z, y, support=20)
markers.append({"kind": "shortcut", "id": "GATE2", "pos": [-111, 48, z - 3], "rot_y_deg": 90, "notes": "one-way gate: opens from the keep terrace"})
markers.append({"kind": "item", "id": "I_W1", "pos": [-127, 24.5, 30], "rot_y_deg": 0})

# ---------------------------------------------------------------- the crag
XS = [float(v) for v in range(-260, 261, 4)]
ZS = [float(v) for v in range(-240, 301, 4)]
random.seed(5)
LAT = {(i, j): random.random() for i in range(-80, 81) for j in range(-80, 81)}


def vnoise(x, z):
    i, j = math.floor(x), math.floor(z)
    u, v = x - i, z - j
    u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
    a, b, c, d = (LAT.get((i % 160 - 80, j % 160 - 80), 0.5) for i, j in ((i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)))
    return (a * (1 - u) + b * u) * (1 - v) + (c * (1 - u) + d * u) * v


def ridged(x, z):
    s, amp, f = 0.0, 1.0, 1 / 28
    for _ in range(4):
        s += amp * (1 - abs(2 * vnoise(x * f, z * f) - 1))
        amp *= 0.5
        f *= 2.1
    return s / 1.875


TERRACES = [(-40, 80, 60, 124, 0), (-95, -10, -26, 56, 16), (-10, 118, -60, 56, 28), (-20, 50, -125, -60, 40), (-110, -20, -125, -26, 48)]


def height(x, z):
    m = -62 + 120 * math.exp(-((x / 185) ** 2 + ((z + 25) / 165) ** 2))
    m += (ridged(x, z) - 0.5) * 14 * min(1.0, max(0.25, (60 - m) / 60))
    # the start spur and its bastion, the gully under the viaduct
    d = math.hypot(x - BX, z - BZ)
    if d < 26:
        m = -0.5 if d < 19 else max(min(m, -0.5), -18)
    if -94 < x < -42 and 82 < z < 102:
        m = min(m, -34)
    for x0, x1, z0, z1, ty in TERRACES:
        if x0 <= x <= x1 and z0 <= z <= z1:
            m = ty - 0.5
    return round(m, 2)


kits["CL46"] = {"id": "CL46", "name": "Crag", "parts": [{"shape": "heightfield", "x_values": XS, "z_values": ZS, "heights_y": [[height(x, z) for x in XS] for z in ZS], "base_y": -90, "material": "MT08"}]}
pieces.append({"id": "P_TERRAIN", "kit": "CL46", "zone": "Z00", "pos": [0, -90, 0], "rot_y_deg": 0, "scale": 1.0, "material_overrides": {}, "damage_state": 0})

out = {"schema_version": "castle-cl01", "title": "Charming Castle from CL01 (Bloodborne routing)", "kit_catalog": kits, "pieces": pieces, "zones": zones, "rooms": rooms, "markers": markers, "lights": lights, "openings": []}
json.dump(out, open(r"D:\WorldPlanner\levels\castle_cl01.json", "w"), separators=(",", ":"))
print(f"{len(pieces)} pieces, {len(kits)} kits, {len(zones)} zones, {len(markers)} markers, {len(lights)} lights")
