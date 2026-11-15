//! Per-area ruin styles (pass 7): one-click FromSoft-area looks built from the generic presets plus
//! the pass-7 masonry tools (stepped `Breach`, terrain-blended `Rubble` piles). Each style is a recipe
//! of (preset, amount) layers + extra breaches / rubble / overlays; it expands to ordinary `RuinOp`s,
//! so every op is its own undo step and stays hand-tweakable (same contract as `presets`).
use crate::{presets::{self, Preset}, RuinKind, RuinOp};
use bevy_math::Vec3;
use ea_voxel::World;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Style {
    /// Bloodborne — Cathedral Ward: old, intact-ish gothic stone, soot-stained, blood at body height.
    CathedralWard,
    /// Bloodborne — Old Yharnam: burned out, stepped breaches, collapsed corners, ash rubble everywhere.
    OldYharnam,
    /// Bloodborne — Hemwick / Forbidden Woods: rotten and overgrown, soft eroded edges, deep moss.
    Hemwick,
    /// Bloodborne — Byrgenwerth / Fishing Hamlet: lake-flooded, tide lines, salt, moss at the waterline.
    Byrgenwerth,
    /// Bloodborne — Cainhurst: frozen, frost-wedged cracks, crisp edges, little rubble.
    Cainhurst,
    /// Elden Ring — Stormveil: siege damage, breached curtain walls, battle scorch.
    Stormveil,
    /// Elden Ring — Caelid: scarlet rot over burned, broken masonry.
    Caelid,
    /// Elden Ring — Leyndell, Ashen Capital: buried under ash, collapsed and charred.
    AshenCapital,
    /// Dark Souls 3 — Irithyll / DS1 Anor Londo outskirts: frozen grandeur, weathered.
    Irithyll,
    /// Dark Souls — Undead Burg / Lothric lower walls: centuries abandoned, crumbling, mossy.
    UndeadBurg,
    /// Sekiro — Ashina Castle (invasion): splintered, burned, cracked plaster-stone.
    Ashina,
    /// Demon's Souls — Boletarian Palace: dragon-burned battlements, breaches, light moss.
    Boletaria,
}

impl Style {
    pub const ALL: [Style; 12] = [Style::CathedralWard, Style::OldYharnam, Style::Hemwick, Style::Byrgenwerth, Style::Cainhurst, Style::Stormveil,
        Style::Caelid, Style::AshenCapital, Style::Irithyll, Style::UndeadBurg, Style::Ashina, Style::Boletaria];
    pub fn label(self) -> &'static str { match self {
        Style::CathedralWard => "BB Cathedral Ward", Style::OldYharnam => "BB Old Yharnam", Style::Hemwick => "BB Hemwick / Forbidden Woods",
        Style::Byrgenwerth => "BB Byrgenwerth", Style::Cainhurst => "BB Cainhurst", Style::Stormveil => "ER Stormveil",
        Style::Caelid => "ER Caelid", Style::AshenCapital => "ER Ashen Capital", Style::Irithyll => "DS3 Irithyll",
        Style::UndeadBurg => "DS1 Undead Burg", Style::Ashina => "SK Ashina Castle", Style::Boletaria => "DeS Boletaria" } }
    pub fn game(self) -> &'static str { match self {
        Style::CathedralWard | Style::OldYharnam | Style::Hemwick | Style::Byrgenwerth | Style::Cainhurst => "Bloodborne",
        Style::Stormveil | Style::Caelid | Style::AshenCapital => "Elden Ring", Style::Irithyll => "Dark Souls III",
        Style::UndeadBurg => "Dark Souls", Style::Ashina => "Sekiro", Style::Boletaria => "Demon's Souls" } }
    /// Recipe: base preset layers (preset, amount), stepped breaches, rubble piles, extra moss steps.
    pub fn recipe(self) -> Recipe { use Preset::*; match self {
        Style::CathedralWard => Recipe { layers: &[(Weathered, 0.7), (Bloodied, 0.6)], breaches: 0, piles: 1, moss: 0 },
        Style::OldYharnam => Recipe { layers: &[(Burned, 1.0), (BattleDamaged, 0.6)], breaches: 2, piles: 3, moss: 0 },
        Style::Hemwick => Recipe { layers: &[(AbandonedCenturies, 0.9), (Weathered, 0.5)], breaches: 1, piles: 2, moss: 40 },
        Style::Byrgenwerth => Recipe { layers: &[(Flooded, 1.0), (Weathered, 0.4)], breaches: 0, piles: 1, moss: 20 },
        Style::Cainhurst => Recipe { layers: &[(Frozen, 1.0)], breaches: 1, piles: 0, moss: 0 },
        Style::Stormveil => Recipe { layers: &[(BattleDamaged, 1.0), (Weathered, 0.4)], breaches: 2, piles: 2, moss: 10 },
        Style::Caelid => Recipe { layers: &[(ScarletRot, 1.0), (Burned, 0.4)], breaches: 1, piles: 2, moss: 0 },
        Style::AshenCapital => Recipe { layers: &[(Burned, 0.8), (AbandonedCenturies, 0.5)], breaches: 2, piles: 4, moss: 0 },
        Style::Irithyll => Recipe { layers: &[(Frozen, 0.8), (Weathered, 0.6)], breaches: 0, piles: 1, moss: 0 },
        Style::UndeadBurg => Recipe { layers: &[(AbandonedCenturies, 1.0)], breaches: 1, piles: 2, moss: 20 },
        Style::Ashina => Recipe { layers: &[(BattleDamaged, 0.8), (Burned, 0.6)], breaches: 1, piles: 1, moss: 0 },
        Style::Boletaria => Recipe { layers: &[(Burned, 0.7), (Weathered, 0.6)], breaches: 2, piles: 2, moss: 8 },
    } }
}

#[derive(Clone, Copy, Debug)]
pub struct Recipe { pub layers: &'static [(Preset, f32)], pub breaches: usize, pub piles: usize, pub moss: u32 }

struct R(u32);
impl R { fn f(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; (self.0 & 0xffffff) as f32 / 16777215.0 } fn r(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() } fn s(&mut self) -> u32 { self.f(); self.0 } }

/// Expand a style over the structure box [lo, hi] (guarded by the default preserve-thickness, like `presets::expand`).
pub fn expand(w: &World, style: Style, lo: Vec3, hi: Vec3, seed: u32, amount: f32) -> Vec<RuinOp> {
    let mut ops = expand_raw(w, style, lo, hi, seed, amount);
    let settle = ops.pop();
    ops = presets::guard(w, ops, presets::PRESERVE_DEFAULT);
    ops.extend(settle);
    ops
}

pub fn expand_raw(w: &World, style: Style, lo: Vec3, hi: Vec3, seed: u32, amount: f32) -> Vec<RuinOp> {
    let rc = style.recipe(); let a = amount.clamp(0.05, 1.0);
    let mut r = R(seed.wrapping_mul(2891336453) | 1);
    let size = (hi - lo).max_element(); let c = (lo + hi) * 0.5;
    let mut ops: Vec<RuinOp> = vec![];
    // structural events first (breaches), so the preset layers weather / stain the broken edges too
    let along_x = (hi.x - lo.x) >= (hi.z - lo.z);
    let n_break = ((rc.breaches as f32 * a * (size / 10.0).clamp(0.6, 2.0)).round() as usize).min(4);
    for i in 0..n_break {
        let f = (i as f32 + 0.5) / n_break as f32 + r.r(-0.12, 0.12);
        let at = if along_x { Vec3::new(lo.x + (hi.x - lo.x) * f, hi.y - 1.0, c.z) } else { Vec3::new(c.x, hi.y - 1.0, lo.z + (hi.z - lo.z) * f) };
        let normal = if along_x { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let rad = r.r(1.4, 2.4) * (0.7 + 0.3 * a) * ((hi.y - lo.y) / 8.0).clamp(0.6, 1.4);
        ops.push(RuinOp { kind: RuinKind::Breach { normal }, at: at.to_array(), radius: rad, strength: r.r(0.5, 1.0) * a, seed: r.s() });
    }
    for (k, (p, amt)) in rc.layers.iter().enumerate() {
        let sub = presets::expand_raw(w, *p, lo, hi, seed ^ (0x51ed + k as u32 * 977), amt * a);
        ops.extend(sub.into_iter().filter(|o| !matches!(o.kind, RuinKind::Settle)));
    }
    // rubble piles at the wall foot (both sides), blended into the terrain
    let n_pile = (rc.piles as f32 * a).round() as usize;
    for _ in 0..n_pile {
        let side = if r.f() < 0.5 { -1.0 } else { 1.0 };
        let at = if along_x { Vec3::new(r.r(lo.x, hi.x), lo.y + 0.3, c.z + side * ((hi.z - lo.z) * 0.5 + r.r(1.0, 2.2))) }
                 else { Vec3::new(c.x + side * ((hi.x - lo.x) * 0.5 + r.r(1.0, 2.2)), lo.y + 0.3, r.r(lo.z, hi.z)) };
        ops.push(RuinOp { kind: RuinKind::Rubble, at: at.to_array(), radius: r.r(0.9, 1.7), strength: r.r(0.4, 0.9), seed: r.s() });
    }
    if rc.moss > 0 {
        ops.push(RuinOp { kind: RuinKind::Moss { steps: rc.moss }, at: Vec3::new(c.x, lo.y, c.z).to_array(), radius: size * 0.8, strength: 0.8 * a, seed: r.s() });
    }
    ops.push(RuinOp { kind: RuinKind::Settle, at: c.to_array(), radius: size * 0.65, strength: 1.0, seed: r.s() });
    ops
}
