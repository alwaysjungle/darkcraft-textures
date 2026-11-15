//! Biomes: the kinds of land a new map can start from, each defined by what it is made of.
//! A built biome carries its terrain recipe (`Land`: relief, water, snow, rock, ground
//! palette); the rest are slots that show in the New Map picker until they are built.

/// Which ground covers the land (worldgen picks each column's top from it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tops {
    /// grass, moss, earth on slopes, gravel scree, mud in wet flats (the starting land)
    Verdant,
    /// more moss and wet mud shores round the water
    Lakes,
    /// bare earth on every slope, scree under the cliffs
    Crag,
    /// snow wherever it can lie; earth and rock on the steeps
    Snow,
    /// ash gravel and earth, wet black ash in the runnels, almost nothing grows
    Ash,
    /// mud round all the water, moss, a little grass on the rises
    Swamp,
}

/// The landform family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// rolling land: basins, hills, ridges and a ring of mountains round the edge
    Rolling,
    /// one great mountain filling the middle of the map, built for areas going up, around and
    /// through it (worldgen::massif_height)
    Massif,
    /// built from the mountain kit's pieces (`landforms`): the map's own landforms.txt
    Kit,
}

/// A terrain recipe. The defaults (`VERDANT`) are the starting land's exact numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Land {
    /// mean ground height (m)
    pub base: f32,
    /// broad basins and uplands across the map (m)
    pub region: f32,
    /// rolling hills (m)
    pub hills: f32,
    /// ridged mountains (m)
    pub mountains: f32,
    /// the ridges' scale (m): larger = broader massifs, fewer spikes
    pub ridge: f32,
    /// the hills' scale (m): smaller = tight hummocks
    pub hill: f32,
    /// how much of the inland rises into mountains (0: only the ring round the edge)
    pub inland: f32,
    /// where the ring of mountains starts, as a share of the map radius
    pub rim: f32,
    /// stepped plateaus and mesas (x)
    pub plateau: f32,
    /// domain warp (m): how far landforms swirl
    pub warp: f32,
    /// erosion: one droplet per this many heightfield cells (lower = more carved)
    pub erode_div: usize,
    /// share of the land under the lake level (numerator, denominator)
    pub water: (usize, usize),
    /// the lake stands this far (m) above that height (flat land floods fast: keep it low)
    pub lift: f32,
    /// a fixed sea level (m) instead of the water share (the great mountain's coast)
    pub sea: Option<f32>,
    /// snow above this height (m)
    pub snow_line: f32,
    /// share of the cliff strata that are black basalt
    pub basalt: f32,
    pub tops: Tops,
    pub shape: Shape,
}

pub const VERDANT: Land = Land {
    base: 22.0,
    region: 14.0,
    hills: 6.5,
    mountains: 36.0,
    ridge: 96.0,
    hill: 58.0,
    inland: 0.55,
    rim: 0.55,
    plateau: 1.0,
    warp: 30.0,
    erode_div: 3,
    water: (1, 12),
    lift: 0.7,
    sea: None,
    snow_line: 74.0,
    basalt: 0.32,
    tops: Tops::Verdant,
    shape: Shape::Rolling,
};

impl Default for Land {
    fn default() -> Self {
        VERDANT
    }
}

pub const CRAGS: Land = Land { base: 20.0, region: 18.0, hills: 7.0, mountains: 46.0, ridge: 175.0, hill: 70.0, inland: 0.9, rim: 0.45, plateau: 2.6, warp: 34.0, erode_div: 2, water: (1, 16), lift: 0.7, sea: None, snow_line: 999.0, basalt: 0.22, tops: Tops::Crag, shape: Shape::Rolling };
pub const PEAKS: Land = Land { base: 24.0, region: 16.0, hills: 8.0, mountains: 50.0, ridge: 150.0, hill: 58.0, inland: 1.0, rim: 0.4, plateau: 0.7, warp: 30.0, erode_div: 2, water: (1, 30), lift: 0.7, sea: None, snow_line: 26.0, basalt: 0.25, tops: Tops::Snow, shape: Shape::Rolling };
pub const SWAMP: Land = Land { base: 12.0, region: 4.0, hills: 1.8, mountains: 10.0, ridge: 96.0, hill: 18.0, inland: 0.0, rim: 0.7, plateau: 0.25, warp: 24.0, erode_div: 4, water: (30, 100), lift: 0.15, sea: None, snow_line: 999.0, basalt: 0.1, tops: Tops::Swamp, shape: Shape::Rolling };
pub const VOLCANIC: Land = Land { base: 20.0, region: 12.0, hills: 5.0, mountains: 48.0, ridge: 130.0, hill: 58.0, inland: 0.7, rim: 0.5, plateau: 1.3, warp: 28.0, erode_div: 2, water: (1, 14), lift: 0.7, sea: None, snow_line: 999.0, basalt: 0.85, tops: Tops::Ash, shape: Shape::Rolling };

/// The great mountain: `mountains` = the summit's height over the plain (m), `base` = the
/// plain, `hills` / `region` = the foothills round it.
/// A mountain built from the kit (`landforms`): only its palette, snow and rock come from here.
pub const KIT: Land = Land { base: 40.0, region: 0.0, hills: 0.0, mountains: 1200.0, ridge: 96.0, hill: 58.0, inland: 0.0, rim: 0.6, plateau: 0.0, warp: 0.0, erode_div: 5, water: (0, 1), lift: 0.0, sea: None, snow_line: 1050.0, basalt: 0.25, tops: Tops::Crag, shape: Shape::Kit };
pub const MOUNTAIN: Land = Land { base: 40.0, region: 30.0, hills: 9.0, mountains: 1150.0, ridge: 96.0, hill: 58.0, inland: 0.0, rim: 0.6, plateau: 1.0, warp: 30.0, erode_div: 6, water: (1, 200), lift: 0.4, sea: Some(30.0), snow_line: 902.0, basalt: 0.25, tops: Tops::Crag, shape: Shape::Massif };

pub struct Biome {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    /// what defines it: the materials its ground, rock and buildings are made of
    pub materials: &'static str,
    /// the land it starts as (a map of its own)
    pub about: &'static str,
    /// the terrain recipe for a map of its own; None: none yet
    pub land: Option<Land>,
    /// a fixed map size and height (m) for landforms that need them
    pub fixed: Option<(f32, f32)>,
}

const fn b(id: &'static str, name: &'static str, group: &'static str, materials: &'static str, about: &'static str, land: Option<Land>) -> Biome {
    Biome { id, name, group, materials, about, land, fixed: None }
}

/// The landforms (whole maps) and the final biomes, defined by their materials, in picker
/// order. The first is the starting land.
pub const BIOMES: [Biome; 22] = [
    // first, so a new map starts as the platform (maps.rs `pick` 0)
    Biome {
        id: "platform",
        name: "Platform",
        group: "LANDFORMS",
        materials: "a grid-marked stone slab and one cube",
        about: "an empty level: a 48 m platform, a 2 m cube, sky, sun and fog (no terrain, boots fast)",
        land: Some(VERDANT),
        fixed: Some((crate::platform::SIZE, 128.0)),
    },
    b("temperate", "Starting Land", "LANDFORMS", "soil, withered grass, moss, rock and gravel", "rolling ground, lakes in the hollows, a ring of mountains", Some(VERDANT)),
    Biome {
        id: "mountain",
        name: "The Great Mountain",
        group: "LANDFORMS",
        materials: "every biome's, area by area",
        about: "the world: one massive jagged mountain holding all the areas, up it, round it and through it; snow from 75% up, the infernal core under it, one area at its foot",
        land: Some(MOUNTAIN),
        fixed: Some((4096.0, 1400.0)),
    },
    Biome {
        id: "kit",
        name: "Build Your Own Mountain",
        group: "LANDFORMS",
        materials: "rock, scree, earth and snow",
        about: "a plain at 40 m to build a mountain on from the MOUNTAIN KIT: peaks, ridges, valleys, cirques, tables, volcanoes, deposits, eroded together",
        land: Some(KIT),
        fixed: Some((4096.0, 1600.0)),
    },
    b("pilgrimage", "Pilgrimage", "OUTDOORS", "dead wheat, dry furrowed soil, fieldstone walls, rotten fences and farm timber", "dead fields and farmland", None),
    b("coastal", "Coastal", "OUTDOORS", "wet sand, barnacled stone, driftwood, salt crust and tide pools", "cliffs and beaches on an open sea", None),
    b("swamp", "Swamp", "OUTDOORS", "mud, rotting wood, stagnant water, fungus and algae", "flat drowned marsh of mud hummocks and pools", Some(SWAMP)),
    b("volcanic", "Volcanic", "OUTDOORS", "molten rock, basalt, ash, sulfur and scorched masonry", "black basalt ridges and ash flats", Some(VOLCANIC)),
    b("gothic", "Gothic", "OUTDOORS", "grey ashlar, buttresses, slate roofs, iron and soot", "steep ground for castles, yards and gaols", None),
    b("gilded", "Gilded", "OUTDOORS", "white marble, gold leaf, polished floors and holy ornament", "a high holy district", None),
    b("royal", "Royal Decay", "OUTDOORS", "faded tapestries, cracked tile, tarnished silver and dust", "terraced high ground for a fallen palace", None),
    b("briar", "Briar Conservatory", "OUTDOORS", "iron-framed glass, briars, moss, overgrown beds and blossom", "an overgrown greenhouse round a giant blossom tree", None),
    b("frozen", "Frozen", "OUTDOORS", "snow over stone, ice, frost-cracked rock and pale plaster", "snowbound mountains and frozen walls", Some(PEAKS)),
    b("highland", "Highland", "OUTDOORS", "granite cliffs, scree, alpine grass and wind-worn rock", "broad crags and ridges, eyries on the heights", Some(CRAGS)),
    b("cave", "Cave", "UNDERGROUND", "wet limestone, stalagmites, mud, mineral water, mine timbers and rails", "mines and burrows under a rock roof", None),
    b("sewer", "Sewer", "UNDERGROUND", "slick brick, grime, rusted grates, sludge and pipes", "tunnels and cisterns under the slums", None),
    b("burial", "Burial", "UNDERGROUND", "bone, crypt stone, dust, cobwebs and coffin wood", "dungeons and crypt galleries cut into the rock", None),
    b("clockwork", "Clockwork Underworks", "UNDERGROUND", "brass gears, iron machinery, chains, oiled stone and steam", "machine halls deep in the mountain", None),
    b("crystal", "Crystal", "UNDERGROUND", "mineral crystal, geodes and glassy cave rock", "crystal galleries under the mages' district", None),
    b("library", "Library", "INTERIORS", "wood paneling, books, parchment, carpets and brass", "the mages' halls, tower and the crown archive", None),
    b("dollhouse", "Dollhouse", "INTERIORS", "painted wood, patterned wallpaper, porcelain, lacquer and toy-like surfaces", "a manor interior made like a toy", None),
    b("kitchens", "Royal Kitchens", "INTERIORS", "copper pots, glazed tile, brick ovens, iron ranges and soot", "an industrial kitchen under the palace", None),
];

pub const GROUPS: [&str; 4] = ["LANDFORMS", "OUTDOORS", "UNDERGROUND", "INTERIORS"];

/// An area of the great mountain: a full level-sized place, its biomes (the first sets its
/// ground) and where it is (provisional until the user sets the locations).
pub struct Area {
    pub id: &'static str,
    pub name: &'static str,
    pub biomes: &'static [&'static str],
    pub place: Place,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// on the mountain's surface (its zones in `MOUNTAIN_ZONES`)
    Surface,
    /// inside the mountain (its chambers in worldgen's `CAVERNS`)
    Under,
    /// inside a building of another area
    Inside(&'static str),
}

const fn ar(id: &'static str, name: &'static str, biomes: &'static [&'static str], place: Place) -> Area {
    Area { id, name, biomes, place }
}

/// The final areas.
pub const AREAS: [Area; 23] = [
    ar("pilgrimage", "Pilgrimage Path", &["pilgrimage"], Place::Surface),
    ar("slums", "Flooded Slums", &["coastal", "sewer"], Place::Surface),
    ar("marsh", "Terraced Marsh", &["swamp"], Place::Surface),
    ar("ashcap", "Lower Capital of Ash", &["volcanic"], Place::Surface),
    ar("garrison", "Garrison Yard", &["gothic"], Place::Surface),
    ar("wedding", "Wedding Castle", &["gothic"], Place::Surface),
    ar("gaol", "Hanging Gaol", &["gothic"], Place::Surface),
    ar("briar", "Briar Conservatory", &["briar"], Place::Surface),
    ar("mages", "Mages District", &["library", "crystal"], Place::Surface),
    ar("tower", "Mages Tower", &["library", "crystal"], Place::Surface),
    ar("holy", "Holy District", &["gilded", "royal"], Place::Surface),
    ar("palace", "Crown Palace", &["royal", "gilded"], Place::Surface),
    ar("icewall", "Icewall", &["frozen", "highland"], Place::Surface),
    ar("eyrie", "Dragon Eyrie", &["highland", "frozen"], Place::Surface),
    ar("core", "Infernal Core", &["volcanic"], Place::Under),
    ar("mines", "Infested Mines", &["cave"], Place::Under),
    ar("burrows", "Deep Burrows", &["cave"], Place::Under),
    ar("dungeon", "Watching Dungeon", &["burial"], Place::Under),
    ar("crypts", "Crypt Galleries", &["burial"], Place::Under),
    ar("clockwork", "Clockwork Underworks", &["clockwork"], Place::Under),
    ar("archive", "Crown Archive", &["library", "crystal"], Place::Inside("tower")),
    ar("dollhouse", "Dollhouse", &["dollhouse"], Place::Inside("palace")),
    ar("kitchens", "Royal Kitchens", &["kitchens"], Place::Inside("palace")),
];

pub fn area(id: &str) -> Option<&'static Area> {
    AREAS.iter().find(|a| a.id == id)
}

/// The great mountain's surface zones (PROVISIONAL: the user is setting the locations). Rows:
/// tiers by share of the mountain's height (the foot, lower, middle and upper slopes);
/// columns: the side, going round from the south through the west: S, SW, W, NW, N, NE, E, SE.
/// Entries are area ids, or a biome id for the ground between areas. Above `SNOW_FROM` it is
/// the Icewall, the summit shelf the Dragon Eyrie; the south-west shore is the Flooded Slums.
pub const MOUNTAIN_TIERS: [f32; 4] = [0.0, 0.12, 0.35, 0.55];
pub const SNOW_FROM: f32 = 0.75;
pub const MOUNTAIN_ZONES: [[&str; 8]; 4] = [
    // S           SW        W          NW          N          NE          E           SE
    ["pilgrimage", "slums", "marsh", "pilgrimage", "ashcap", "ashcap", "pilgrimage", "pilgrimage"],
    ["garrison", "slums", "marsh", "gaol", "ashcap", "highland", "briar", "garrison"],
    ["wedding", "mages", "highland", "gaol", "highland", "tower", "briar", "wedding"],
    ["holy", "palace", "highland", "highland", "icewall", "highland", "holy", "palace"],
];

/// The biome a zone entry stands for (an area's first biome, or the biome itself).
pub fn biome_of(id: &str) -> &str {
    area(id).map_or(id, |a| a.biomes[0])
}

/// The ground palette a zone uses (until its biome's own library materials come in).
pub fn tops_of(id: &str) -> Tops {
    match biome_of(id) {
        "pilgrimage" | "royal" | "briar" | "library" => Tops::Verdant,
        "frozen" => Tops::Snow,
        "volcanic" | "burial" | "cave" | "clockwork" => Tops::Ash,
        "swamp" => Tops::Swamp,
        "coastal" | "sewer" => Tops::Lakes,
        _ => Tops::Crag,
    }
}

/// The share of a zone's cliff strata that are black basalt.
pub fn basalt_of(id: &str) -> f32 {
    match biome_of(id) {
        "volcanic" => 0.85,
        "burial" => 0.45,
        _ => 0.25,
    }
}

pub fn by_id(id: &str) -> Option<&'static Biome> {
    BIOMES.iter().find(|b| b.id == id)
}

/// The land a biome id builds (unknown or without a recipe: the starting land).
pub fn land_of(id: &str) -> Land {
    by_id(id).and_then(|b| b.land).unwrap_or(VERDANT)
}

/// The biome's water colours (linear rgb): shallow, deep. The starting land's are the
/// shader's original numbers.
pub fn water_of(id: &str) -> ([f32; 3], [f32; 3]) {
    match id {
        "swamp" => ([0.10, 0.105, 0.045], [0.022, 0.026, 0.008]),
        "frozen" => ([0.12, 0.17, 0.2], [0.014, 0.04, 0.06]),
        "volcanic" => ([0.085, 0.08, 0.07], [0.018, 0.015, 0.012]),
        _ => ([0.11, 0.15, 0.14], [0.012, 0.03, 0.035]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worldgen::{Gen, GRASS, MOSS, MUD, SNOW};

    /// Each built biome makes its kind of land: the share of water, snow, mud and green
    /// ground, the relief. Small maps keep it quick.
    #[test]
    fn built_biomes_make_their_land() {
        let stats = |l: &Land| {
            let g = Gen::new_land(192.0, 128.0, 7, l);
            let (mut wet, mut snow, mut mud, mut green, mut n) = (0, 0, 0, 0, 0);
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for gz in (8..376).step_by(4) {
                for gx in (8..376).step_by(4) {
                    let c = g.column(gx, gz);
                    n += 1;
                    wet += (c.h < g.lake_level) as usize;
                    snow += (c.top == SNOW) as usize;
                    mud += (c.top == MUD) as usize;
                    green += (c.top == GRASS || c.top == MOSS) as usize;
                    lo = lo.min(c.h);
                    hi = hi.max(c.h);
                }
            }
            let f = |k: usize| k as f32 / n as f32;
            (f(wet), f(snow), f(mud), f(green), hi - lo)
        };
        let v = stats(&VERDANT);
        let peaks = stats(&PEAKS);
        let swamp = stats(&SWAMP);
        let volc = stats(&VOLCANIC);
        let crag = stats(&CRAGS);
        assert!(peaks.1 > 0.4, "peaks: snow {:.2}", peaks.1);
        assert!(swamp.2 > 0.15 && swamp.0 > 0.2 && swamp.0 < 0.6 && swamp.4 < v.4, "swamp: mud {:.2} water {:.2} relief {:.1}", swamp.2, swamp.0, swamp.4);
        assert!(volc.3 < 0.05, "volcanic: green {:.2}", volc.3);
        assert!(crag.4 > v.4, "crags: relief {:.1} vs {:.1}", crag.4, v.4);
        assert!(v.3 > 0.3, "verdant: green {:.2}", v.3);
    }

    #[test]
    fn every_area_has_its_place_and_real_biomes() {
        let zones: Vec<&str> = MOUNTAIN_ZONES.iter().flatten().copied().chain(["icewall", "eyrie", "slums"]).collect();
        for z in &zones {
            assert!(area(z).is_some() || by_id(z).is_some(), "zone {z} is neither an area nor a biome");
        }
        for a in &AREAS {
            for b in a.biomes {
                assert!(by_id(b).is_some(), "{} names an unknown biome {b}", a.id);
            }
            match a.place {
                Place::Surface => assert!(zones.contains(&a.id), "{} has no spot on the mountain", a.id),
                Place::Under => assert!(crate::worldgen::cavern_areas().contains(&a.id), "{} has no chamber", a.id),
                Place::Inside(host) => assert!(area(host).is_some(), "{} sits in an unknown area", a.id),
            }
        }
    }

    #[test]
    fn every_biome_has_a_group_and_a_unique_id() {
        for (i, b) in BIOMES.iter().enumerate() {
            assert!(GROUPS.contains(&b.group), "{} has no group", b.id);
            assert!(BIOMES[..i].iter().all(|o| o.id != b.id), "{} twice", b.id);
        }
        assert_eq!(BIOMES[0].land, Some(VERDANT));
    }
}
