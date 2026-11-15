"""Import a World Planner map export into Unreal Engine 5.x (Editor Python).

An export folder (``worldplanner.exe --export <dir>`` or F10) holds, per site:
    map.glb        terrain / buildings / pieces / water tiles, one glTF node per 64 m tile,
                   node translation = tile corner (metres, glTF frame: +Y up, right-handed)
    layout.json    spawn, point lights, level-design markers, fog zones, water (metres plus
                   precomputed Unreal centimetres in the ``ue*`` fields)
    textures/      Lxx.png base colour, Lxx_n.png normal (OpenGL convention), Lxx_orm.png

What this script does, in order:
    1. (optional) loads or creates the target level (--level /Game/Maps/WP_Spawn)
    2. imports map.glb into --content-path and places it in the level:
         Interchange ``import_scene`` (no dialogs), else a plain ``AssetImportTask`` import plus
         one StaticMeshActor per glTF node at its translation
    3. checks the axis mapping once: the imported tile actors are matched to the glTF nodes by
       label, and the glTF->Unreal mapping that best explains their locations is used for all
       spawned actors (layout.json assumes X = x, Y = z, Z = y; if Unreal mirrored the map, the
       check picks the mirrored mapping instead and says so)
    4. spawns PointLights (lumens x --light-scale, sRGB colour, attenuation radius), fog-zone
       actors (LocalFogVolume on UE 5.3+, else a TriggerBox placeholder with the zone's box),
       TargetPoints for markers and a PlayerStart at the spawn; all labelled, tagged "WP" and
       filed under the outliner folder WorldPlanner/<site>/...
    5. logs a summary (and saves the level unless --no-save)

Run inside the Unreal Editor (Output Log, Python):
    py "D:/WorldPlanner/tools/ue_import_worldplanner.py" --export-dir "D:/exports/spawn"
       --content-path /Game/WorldPlanner/spawn --level /Game/Maps/WP_Spawn
Dry run anywhere (no Unreal needed: parses the export and prints the plan):
    python ue_import_worldplanner.py --export-dir "D:/exports/spawn" --dry-run

Options: --skip-import (place lights/markers/fog only, e.g. after an async import finished),
--light-scale 0.02, --nanite (enable Nanite on the imported tile meshes), --no-save,
--replace (delete actors tagged WP_<site> from an earlier run first).
"""
import argparse
import json
import math
import os
import struct
import sys

try:  # only inside the Unreal Editor
    import unreal  # type: ignore
except ImportError:
    unreal = None

TAG = "WP"
DEFAULT_LIGHT_SCALE = 0.02  # engine lumens are tuned for its own exposure: 60,000 lm fire -> 1,200 lm


# ------------------------------------------------------------------ parsing (no Unreal needed)

def read_glb_json(path):
    """The JSON chunk of a .glb (header: magic, version 2, length; chunk 0 = JSON)."""
    with open(path, "rb") as f:
        magic, version, _length = struct.unpack("<4sII", f.read(12))
        if magic != b"glTF" or version != 2:
            raise ValueError(f"{path}: not a glTF 2.0 binary")
        clen, ctype = struct.unpack("<II", f.read(8))
        if ctype != 0x4E4F534A:  # 'JSON'
            raise ValueError(f"{path}: first chunk is not JSON")
        return json.loads(f.read(clen).decode("utf-8"))


def load_export(export_dir):
    lay_path = os.path.join(export_dir, "layout.json")
    with open(lay_path, encoding="utf-8") as f:
        lay = json.load(f)
    glb = os.path.join(export_dir, lay.get("glb", "map.glb"))
    gj = read_glb_json(glb)
    nodes = []
    for n in gj.get("nodes", []):
        mesh = gj["meshes"][n["mesh"]]["name"] if "mesh" in n and "name" in gj["meshes"][n["mesh"]] else None
        nodes.append({"name": n.get("name", ""), "mesh": mesh, "t": n.get("translation", [0.0, 0.0, 0.0])})
    return lay, glb, gj, nodes


# glTF (x, y, z) metres -> Unreal (X, Y, Z) centimetres. Up is always glTF +Y -> Unreal +Z; the
# horizontal pair is one of 8 signed choices. MAPPINGS[0] is what layout.json's ue* fields use.
MAPPINGS = [("x", "z"), ("x", "-z"), ("-x", "z"), ("-x", "-z"), ("z", "x"), ("z", "-x"), ("-z", "x"), ("-z", "-x")]


def axis(p, name):
    v = p[{"x": 0, "y": 1, "z": 2}[name[-1]]]
    return -v if name.startswith("-") else v


def to_ue(p, mapping):
    return [axis(p, mapping[0]) * 100.0, axis(p, mapping[1]) * 100.0, p[1] * 100.0]


def yaw_of(dir_m, mapping):
    """Unreal yaw (degrees about Z) of a horizontal glTF direction."""
    d = to_ue(dir_m, mapping)
    return math.degrees(math.atan2(d[1], d[0]))


def clean(s):
    """Actor-label safe: letters, digits, '-' and '_'."""
    return "".join(ch if ch.isalnum() or ch in "-_" else "_" for ch in str(s))


def check_layout_ue(lay, actors):
    """Self-check for the default mapping: our conversion must equal layout.json's ue* fields."""
    want = [(l.get("ue"), None) for l in lay.get("lights", [])]
    want += [(z.get("ue_center"), z.get("ue_yaw_deg")) for z in lay.get("fog_zones", [])]
    want += [(m.get("ue"), None) for m in lay.get("markers", [])]
    if lay.get("spawn"):
        want.append((lay["spawn"].get("ue"), lay["spawn"].get("ue_yaw_deg")))
    dpos = dyaw = 0.0
    for a, (ue, yaw) in zip(actors, want):
        if ue is not None:
            dpos = max(dpos, math.dist(a["loc"], ue))
        if yaw is not None:
            dyaw = max(dyaw, abs((a["yaw"] - yaw + 180.0) % 360.0 - 180.0))
    return dpos, dyaw


def plan_actors(lay, mapping, light_scale):
    """Everything to spawn, as plain dicts (shared by the dry run and the editor path)."""
    site = os.path.basename(os.path.normpath(lay.get("_dir", "site")))
    out = []
    for i, l in enumerate(lay.get("lights", [])):
        out.append({
            "kind": "light", "label": f"WP_{site}_Light_{i:03d}_{clean(l.get('source', 'light'))}",
            "loc": to_ue(l["pos"], mapping), "yaw": 0.0,
            "lumens": float(l.get("lumens", 0.0)) * light_scale,
            "color_srgb": l.get("color_srgb", [1.0, 1.0, 1.0]),
            "radius_cm": float(l.get("ue_attenuation_cm", l.get("range_m", 10.0) * 100.0)),
            "folder": f"WorldPlanner/{site}/Lights",
        })
    for i, z in enumerate(lay.get("fog_zones", [])):
        yaw = math.radians(z.get("yaw_deg", 0.0))
        # the box's local +X in the Bevy/glTF frame after its yaw about +Y
        out.append({
            "kind": "fog", "label": f"WP_{site}_Fog_{i:02d}_{clean(z.get('preset', 'fog'))}",
            "loc": to_ue(z["center"], mapping), "yaw": yaw_of([math.cos(yaw), 0.0, -math.sin(yaw)], mapping),
            "size_cm": [z["size"][0] * 100.0, z["size"][2] * 100.0, z["size"][1] * 100.0],
            "preset": z.get("preset", ""), "folder": f"WorldPlanner/{site}/Fog",
        })
    for i, m in enumerate(lay.get("markers", [])):
        kind = str(m.get("kind", "Marker"))
        out.append({
            "kind": "marker", "label": f"WP_{site}_Marker_{i:02d}_{clean(kind)}",
            "loc": to_ue(m["pos"], mapping), "yaw": 0.0, "marker": kind, "folder": f"WorldPlanner/{site}/Markers",
        })
    sp = lay.get("spawn")
    if sp:
        yaw = math.radians(sp.get("yaw_deg", 0.0))
        # Bevy faces -Z rotated by yaw about +Y
        out.append({
            "kind": "spawn", "label": f"WP_{site}_PlayerStart", "loc": to_ue(sp["feet"], mapping),
            "yaw": yaw_of([-math.sin(yaw), 0.0, -math.cos(yaw)], mapping), "folder": f"WorldPlanner/{site}",
        })
    return site, out


def print_plan(args, lay, glb, gj, nodes, mapping, actors):
    print(f"[WP] export {args.export_dir}")
    print(f"[WP] glb {glb}: {len(gj.get('meshes', []))} meshes, {len(nodes)} nodes, {len(gj.get('materials', []))} materials, {len(gj.get('images', []))} images")
    maps = [im["uri"] for im in gj.get("images", []) if im.get("uri", "").endswith(("_n.png", "_orm.png"))]
    missing = [u for u in (im.get("uri", "") for im in gj.get("images", [])) if u and not os.path.exists(os.path.join(args.export_dir, u))]
    print(f"[WP] textures: {len(gj.get('images', [])) - len(maps)} base colour, {len(maps)} normal/ORM maps, {len(missing)} missing")
    print(f"[WP] import -> content path {args.content_path}, level {args.level or '(current level)'}, nanite {args.nanite}")
    print(f"[WP] axis mapping glTF->UE: X={mapping[0]}, Y={mapping[1]}, Z=y (x100 cm)")
    for n in nodes[:4]:
        print(f"[WP]   tile {n['name']:<20} glTF t={n['t']} -> UE {[round(v, 1) for v in to_ue(n['t'], mapping)]}")
    if len(nodes) > 4:
        print(f"[WP]   ... {len(nodes) - 4} more tiles")
    kinds = {}
    for a in actors:
        kinds.setdefault(a["kind"], []).append(a)
    for k in ("spawn", "light", "fog", "marker"):
        for a in kinds.get(k, [])[: (3 if k == "light" else 12)]:
            extra = ""
            if k == "light":
                extra = f" {a['lumens']:.0f} lm, sRGB {a['color_srgb']}, radius {a['radius_cm']:.0f} cm"
            elif k == "fog":
                extra = f" '{a['preset']}' size {[round(v) for v in a['size_cm']]} cm"
            print(f"[WP]   {k:<6} {a['label']:<40} at {[round(v, 1) for v in a['loc']]} yaw {a['yaw']:.1f}{extra}")
        n = len(kinds.get(k, []))
        if k == "light" and n > 3:
            print(f"[WP]   ... {n - 3} more lights")
    print(f"[WP] plan: {len(nodes)} tiles, " + ", ".join(f"{len(kinds.get(k, []))} {k}" for k in ("light", "fog", "marker", "spawn")))


# ------------------------------------------------------------------ editor side

def log(msg):
    (unreal.log if unreal else print)(f"[WP] {msg}")


def warn(msg):
    (unreal.log_warning if unreal else print)(f"[WP] WARNING: {msg}")


def actor_sub():
    return unreal.get_editor_subsystem(unreal.EditorActorSubsystem)


def open_level(path):
    """Load the level at `path`, creating it when it does not exist."""
    les = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
    if unreal.EditorAssetLibrary.does_asset_exist(path):
        ok = les.load_level(path)
    else:
        ok = les.new_level(path)
    if not ok:
        raise RuntimeError(f"could not open or create level {path}")
    log(f"level {path}")


def set_prop(obj, name, value):
    try:
        obj.set_editor_property(name, value)
        return True
    except Exception as e:  # property names drift between 5.x versions
        warn(f"{type(obj).__name__}.{name} not set ({e})")
        return False


def import_interchange(glb, content_path):
    """Interchange scene import (assets + actors in the current level), automated: no dialogs."""
    if not hasattr(unreal, "InterchangeManager"):
        return False
    mgr = unreal.InterchangeManager.get_interchange_manager_scripted()
    src = unreal.InterchangeManager.create_source_data(glb)
    params = unreal.ImportAssetParameters()
    set_prop(params, "is_automated", True)
    try:
        return bool(mgr.import_scene(content_path, src, params))
    except Exception as e:
        warn(f"Interchange import_scene failed ({e})")
        return False


def import_task(glb, content_path):
    """Plain asset import (Interchange or legacy glTF, whichever the editor routes to)."""
    task = unreal.AssetImportTask()
    task.set_editor_property("filename", glb)
    task.set_editor_property("destination_path", content_path)
    task.set_editor_property("automated", True)
    task.set_editor_property("replace_existing", True)
    task.set_editor_property("save", True)
    unreal.AssetToolsHelpers.get_asset_tools().import_asset_tasks([task])
    return list(task.get_editor_property("imported_object_paths") or [])


def static_meshes_under(content_path):
    out = {}
    for p in unreal.EditorAssetLibrary.list_assets(content_path, recursive=True, include_folder=False):
        a = unreal.EditorAssetLibrary.load_asset(p)
        if isinstance(a, unreal.StaticMesh):
            out[a.get_name().lower()] = a
    return out


def find_mesh(meshes, node):
    """Imported static mesh for a glTF node: by mesh name, then node name, prefix-tolerant (SM_)."""
    for key in (node["mesh"], node["name"]):
        if not key:
            continue
        k = key.lower()
        for name, mesh in meshes.items():
            if name == k or name == "sm_" + k or name.endswith(k):
                return mesh
    return None


def tile_actors(nodes):
    """Level actors whose label is a glTF node name (what an Interchange scene import spawns)."""
    by_label = {}
    for a in actor_sub().get_all_level_actors():
        by_label.setdefault(a.get_actor_label(), a)
    out = []
    for n in nodes:
        a = by_label.get(n["name"])
        if a is None:
            a = next((v for k, v in by_label.items() if k.startswith(n["name"])), None)
        if a is not None:
            out.append((n, a))
    return out


def best_mapping(pairs):
    """The glTF->UE mapping that best explains the imported tile locations (mean error, cm)."""
    best = (MAPPINGS[0], float("inf"))
    for m in MAPPINGS:
        err = 0.0
        for n, a in pairs:
            loc = a.get_actor_location()
            e = to_ue(n["t"], m)
            err += math.dist((loc.x, loc.y, loc.z), e)
        err /= max(len(pairs), 1)
        if err < best[1]:
            best = (m, err)
    return best


def spawn(cls, a, site):
    loc = unreal.Vector(*a["loc"])
    rot = unreal.Rotator(roll=0.0, pitch=0.0, yaw=a["yaw"])
    act = actor_sub().spawn_actor_from_class(cls, loc, rot)
    act.set_actor_label(a["label"])
    tags = [unreal.Name(TAG), unreal.Name(f"WP_{site}"), unreal.Name(a["kind"])]
    if "marker" in a:
        tags.append(unreal.Name(a["marker"]))
    if "preset" in a:
        tags.append(unreal.Name(a["preset"]))
    act.set_editor_property("tags", tags)
    act.set_folder_path(a["folder"])
    return act


def place(a, site):
    k = a["kind"]
    if k == "light":
        act = spawn(unreal.PointLight, a, site)
        c = act.get_editor_property("point_light_component")
        # many overlapping lights: movable avoids the stationary-overlap limit (4 per area)
        c.set_mobility(unreal.ComponentMobility.MOVABLE)
        c.set_intensity_units(unreal.LightUnits.LUMENS)
        c.set_intensity(a["lumens"])
        r, g, b = a["color_srgb"]
        c.set_light_color(unreal.LinearColor(r, g, b, 1.0), True)  # True: the colour is sRGB
        c.set_attenuation_radius(a["radius_cm"])
    elif k == "fog":
        sx, sy, sz = a["size_cm"]
        if hasattr(unreal, "LocalFogVolume"):
            # UE 5.3+: the volume is a unit sphere of radius 100 uu, scaled by the actor
            act = spawn(unreal.LocalFogVolume, a, site)
            act.set_actor_scale3d(unreal.Vector(sx / 200.0, sy / 200.0, sz / 200.0))
        else:
            # placeholder with the zone's exact box (TriggerBox extent = half size)
            act = spawn(unreal.TriggerBox, a, site)
            comp = act.get_editor_property("collision_component")
            comp.set_box_extent(unreal.Vector(sx / 2.0, sy / 2.0, sz / 2.0))
    elif k == "marker":
        spawn(unreal.TargetPoint, a, site)
    elif k == "spawn":
        spawn(unreal.PlayerStart, a, site)


def remove_previous(site):
    n = 0
    for a in actor_sub().get_all_level_actors():
        if unreal.Name(f"WP_{site}") in list(a.get_editor_property("tags") or []):
            actor_sub().destroy_actor(a)
            n += 1
    log(f"removed {n} actors from an earlier run")


def enable_nanite(content_path):
    n = 0
    sub = unreal.get_editor_subsystem(unreal.StaticMeshEditorSubsystem)
    for mesh in static_meshes_under(content_path).values():
        try:
            s = mesh.get_editor_property("nanite_settings")
            s.set_editor_property("enabled", True)
            sub.set_nanite_settings(mesh, s, apply_changes=True)
            n += 1
        except Exception as e:
            warn(f"nanite not set on {mesh.get_name()} ({e})")
    log(f"nanite enabled on {n} meshes")


def run_editor(args, lay, glb, nodes):
    if args.level:
        open_level(args.level)
    site = os.path.basename(os.path.normpath(args.export_dir))
    if args.replace:
        remove_previous(site)
    how = "skipped"
    if not args.skip_import:
        if import_interchange(glb, args.content_path):
            how = "interchange scene"
        else:
            imported = import_task(glb, args.content_path)
            meshes = static_meshes_under(args.content_path)
            placed = 0
            for n in nodes:
                mesh = find_mesh(meshes, n)
                if mesh is None:
                    warn(f"no static mesh for node {n['name']}")
                    continue
                act = actor_sub().spawn_actor_from_object(mesh, unreal.Vector(*to_ue(n["t"], MAPPINGS[0])), unreal.Rotator())
                act.set_actor_label(n["name"])
                act.set_folder_path(f"WorldPlanner/{site}/Tiles")
                act.set_editor_property("tags", [unreal.Name(TAG), unreal.Name(f"WP_{site}")])
                placed += 1
            how = f"asset task ({len(imported)} assets, {placed} tile actors placed by the script)"
        if args.nanite:
            enable_nanite(args.content_path)
    # axis check against the imported tiles
    pairs = tile_actors(nodes)
    mapping, err = MAPPINGS[0], None
    if pairs:
        mapping, err = best_mapping(pairs)
        if mapping != MAPPINGS[0]:
            warn(f"tiles came in with mapping X={mapping[0]} Y={mapping[1]} (not layout.json's X=x Y=z): spawning with it")
        if err > 200.0:
            warn(f"tile locations do not match any axis mapping well (mean error {err:.0f} cm)")
    else:
        warn("no imported tile actors found by label (async import still running, or different labels): using layout.json's mapping")
    lay["_dir"] = args.export_dir
    site, actors = plan_actors(lay, mapping, args.light_scale)
    counts = {}
    with unreal.ScopedEditorTransaction("World Planner import"):
        for a in actors:
            try:
                place(a, site)
                counts[a["kind"]] = counts.get(a["kind"], 0) + 1
            except Exception as e:
                warn(f"{a['label']}: {e}")
    if not args.no_save:
        unreal.get_editor_subsystem(unreal.LevelEditorSubsystem).save_current_level()
    log(f"import {how}; {len(pairs)}/{len(nodes)} tiles found; mapping X={mapping[0]} Y={mapping[1]}"
        + (f" (mean error {err:.1f} cm)" if err is not None else ""))
    log("spawned " + ", ".join(f"{counts.get(k, 0)} {k}" for k in ("light", "fog", "marker", "spawn"))
        + f"; light scale {args.light_scale}")


def main(argv):
    ap = argparse.ArgumentParser(description="Import a World Planner export into Unreal")
    ap.add_argument("--export-dir", required=True, help="folder with map.glb and layout.json")
    ap.add_argument("--content-path", default="/Game/WorldPlanner/Map", help="content folder for the imported assets")
    ap.add_argument("--level", default="", help="level asset path to load or create (default: current level)")
    ap.add_argument("--light-scale", type=float, default=DEFAULT_LIGHT_SCALE, help="engine lumens -> Unreal lumens")
    ap.add_argument("--nanite", action="store_true", help="enable Nanite on the imported meshes")
    ap.add_argument("--skip-import", action="store_true", help="only place lights, fog, markers and spawn")
    ap.add_argument("--replace", action="store_true", help="remove actors tagged WP_<site> from an earlier run first")
    ap.add_argument("--no-save", action="store_true", help="do not save the level")
    ap.add_argument("--dry-run", action="store_true", help="parse the export and print the plan only")
    args = ap.parse_args(argv)
    if not args.content_path.startswith("/Game/"):
        ap.error("--content-path must start with /Game/")
    lay, glb, gj, nodes = load_export(args.export_dir)
    lay["_dir"] = args.export_dir
    if args.dry_run or unreal is None:
        if unreal is None and not args.dry_run:
            print("[WP] not running inside Unreal: dry run only")
        _, actors = plan_actors(lay, MAPPINGS[0], args.light_scale)
        print_plan(args, lay, glb, gj, nodes, MAPPINGS[0], actors)
        dpos, dyaw = check_layout_ue(lay, actors)
        ok = dpos < 0.5 and dyaw < 0.05
        print(f"[WP] self-check vs layout.json ue fields: max position diff {dpos:.3f} cm, max yaw diff {dyaw:.3f} deg -> {'OK' if ok else 'MISMATCH'}")
        return 0 if ok else 1
        return 0
    run_editor(args, lay, glb, nodes)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
