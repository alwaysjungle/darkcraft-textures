//! The mountain kit (docs/MOUNTAIN_KIT.md): landform pieces laid on a plain in list order,
//! then eroded in tiles. Each piece is a real landform at its real proportions; its steepness
//! (0..1) picks a value inside the landform's real range (the face angles in the doc).

use crate::noise::*;
use crate::worldgen::Gen;

/// How a piece meets the ground it is laid on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// added to the ground (heights stack): masses, peaks, ridges, volcanoes, ribs, bars
    Add,
    /// the ground filled up to the piece's surface (never lowered): tables, cones, fans, ice
    Raise,
    /// the ground cut down to the piece's floor (never raised): valleys, bowls, passes, hollows
    Carve,
    /// the ground stepped into benches: ledges, terraces
    Bench,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Mass,
    Range,
    Horn,
    Dome,
    HalfDome,
    Worn,
    Needle,
    Tor,
    Strato,
    Cinder,
    Shield,
    Caldera,
    Arete,
    Ridge,
    Spur,
    Hogback,
    Cuesta,
    Escarpment,
    Buttress,
    Col,
    Notch,
    Cirque,
    UValley,
    VValley,
    Hanging,
    Gorge,
    Couloir,
    Step,
    Cliff,
    Ledges,
    Talus,
    Fan,
    Moraine,
    EndMoraine,
    Landslide,
    RockGlacier,
    Plateau,
    Mesa,
    Butte,
    Terraces,
    Lake,
    Glacier,
    Sinkhole,
}

/// A kind's id (in the file), name, group, default length x width x height (m; for cuts the
/// height is the depth), mode, rock hardness and what it is.
pub struct Info {
    pub kind: Kind,
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub size: (f32, f32, f32),
    pub mode: Mode,
    pub hard: f32,
    pub about: &'static str,
}

const fn k(kind: Kind, id: &'static str, name: &'static str, group: &'static str, size: (f32, f32, f32), mode: Mode, hard: f32, about: &'static str) -> Info {
    Info { kind, id, name, group, size, mode, hard, about }
}

use Kind::*;
use Mode::*;

pub const KINDS: [Info; 43] = [
    k(Mass, "mass", "Mountain Mass", "MASSES", (2400.0, 2400.0, 700.0), Add, 0.0, "the broad body a mountain grows from: a concave foot rising into rounded shoulders"),
    k(Range, "range", "Mountain Range", "MASSES", (3000.0, 1100.0, 600.0), Add, 0.0, "a long massif with a crest of several summits"),
    k(Horn, "horn", "Horn", "PEAKS", (1600.0, 1600.0, 900.0), Add, 0.15, "pyramidal peak (Matterhorn): four faces at 45-60 deg, aretes on the corners"),
    k(Dome, "dome", "Dome", "PEAKS", (1200.0, 1200.0, 450.0), Add, 0.35, "granite dome: convex, steepening to 30-45 deg"),
    k(HalfDome, "halfdome", "Half Dome", "PEAKS", (1200.0, 1200.0, 450.0), Add, 0.7, "a dome sheared off on one side (+length): a sheer 80-90 deg face"),
    k(Worn, "worn", "Worn Summit", "PEAKS", (1500.0, 1500.0, 350.0), Add, 0.0, "an old rounded summit, 15-30 deg"),
    k(Needle, "needle", "Needle", "PEAKS", (120.0, 120.0, 250.0), Add, 0.85, "rock spire (aiguille): 75-88 deg walls"),
    k(Tor, "tor", "Tor", "PEAKS", (30.0, 30.0, 12.0), Add, 0.9, "a stacked rock heap on a crest, 5-30 m"),
    k(Strato, "strato", "Stratovolcano", "VOLCANIC", (6000.0, 6000.0, 1300.0), Add, 0.0, "concave cone (Fuji): 30-38 deg at the top easing to 5-10 deg, summit crater"),
    k(Cinder, "cinder", "Cinder Cone", "VOLCANIC", (760.0, 760.0, 150.0), Add, 0.0, "straight 30-33 deg cone round a wide crater"),
    k(Shield, "shield", "Shield Volcano", "VOLCANIC", (8000.0, 8000.0, 600.0), Add, 0.0, "a very wide dome, 2-10 deg"),
    k(Caldera, "caldera", "Caldera", "VOLCANIC", (3000.0, 3000.0, 400.0), Add, 0.3, "a ring rim round a flat sunken floor, inner walls 30-55 deg"),
    k(Arete, "arete", "Arete", "RIDGES", (1200.0, 500.0, 400.0), Add, 0.4, "knife-edge ridge, flanks 45-60 deg, high end at -length"),
    k(Ridge, "ridge", "Rounded Ridge", "RIDGES", (1500.0, 700.0, 300.0), Add, 0.0, "a ridge with 20-35 deg flanks"),
    k(Spur, "spur", "Spur and Shoulder", "RIDGES", (1200.0, 500.0, 400.0), Add, 0.1, "a ridge stepping down from a peak (-length) with a level shoulder"),
    k(Hogback, "hogback", "Hogback", "RIDGES", (1000.0, 300.0, 120.0), Add, 0.6, "tilted strata standing as a ridge, both sides 30-45 deg"),
    k(Cuesta, "cuesta", "Cuesta", "RIDGES", (2000.0, 1200.0, 200.0), Add, 0.5, "a gentle 5-20 deg dip slope ending in a 30-60 deg scarp (+width)"),
    k(Escarpment, "escarp", "Escarpment", "RIDGES", (2000.0, 600.0, 150.0), Add, 0.5, "a long step: high ground (-width) ending in a 45-70 deg edge"),
    k(Buttress, "buttress", "Buttress", "RIDGES", (300.0, 80.0, 120.0), Add, 0.7, "a rock rib standing out of a face, top at -length"),
    k(Col, "col", "Col (Saddle)", "PASSES AND BOWLS", (600.0, 600.0, 120.0), Carve, 0.0, "a saddle cut into a ridge running along the length"),
    k(Notch, "notch", "Notch", "PASSES AND BOWLS", (300.0, 150.0, 60.0), Carve, 0.4, "a narrow V gap through a ridge (the way through runs along the length)"),
    k(Cirque, "cirque", "Cirque", "PASSES AND BOWLS", (1000.0, 1000.0, 20.0), Carve, 0.3, "a bowl under a 45-70 deg headwall, opening at +length, floor dug 10-30 m below its lip"),
    k(UValley, "uvalley", "U Valley", "VALLEYS", (4000.0, 1200.0, 450.0), Carve, 0.2, "glacial trough: flat floor, walls 40-70 deg, head at -length"),
    k(VValley, "vvalley", "V Valley", "VALLEYS", (3000.0, 800.0, 300.0), Carve, 0.0, "river valley, sides 20-35 deg, head at -length"),
    k(Hanging, "hanging", "Hanging Valley", "VALLEYS", (1500.0, 700.0, 200.0), Carve, 0.2, "a U valley ending in a step at +length, above a main trough"),
    k(Gorge, "gorge", "Gorge", "VALLEYS", (1500.0, 120.0, 150.0), Carve, 0.6, "a canyon with 70-86 deg walls, deeper than wide"),
    k(Couloir, "couloir", "Couloir", "VALLEYS", (600.0, 40.0, 15.0), Carve, 0.0, "a steep chute cut into a face, top at -length"),
    k(Step, "step", "Valley Step", "VALLEYS", (120.0, 800.0, 60.0), Add, 0.7, "a rock bar across a valley floor (the valley runs along the length; steep side at +length)"),
    k(Cliff, "cliff", "Cliff", "FACES", (800.0, 160.0, 120.0), Add, 0.8, "a 70-90 deg wall: high ground at -width"),
    k(Ledges, "ledges", "Ledges", "FACES", (400.0, 400.0, 6.0), Bench, 0.6, "the ground stepped into strata benches (height = the step)"),
    k(Talus, "talus", "Talus Cone", "DEPOSITS", (240.0, 240.0, 80.0), Raise, 0.0, "a straight 32-37 deg scree cone, apex at the centre against a cliff at -length"),
    k(Fan, "fan", "Alluvial Fan", "DEPOSITS", (1200.0, 1200.0, 60.0), Raise, 0.0, "a 2-8 deg cone spreading from a valley mouth (the centre) toward +length"),
    k(Moraine, "moraine", "Lateral Moraine", "DEPOSITS", (1500.0, 120.0, 40.0), Add, 0.0, "a hummocky ridge of glacier rubble, sides 25-35 deg"),
    k(EndMoraine, "endmoraine", "End Moraine", "DEPOSITS", (800.0, 120.0, 40.0), Add, 0.0, "a rubble arc bulging toward +length where a glacier ended"),
    k(Landslide, "landslide", "Landslide", "DEPOSITS", (600.0, 400.0, 40.0), Add, 0.0, "a torn scarp (-length) above a hummocky lobe (+length)"),
    k(RockGlacier, "rockglacier", "Rock Glacier", "DEPOSITS", (600.0, 300.0, 30.0), Add, 0.0, "a ridged tongue of rubble with a 35-45 deg front at +length"),
    k(Plateau, "plateau", "Plateau", "TABLES", (1500.0, 1500.0, 250.0), Raise, 0.5, "a flat top with 55-75 deg edges"),
    k(Mesa, "mesa", "Mesa", "TABLES", (600.0, 600.0, 150.0), Raise, 0.6, "a cap-rock cliff over a 30-40 deg talus apron, wider than high"),
    k(Butte, "butte", "Butte", "TABLES", (200.0, 200.0, 160.0), Raise, 0.7, "a mesa about as wide as high"),
    k(Terraces, "terraces", "Terraces", "TABLES", (800.0, 400.0, 15.0), Bench, 0.2, "broad flat steps (height = the step)"),
    k(Lake, "lake", "Lake Basin", "WATER AND ICE", (500.0, 400.0, 25.0), Carve, 0.0, "a hollow for a lake or tarn"),
    k(Glacier, "glacier", "Glacier", "WATER AND ICE", (2000.0, 600.0, 60.0), Raise, 0.0, "a smooth ice fill in a valley, convex across, head at -length"),
    k(Sinkhole, "sinkhole", "Sinkhole", "WATER AND ICE", (120.0, 120.0, 30.0), Carve, 0.0, "a round hollow with 20-40 deg sides"),
];

pub fn info(kind: Kind) -> &'static Info {
    KINDS.iter().find(|i| i.kind == kind).expect("every kind has a row")
}

pub fn by_id(id: &str) -> Option<&'static Info> {
    KINDS.iter().find(|i| i.id == id)
}

/// One placed landform. Lengths in metres; `turn` in degrees (the length runs along +x at 0);
/// `steep`, `rough` and `hard` 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub kind: Kind,
    pub x: f32,
    pub z: f32,
    pub turn: f32,
    pub len: f32,
    pub wid: f32,
    pub h: f32,
    pub steep: f32,
    pub rough: f32,
    pub hard: f32,
    pub seed: u32,
}

impl Piece {
    /// A piece of `kind` at (x, z) at its real default size.
    pub fn new(kind: Kind, x: f32, z: f32) -> Piece {
        let i = info(kind);
        let (len, wid, h) = i.size;
        let seed = hash(x as i32, z as i32, kind as i32, 0x6b17) % 100_000;
        Piece { kind, x, z, turn: 0.0, len, wid, h, steep: 0.5, rough: 0.5, hard: i.hard, seed }
    }

    /// The piece as a line of `landforms.txt`.
    pub fn line(&self) -> String {
        format!("{} {} {} {} {} {} {} {} {} {} {}", info(self.kind).id, self.x, self.z, self.turn, self.len, self.wid, self.h, self.steep, self.rough, self.hard, self.seed)
    }

    pub fn parse(line: &str) -> Option<Piece> {
        let t: Vec<&str> = line.split_whitespace().collect();
        let kind = by_id(t.first()?)?.kind;
        let f = |i: usize| t.get(i).and_then(|s| s.parse::<f32>().ok());
        let mut p = Piece::new(kind, f(1)?, f(2)?);
        let fields = [&mut p.turn, &mut p.len, &mut p.wid, &mut p.h, &mut p.steep, &mut p.rough, &mut p.hard];
        for (i, v) in fields.into_iter().enumerate() {
            if let Some(x) = f(3 + i) {
                *v = x;
            }
        }
        if let Some(s) = t.get(10).and_then(|s| s.parse().ok()) {
            p.seed = s;
        }
        p.len = p.len.max(2.0);
        p.wid = p.wid.max(2.0);
        Some(p)
    }

    /// How far past its length and width (share) the piece reaches: tables and cones run on
    /// down until they meet the ground.
    fn reach(&self) -> f32 {
        if info(self.kind).mode == Raise { 1.6 } else { 1.05 }
    }

    /// How far (m) the outline wanders (domain warp), so no piece is a clean geometric shape.
    fn warp(&self) -> f32 {
        self.len.min(self.wid) * 0.04
    }

    /// The cells (x0, z0, x1, z1; x1 and z1 past the end) the piece can change on an `n` grid.
    pub fn bounds(&self, n: usize) -> [usize; 4] {
        let (s, c) = self.turn.to_radians().sin_cos();
        let (a, b) = (self.len * 0.5 * self.reach() + self.warp(), self.wid * 0.5 * self.reach() + self.warp());
        let (ex, ez) = (a * c.abs() + b * s.abs(), a * s.abs() + b * c.abs());
        let cl = |v: f32| (v.max(0.0) as usize).min(n);
        [cl(self.x - ex - 1.0), cl(self.z - ez - 1.0), cl(self.x + ex + 2.0), cl(self.z + ez + 2.0)]
    }
}

/// The pieces in a map's `landforms.txt` (none when there is no file).
pub fn read(path: &str) -> Vec<Piece> {
    std::fs::read_to_string(path).map(|s| s.lines().filter(|l| !l.trim_start().starts_with('#')).filter_map(Piece::parse).collect()).unwrap_or_default()
}

pub fn write(path: &str, pieces: &[Piece]) -> std::io::Result<()> {
    let mut s = String::from("# kind x z turn length width height steep rough hard seed (docs/MOUNTAIN_KIT.md)\n");
    for p in pieces {
        s += &p.line();
        s.push('\n');
    }
    std::fs::write(path, s)
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Falls from 1 to 0 as `x` goes from `a` to `b` (smooth).
fn fall(a: f32, b: f32, x: f32) -> f32 {
    1.0 - smoothstep(a, b, x)
}

/// The ground the piece is laid on, sampled before it: at its centre and at the two ends of
/// its length (a valley's floor runs from one to the other).
struct Ground {
    c: f32,
    a: f32,
    b: f32,
}

/// The plain every kit map starts as: 40 m, gently rolling.
pub fn plain(x: f32, z: f32, seed: u32) -> f32 {
    40.0 + fbm2(x / 420.0, z / 420.0, 4, seed + 1) * 5.0 + fbm2(x / 70.0, z / 70.0, 3, seed + 2) * 0.8
}

/// Craggy relief for a piece's rock (about -0.6..0.6): broad lumps and sharp crests.
fn crag(x: f32, z: f32, scale: f32, seed: u32) -> f32 {
    fbm2(x / scale, z / scale, 5, seed + 11) * 0.55 + (ridged2(x / (scale * 0.6), z / (scale * 0.6), 4, seed + 12) - 0.35) * 0.9
}

/// Ridged noise round a circle (no seam): crests run outward along the radius, wandering as
/// they go. `a` = bearing, `r` = radius share, `k` = how many crests round the circle (about).
fn radial_ridges(a: f32, r: f32, k: f32, oct: u32, seed: u32) -> f32 {
    let (mut s, mut amp, mut f, mut n, mut prev) = (0.0, 1.0, 1.0, 0.0, 1.0);
    for i in 0..oct {
        let v = 1.0 - perlin3(a.cos() * k * f, a.sin() * k * f, r * 2.2 * f, seed.wrapping_add(i * 71)).abs() * 1.35;
        let v = v.clamp(0.0, 1.0);
        let v = v * v;
        s += v * amp * prev;
        prev = v;
        n += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    s / n
}

/// A piece's height profile at local (u, v) (shares of the half length and half width, about
/// -1..1) and (um, vm) (the same in metres), over the ground `cur` here: the new height, and
/// how much of this spot is the piece's own rock (0..1, for its hardness).
fn shape(p: &Piece, g: &Ground, u: f32, v: f32, um: f32, vm: f32, cur: f32, x: f32, z: f32) -> (f32, f32) {
    let s = p.steep.clamp(0.0, 1.0);
    let hh = p.h;
    let t = (u * u + v * v).sqrt();
    let a = ((u + 1.0) * 0.5).clamp(0.0, 1.0); // 0 at -length, 1 at +length
    let ends = fall(0.7, 1.0, u.abs());
    let tan = |deg: f32| deg.to_radians().tan();
    let scale = (p.len.max(p.wid) * 0.12).clamp(6.0, 300.0);
    let rock = |frac: f32| p.rough * hh * 0.10 * frac.clamp(0.0, 1.0) * crag(x, z, scale, p.seed);
    let wild = 0.4 + p.rough;
    // round pieces: the summit sits off centre and the foot pulls in and out with the bearing
    // (only ever inside the outline), so no two are alike; `tr` is the radius share over that
    let lean = 1.0 - t.min(1.0);
    let (uu, vv) = (u - (rnd(p.seed as i32, 1, 0, 9) - 0.5) * 0.2 * lean, v - (rnd(p.seed as i32, 2, 0, 9) - 0.5) * 0.2 * lean);
    let th = vv.atan2(uu);
    let wob = 1.0 - 0.16 * wild * (fbm2(th.cos() * 1.4 + 3.1, th.sin() * 1.4, 3, p.seed + 9) * 0.5 + 0.5).clamp(0.0, 1.0);
    let tr = (uu * uu + vv * vv).sqrt() / wob;
    // the flanks' spurs and gullies, strongest half way up (none at the top or the foot):
    // radial on round pieces, running down the flanks on long ones
    let flank = |prof: f32| (4.0 * prof * (1.0 - prof)).clamp(0.0, 1.0);
    let spokes = |prof: f32, k: f32, amp: f32| prof + (radial_ridges(th, tr, k, 4, p.seed + 13) - 0.4) * amp * wild * flank(prof);
    let lam = (p.wid * 0.16).max(3.0);
    let ribs = |prof: f32, amp: f32| prof + (ridged2(um / lam, vm.abs() / (lam * 2.5) + 4.0, 4, p.seed + 14) - 0.38) * amp * wild * flank(prof);
    // long pieces: the crest wanders (never past the sides) and rises and falls
    let vw = v - 0.12 * wild * fbm2(um / (p.len * 0.3).max(1.0), 1.7, 3, p.seed + 15) * (1.0 - v.abs()).max(0.0);
    let crest = 1.0 + 0.16 * wild * fbm2(um / (p.len * 0.2).max(1.0), 5.3, 3, p.seed + 16);
    // Add: a height on top of the ground; it must reach 0 at the piece's edge
    let add = |prof: f32| {
        let prof = prof.max(0.0);
        let d = prof * hh + rock(prof);
        (cur + d, (prof * 4.0).min(1.0))
    };
    match p.kind {
        Mass => {
            let base = fall(0.0, 1.0, tr).powf(1.4);
            let tops = base * (1.0 + 0.35 * wild * (ridged2(x / (p.len * 0.22), z / (p.len * 0.22), 3, p.seed + 17) - 0.45));
            add(spokes(tops, 9.0, 0.3))
        }
        Range => {
            let peaks = 0.72 + 0.28 * ridged2(um / (p.len * 0.18), 3.7, 3, p.seed + 5);
            add(ribs(crest * peaks * fall(0.0, 1.0, vw.abs()).powf(1.3) * fall(0.55, 1.0, u.abs()), 0.3))
        }
        Horn => {
            let rho = lerp(tr, uu.abs().max(vv.abs()) / wob, 0.75).min(1.0);
            add(spokes((1.0 - rho).powf(lerp(1.6, 1.15, s)) * fall(0.92, 1.0, t.max(u.abs().max(v.abs()))), 14.0, 0.22))
        }
        Dome => add(spokes((1.0 - tr * tr).max(0.0).powf(lerp(0.95, 0.55, s)), 10.0, 0.08)),
        HalfDome => {
            let dome = spokes((1.0 - tr * tr).max(0.0).powf(lerp(0.95, 0.55, s)), 10.0, 0.08);
            add(dome * fall(-0.02, lerp(0.14, 0.04, s), u))
        }
        Worn => {
            let e = (-3.0f32).exp();
            add(spokes(((-3.0 * tr * tr).exp() - e).max(0.0) / (1.0 - e), 8.0, 0.16))
        }
        Needle => {
            let r0 = 0.5;
            let top = 1.0 - 0.35 * (tr.min(r0) / r0).powf(1.5);
            add(spokes(top * fall(r0, 1.0, tr).powf(lerp(1.2, 0.45, s)), 6.0, 0.12))
        }
        Tor => {
            let base = (1.0 - t * t).max(0.0) * 3.0 + fbm2(x / 4.0, z / 4.0, 2, p.seed) * 0.5;
            let q = base.max(0.0);
            add((q.floor() + smoothstep(0.6, 1.0, q.fract())) / 3.0)
        }
        Strato => {
            let c: f32 = 0.06;
            let e = lerp(2.2, 1.6, s);
            let rim = (1.0 - c).powf(e);
            if tr < c {
                add(rim - 0.05 * (1.0 - (tr / c).powi(2)))
            } else {
                add(spokes((1.0 - tr).max(0.0).powf(e), 26.0, 0.16))
            }
        }
        Cinder => {
            let c = 0.35;
            add(if tr < c { 1.0 - 0.35 * (1.0 - (tr / c).powi(2)) } else { spokes(((1.0 - tr) / (1.0 - c)).max(0.0).powf(lerp(1.15, 1.0, s)), 30.0, 0.04) })
        }
        Shield => add(spokes((1.0 - tr.powf(lerp(2.4, 1.6, s))).max(0.0).powf(1.3), 7.0, 0.10)),
        Caldera => {
            let (ri, floor) = (0.62, 0.3);
            add(if tr > ri { spokes(((1.0 - tr) / (1.0 - ri)).max(0.0).powf(1.4), 18.0, 0.12) } else { floor + (1.0 - floor) * smoothstep(ri - lerp(0.2, 0.07, s), ri, tr) })
        }
        Arete => {
            let teeth = 1.0 + p.rough * 0.08 * (ridged2(um / 45.0, 1.3, 3, p.seed + 3) - 0.4) * 2.0;
            add(ribs((1.0 - 0.3 * a) * ends * (1.0 - vw.abs()).max(0.0).powf(lerp(1.25, 0.9, s)) * teeth * crest, 0.2))
        }
        Ridge => add(ribs((1.0 - 0.2 * a) * ends * crest * fall(0.0, 1.0, vw.abs()).powf(lerp(1.7, 1.0, s)), 0.22)),
        Spur => {
            let along = if a < 0.35 {
                1.0 - 0.45 * smoothstep(0.0, 0.35, a)
            } else if a < 0.6 {
                0.55 - 0.05 * (a - 0.35) / 0.25
            } else {
                0.5 * fall(0.6, 1.0, a)
            };
            add(ribs(along * fall(0.0, 1.0, vw.abs()).powf(1.2) * fall(0.85, 1.0, u.abs()), 0.22))
        }
        Hogback => {
            let cross = if vw < 0.0 { (1.0 + vw / 0.6).max(0.0) } else { (1.0 - vw / lerp(0.5, 0.3, s)).max(0.0) };
            let bands = 1.0 + 0.04 * ((cur + um * 0.1) / 3.0).sin();
            add(ribs(cross.powf(0.9) * ends * bands * crest, 0.08))
        }
        Cuesta => {
            let v0 = 0.6;
            let cross = if vw < v0 { ((vw + 1.0) / (1.0 + v0)).max(0.0) } else { fall(v0, v0 + lerp(0.4, 0.12, s), vw) };
            add(ribs(cross * ends, 0.14))
        }
        Escarpment | Cliff => {
            let w = if p.kind == Cliff { lerp(0.12, 0.03, s) } else { lerp(0.6, 0.15, s) };
            let cross = smoothstep(-1.0, -0.8, v) * if vw < 0.0 { 1.0 - 0.05 * (vw + 0.8).max(0.0) } else { fall(0.0, w, vw) };
            let ledge = if p.kind == Cliff { 1.0 + p.rough * 0.04 * (((cur + crag(x, z, 20.0, p.seed)) / 5.0).fract() - 0.5) } else { 1.0 };
            add(ribs(cross * ends * ledge, if p.kind == Cliff { 0.1 } else { 0.15 }))
        }
        Buttress => add(ribs((1.0 - a).powf(1.2) * (1.0 - v.abs()).max(0.0).powf(0.8) * fall(0.85, 1.0, u.abs()), 0.08)),
        Step => {
            let bar = if u < 0.0 { smoothstep(-1.0, 0.0, u) } else { fall(0.0, lerp(0.5, 0.15, s), u) };
            add(bar * fall(0.8, 1.0, v.abs()))
        }
        Moraine => {
            let hum = 1.0 + 0.25 * fbm2(x / 35.0, z / 35.0, 3, p.seed);
            add(fall(0.0, 1.0, v.abs()).powf(1.2) * ends * hum)
        }
        EndMoraine => {
            let r = (um * um + vm * vm).sqrt() / (p.len * 0.5);
            let d = (r - 1.0).abs() * p.len / p.wid;
            let side = smoothstep(-0.3, 0.1, um / (um.abs() + vm.abs() + 1e-3));
            let hum = 1.0 + 0.25 * fbm2(x / 30.0, z / 30.0, 3, p.seed);
            add(fall(0.0, 1.0, d).powf(1.2) * side * hum)
        }
        Landslide => {
            let scarp = -smoothstep(-1.0, -0.6, u) * fall(-0.55, -0.2, u);
            let lobe = smoothstep(-0.2, 0.2, u) * fall(0.6, 1.0, u) * (0.8 + 0.3 * fbm2(x / 25.0, z / 25.0, 3, p.seed));
            let d = (scarp + lobe * 0.8) * fall(0.5, 1.0, v.abs());
            (cur + d * hh, (d.abs() * 4.0).min(1.0))
        }
        RockGlacier => {
            let front = fall(lerp(0.8, 0.92, s), 1.0, u);
            let ridges = 1.0 + 0.18 * (u * std::f32::consts::PI * 7.0 + v * v * 4.0).sin();
            add(fall(0.5, 1.0, v.abs()) * front * smoothstep(-1.0, -0.6, u) * ridges)
        }
        // Raise: a surface the ground fills up to; past the outline it runs on down (into the
        // ground) and fades out by `reach`
        Plateau | Mesa | Butte => {
            let tq = (u.abs().powi(4) + v.abs().powi(4)).powf(0.25);
            let tr = lerp(t, tq, if p.kind == Plateau { 0.6 } else { 0.2 });
            let prof = if p.kind == Plateau {
                let e = lerp(0.75, 0.9, s);
                if tr < e { 1.0 } else { 1.0 - (tr - e) / (1.0 - e) }
            } else {
                let (t0, t1) = (0.62, lerp(0.7, 0.65, s));
                if tr < t0 {
                    1.0
                } else if tr < t1 {
                    1.0 - 0.45 * smoothstep(t0, t1, tr)
                } else {
                    0.55 * (1.0 - (tr - t1) / (1.0 - t1))
                }
            };
            let surf = g.c + prof * hh + p.rough * hh * 0.03 * crag(x, z, scale, p.seed) * prof.clamp(0.0, 1.0);
            raise(cur, surf, tr)
        }
        Talus => {
            let d = (um * um + vm * vm).sqrt() + (-um).max(0.0) * 3.0;
            raise(cur, g.c + hh - d * tan(lerp(32.0, 37.0, s)), t)
        }
        Fan => {
            let ang = vm.atan2(um).abs().to_degrees();
            let d = (um * um + vm * vm).sqrt() / (p.len * 0.5);
            let surf = g.c + hh * (1.0 - d).max(0.0).powf(lerp(1.3, 1.7, s)) - (d - 1.0).max(0.0) * hh * 0.5;
            let (h2, w) = raise(cur, surf, t);
            let k = fall(55.0, 80.0, ang);
            (lerp(cur, h2, k), w * k)
        }
        Glacier => {
            let surf = lerp(g.a, g.b, a) + hh * (1.0 - v * v).max(0.0).sqrt();
            let m = fall(0.85, 1.0, v.abs()) * smoothstep(-1.0, -0.85, u) * fall(0.85, 1.0, u);
            (lerp(cur, cur.max(surf), m), 0.0)
        }
        // Carve: a floor the ground is cut down to, faded out at the outline
        Col => carve(cur, g.c - hh * (1.0 - u * u).max(0.0).powf(1.5) + v * v * hh * 0.3, fall(0.8, 1.0, t)),
        Notch => carve(cur, g.c - hh + vm.abs() * tan(lerp(45.0, 70.0, s)), fall(0.8, 1.0, u.abs())),
        Cirque => {
            let r = if u < 0.0 { t } else { v.abs() };
            let floor = g.b - hh * fall(0.3, 1.0, u);
            let rf = 0.55;
            let wall = floor + (r - rf).max(0.0) * p.wid * 0.5 * tan(lerp(45.0, 70.0, s));
            carve(cur, wall, fall(0.9, 1.05, r) * fall(0.9, 1.0, u))
        }
        UValley | VValley | Hanging | Gorge => {
            let floor = lerp(g.a - hh, g.b - hh * if p.kind == Hanging { 1.0 } else { 0.15 }, a).min(g.a - hh);
            // the head closes in a round end
            let ve = if u < -0.8 { (v * v + ((u + 0.8) / 0.2).powi(2)).sqrt() } else { v.abs() };
            let vem = ve * p.wid * 0.5;
            let wall = match p.kind {
                VValley => floor + (vem - 3.0).max(0.0) * tan(lerp(20.0, 35.0, s)),
                Gorge => floor + (vem - lerp(10.0, 4.0, s)).max(0.0) * tan(lerp(70.0, 86.0, s)),
                _ => floor + hh * 1.4 * ve.powf(lerp(2.0, 4.0, s)),
            };
            let mouth = if p.kind == Hanging { 1.0 } else { fall(0.85, 1.0, u) };
            carve(cur, wall, fall(0.85, 1.0, ve) * mouth)
        }
        Couloir => {
            let d = hh * (1.0 - v * v).max(0.0).powf(0.7) * smoothstep(-1.0, -0.6, u) * fall(0.7, 1.0, u);
            (cur - d, 0.0)
        }
        Lake => carve(cur, g.c - hh * (1.0 - t * t).max(0.0), fall(0.85, 1.0, t)),
        Sinkhole => carve(cur, g.c - hh + (um * um + vm * vm).sqrt() * tan(lerp(20.0, 40.0, s)), fall(0.85, 1.0, t)),
        Ledges | Terraces => {
            let sp = hh.max(0.5);
            let q = cur / sp;
            let rise = if p.kind == Terraces { smoothstep(0.8, 1.0, q.fract()) } else { smoothstep(lerp(0.4, 0.7, s), 1.0, q.fract()) };
            let m = fall(0.75, 1.0, t) * 0.85;
            (lerp(cur, (q.floor() + rise) * sp, m), m)
        }
    }
}

/// The ground filled up to `surf` (never lowered), fading out between the outline (t = 1) and
/// the reach (1.6).
fn raise(cur: f32, surf: f32, t: f32) -> (f32, f32) {
    let m = fall(1.0, 1.6, t);
    let h = lerp(cur, smax(cur, surf, 4.0), m);
    (h, if surf > cur { m } else { 0.0 })
}

/// The ground cut down to `floor` (never raised), by `m` (0..1).
fn carve(cur: f32, floor: f32, m: f32) -> (f32, f32) {
    (lerp(cur, smin(cur, floor, 6.0), m), m * 0.5)
}

/// Lays the pieces on the plain, in order: the heights before erosion and each cell's rock
/// hardness (0..1).
pub fn lay(pieces: &[Piece], n: usize, seed: u32) -> (Vec<f32>, Vec<f32>) {
    let mut h = vec![0.0f32; n * n];
    rows(&mut h, n, 0, n, |z, row| {
        for (x, v) in row.iter_mut().enumerate() {
            *v = plain(x as f32, z as f32, seed);
        }
    });
    let mut hard = vec![0.0f32; n * n];
    for p in pieces {
        let at = |h: &[f32], u: f32| {
            let (s, c) = p.turn.to_radians().sin_cos();
            let (x, z) = (p.x + c * u * p.len * 0.5, p.z + s * u * p.len * 0.5);
            let (i, j) = ((x.round().max(0.0) as usize).min(n - 1), (z.round().max(0.0) as usize).min(n - 1));
            h[j * n + i]
        };
        let g = Ground { c: at(&h, 0.0), a: at(&h, -1.0), b: at(&h, 1.0) };
        let [x0, z0, x1, z1] = p.bounds(n);
        if x0 >= x1 || z0 >= z1 {
            continue;
        }
        let (s, c) = p.turn.to_radians().sin_cos();
        let (hl, hw, wa) = (p.len * 0.5, p.wid * 0.5, p.warp());
        let wl = (p.len.max(p.wid) * 0.5).max(8.0);
        let reach = p.reach();
        // the piece's own rows of both fields at once
        let mut hh: Vec<(usize, &mut [f32], &mut [f32])> = h[z0 * n..z1 * n].chunks_mut(n).zip(hard[z0 * n..z1 * n].chunks_mut(n)).enumerate().map(|(i, (a, b))| (z0 + i, a, b)).collect();
        let nt = std::thread::available_parallelism().map_or(4, |c| c.get()).clamp(1, 16);
        let per = hh.len().div_ceil(nt).max(1);
        std::thread::scope(|sc| {
            for part in hh.chunks_mut(per) {
                let g = &g;
                sc.spawn(move || {
                    for (z, hr, kr) in part.iter_mut() {
                        let zf = *z as f32;
                        for x in x0..x1 {
                            let xf = x as f32;
                            let wx = xf + fbm2(xf / wl, zf / wl, 3, p.seed + 1) * wa;
                            let wz = zf + fbm2(xf / wl + 7.7, zf / wl, 3, p.seed + 2) * wa;
                            let (dx, dz) = (wx - p.x, wz - p.z);
                            let (um, vm) = (dx * c + dz * s, -dx * s + dz * c);
                            let (u, v) = (um / hl, vm / hw);
                            if u.abs() > reach || v.abs() > reach {
                                continue;
                            }
                            let (nh, w) = shape(p, g, u, v, um, vm, hr[x], xf, zf);
                            hr[x] = nh;
                            if w > 0.0 {
                                kr[x] = kr[x].max(p.hard * w.min(1.0));
                            }
                        }
                    }
                });
            }
        });
    }
    (h, hard)
}

/// Rows `z0..z1` of an `n`-wide grid, in parallel.
fn rows(out: &mut [f32], n: usize, z0: usize, z1: usize, f: impl Fn(usize, &mut [f32]) + Sync) {
    let nt = std::thread::available_parallelism().map_or(4, |c| c.get()).clamp(1, 16);
    let per = (z1 - z0).div_ceil(nt).max(1);
    std::thread::scope(|sc| {
        for (t, part) in out[z0 * n..z1 * n].chunks_mut(per * n).enumerate() {
            let f = &f;
            sc.spawn(move || {
                for (i, row) in part.chunks_mut(n).enumerate() {
                    f(z0 + t * per + i, row);
                }
            });
        }
    });
}

// ---- erosion in tiles ----

/// Each tile erodes its own copy (its core plus an apron), and only its core (plus a seam
/// either side, cross-faded with the neighbour) is kept. A droplet lives 70 steps, so the
/// apron holds every path that reaches the core.
const TILE: usize = 256;
const APRON: usize = 96;
const SEAM: usize = 16;

/// The eroded land: heights, water flow, deposit.
pub struct Eroded {
    pub h: Vec<f32>,
    pub flow: Vec<f32>,
    pub dep: Vec<f32>,
}

struct Grid {
    n: usize,
    nt: usize,
    cs: usize,
    w: usize,
}

impl Grid {
    fn new(n: usize) -> Grid {
        let nt = n.div_ceil(TILE).max(1);
        let cs = n.div_ceil(nt);
        Grid { n, nt, cs, w: (cs + 2 * APRON).min(n) }
    }

    fn core(&self, i: usize) -> (usize, usize) {
        (i * self.cs, ((i + 1) * self.cs).min(self.n))
    }

    /// Where tile `i`'s window starts (it is `w` cells wide, inside the map).
    fn win(&self, i: usize) -> usize {
        self.core(i).0.saturating_sub(APRON).min(self.n - self.w)
    }

    /// The cells tile `i` writes (its core and the seams).
    fn reach(&self, i: usize) -> (usize, usize) {
        let (c0, c1) = self.core(i);
        (if i > 0 { c0 - SEAM } else { 0 }, if i + 1 < self.nt { (c1 + SEAM).min(self.n) } else { self.n })
    }

    /// Tile `i`'s share of cell `x`: the shares of the tiles over a cell add up to 1.
    fn weight(&self, i: usize, x: usize) -> f32 {
        let (c0, c1) = self.core(i);
        let ramp = |c: usize| smoothstep(c as f32 - SEAM as f32, c as f32 + SEAM as f32, x as f32 + 0.5);
        let mut w = 1.0;
        if i > 0 {
            w *= ramp(c0);
        }
        if i + 1 < self.nt {
            w *= 1.0 - ramp(c1);
        }
        w
    }
}

fn overlap(a: (usize, usize), b: (usize, usize)) -> bool {
    a.0 < b.1 && b.0 < a.1
}

/// Erodes the whole land.
pub fn erode_all(pre: &[f32], hard: &[f32], n: usize, seed: u32, div: usize, max_h: f32) -> Eroded {
    let mut e = Eroded { h: vec![0.0; n * n], flow: vec![0.0; n * n], dep: vec![0.0; n * n] };
    erode_region(&mut e, pre, hard, n, seed, div, max_h, [0, 0, n, n]);
    e
}

/// Erodes again where the land before erosion changed inside `dirty` (cells x0, z0, x1, z1):
/// every tile that sees the change, and the neighbours that share their seams. Gives the same
/// numbers a whole rebuild would. Returns the cells rewritten.
#[allow(clippy::too_many_arguments)]
pub fn erode_region(e: &mut Eroded, pre: &[f32], hard: &[f32], n: usize, seed: u32, div: usize, max_h: f32, dirty: [usize; 4]) -> [usize; 4] {
    let g = Grid::new(n);
    let (dx, dz) = ((dirty[0], dirty[2]), (dirty[1], dirty[3]));
    let tiles_over = |r: (usize, usize), f: &dyn Fn(usize) -> (usize, usize)| (0..g.nt).filter(|&i| overlap(f(i), r)).collect::<Vec<_>>();
    let win = |i: usize| (g.win(i), g.win(i) + g.w);
    let (dix, diz) = (tiles_over(dx, &win), tiles_over(dz, &win));
    if dix.is_empty() || diz.is_empty() {
        return [0, 0, 0, 0];
    }
    // the cells to rewrite: what the changed tiles reach
    let span = |ts: &[usize]| (g.reach(ts[0]).0, g.reach(*ts.last().unwrap()).1);
    let (rx, rz) = (span(&dix), span(&diz));
    let reach = |i: usize| g.reach(i);
    let (tx, tz) = (tiles_over(rx, &reach), tiles_over(rz, &reach));
    for z in rz.0..rz.1 {
        let r = z * n + rx.0..z * n + rx.1;
        e.h[r.clone()].fill(0.0);
        e.flow[r.clone()].fill(0.0);
        e.dep[r].fill(0.0);
    }
    let nthreads = std::thread::available_parallelism().map_or(4, |c| c.get()).clamp(1, 16);
    for (pi, pj) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let todo: Vec<(usize, usize)> = tz.iter().filter(|&&j| j % 2 == pj).flat_map(|&j| tx.iter().filter(|&&i| i % 2 == pi).map(move |&i| (i, j))).collect();
        for batch in todo.chunks(nthreads) {
            let done: Vec<((usize, usize), (Vec<f32>, Vec<f32>, Vec<f32>))> = std::thread::scope(|sc| {
                let hs: Vec<_> = batch.iter().map(|&(i, j)| sc.spawn(move || ((i, j), tile(pre, n, &Grid::new(n), i, j, seed, div)))).collect();
                hs.into_iter().map(|h| h.join().expect("tile erosion")).collect()
            });
            for ((i, j), (th, tf, td)) in done {
                let (wx, wz) = (g.win(i), g.win(j));
                let (ax, az) = (g.reach(i), g.reach(j));
                for z in az.0.max(rz.0)..az.1.min(rz.1) {
                    let wzk = g.weight(j, z);
                    for x in ax.0.max(rx.0)..ax.1.min(rx.1) {
                        let w = g.weight(i, x) * wzk;
                        let (c, k) = (z * n + x, (z - wz) * g.w + (x - wx));
                        e.h[c] += th[k] * w;
                        e.flow[c] += tf[k] * w;
                        e.dep[c] += td[k] * w;
                    }
                }
            }
        }
    }
    // hard rock keeps its laid shape
    for z in rz.0..rz.1 {
        for x in rx.0..rx.1 {
            let c = z * n + x;
            let k = hard[c];
            e.h[c] = (e.h[c] + (pre[c] - e.h[c]) * k).clamp(1.0, max_h);
            e.dep[c] *= 1.0 - k;
        }
    }
    [rx.0, rz.0, rx.1, rz.1]
}

fn tile(pre: &[f32], n: usize, g: &Grid, i: usize, j: usize, seed: u32, div: usize) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let (wx, wz, w) = (g.win(i), g.win(j), g.w);
    let mut h = vec![0.0f32; w * w];
    for r in 0..w {
        h[r * w..(r + 1) * w].copy_from_slice(&pre[(wz + r) * n + wx..(wz + r) * n + wx + w]);
    }
    let (mut flow, mut dep) = (vec![0.0f32; w * w], vec![0.0f32; w * w]);
    crate::worldgen::erode(&mut h, &mut flow, &mut dep, w, w * w / div.max(1), seed ^ hash(i as i32, j as i32, 0, 0x7e1e));
    (h, flow, dep)
}

/// One droplet per this many cells: more carving than the great mountain's 6.
pub const ERODE_DIV: usize = 5;

/// The cache key of a kit map's eroded land: this file, the erosion and the noise, the pieces,
/// the size and the seed.
fn kit_key(size: f32, height: f32, seed: u32, pieces: &[Piece]) -> u64 {
    let mut k = 0xcbf2_9ce4_8422_2325u64;
    let lines: String = pieces.iter().map(|p| p.line() + "\n").collect();
    let parts = [include_str!("landforms.rs"), include_str!("worldgen/height.rs"), include_str!("noise.rs"), &lines, &format!("{size}|{height}|{seed}|{ERODE_DIV}|kit1")];
    for b in parts.iter().flat_map(|p| p.bytes()) {
        k = (k ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    k
}

/// A kit map's generator: its pieces laid and eroded (or read back from `cache`).
pub fn new_kit(size: f32, height: f32, seed: u32, pieces: &[Piece], cache: Option<&str>) -> Gen {
    let t0 = std::time::Instant::now();
    let n = Gen::grid_n(size);
    let key = kit_key(size, height, seed, pieces);
    let (h, flow, dep) = match cache.and_then(|p| crate::worldgen::read_terrain(p, key, n)) {
        Some(v) => v,
        None => {
            let (pre, hard) = lay(pieces, n, seed);
            let t_lay = t0.elapsed().as_secs_f32();
            let e = erode_all(&pre, &hard, n, seed, ERODE_DIV, height - 8.0);
            bevy::log::info!("kit: {} pieces laid {t_lay:.2}s, eroded {:.2}s", pieces.len(), t0.elapsed().as_secs_f32() - t_lay);
            let v = (e.h, e.flow, e.dep);
            if let Some(p) = cache {
                let _ = crate::worldgen::write_terrain(p.to_string(), key, &v);
            }
            v
        }
    };
    let low = h.iter().cloned().fold(f32::MAX, f32::min);
    let mut g = Gen::finish(seed, size, height, n, h, flow, dep, Some(low - 4.0), t0);
    g.land = crate::biomes::KIT;
    g.snow_line = crate::biomes::KIT.snow_line;
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_round_trip() {
        let mut p = Piece::new(Kind::Cirque, 812.5, 1300.0);
        p.turn = 35.0;
        p.steep = 0.8;
        let q = Piece::parse(&p.line()).unwrap();
        assert_eq!(p, q);
        assert!(KINDS.iter().all(|i| by_id(i.id).map(|j| j.kind) == Some(i.kind)), "ids are unique");
    }

    /// Rebuilding only where a piece moved gives the numbers a whole rebuild gives.
    #[test]
    fn local_rebuild_matches_whole() {
        let n = Gen::grid_n(1000.0);
        let mut ps = vec![Piece::new(Kind::Horn, 500.0, 500.0), Piece::new(Kind::VValley, 300.0, 700.0)];
        ps[0].len = 500.0;
        ps[0].wid = 500.0;
        ps[0].h = 280.0;
        ps[1].len = 500.0;
        ps[1].wid = 200.0;
        ps[1].h = 60.0;
        let (pre, hard) = lay(&ps, n, 3);
        let mut e = erode_all(&pre, &hard, n, 3, ERODE_DIV, 500.0);
        let old = ps[1].bounds(n);
        ps[1].x += 60.0;
        let new = ps[1].bounds(n);
        let (pre2, hard2) = lay(&ps, n, 3);
        let dirty = [old[0].min(new[0]), old[1].min(new[1]), old[2].max(new[2]), old[3].max(new[3])];
        let r = erode_region(&mut e, &pre2, &hard2, n, 3, ERODE_DIV, 500.0, dirty);
        let whole = erode_all(&pre2, &hard2, n, 3, ERODE_DIV, 500.0);
        assert!(r[2] > r[0] && (r[2] - r[0]) * (r[3] - r[1]) < n * n, "only part of the map was rebuilt: {r:?}");
        assert!(e.h == whole.h && e.flow == whole.flow && e.dep == whole.dep, "local rebuild differs from a whole one");
    }

    /// The pieces keep their real angles (before erosion, steepness 0.5).
    #[test]
    fn real_angles() {
        let n = Gen::grid_n(1200.0);
        let slope_deg = |h: &[f32], x: usize, z: usize| {
            let gx = (h[z * n + x + 1] - h[z * n + x - 1]) * 0.5;
            let gz = (h[(z + 1) * n + x] - h[(z - 1) * n + x]) * 0.5;
            (gx * gx + gz * gz).sqrt().atan().to_degrees()
        };
        let one = |kind: Kind, f: &dyn Fn(&mut Piece)| {
            let mut p = Piece::new(kind, 600.0, 600.0);
            p.rough = 0.0;
            f(&mut p);
            lay(&[p], n, 1).0
        };
        // a horn's face at mid height
        let h = one(Kind::Horn, &|p| {
            p.len = 1000.0;
            p.wid = 1000.0;
            p.h = 560.0;
        });
        let a = slope_deg(&h, 600 + 160, 600);
        assert!((45.0..=62.0).contains(&a), "horn face {a:.1} deg");
        // a talus cone's flank
        let h = one(Kind::Talus, &|_| {});
        let a = slope_deg(&h, 600 + 60, 600);
        assert!((31.0..=38.0).contains(&a), "talus {a:.1} deg");
        // an alluvial fan
        let h = one(Kind::Fan, &|_| {});
        let a = slope_deg(&h, 600 + 250, 600);
        assert!((1.5..=9.0).contains(&a), "fan {a:.1} deg");
        // a U valley's wall, three quarters of the way out, cut into a mass
        let mass = {
            let mut m = Piece::new(Kind::Mass, 600.0, 600.0);
            m.rough = 0.0;
            m.len = 2400.0;
            m.wid = 2400.0;
            m
        };
        let mut uv = Piece::new(Kind::UValley, 600.0, 600.0);
        uv.rough = 0.0;
        uv.len = 1000.0;
        uv.wid = 600.0;
        uv.h = 200.0;
        let h = lay(&[mass, uv], n, 1).0;
        let a = slope_deg(&h, 600, 600 + 225);
        assert!((38.0..=72.0).contains(&a), "U valley wall {a:.1} deg");
        let floor = slope_deg(&h, 600, 600 + 20);
        assert!(floor < 12.0, "U valley floor {floor:.1} deg");
    }
}
