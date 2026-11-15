//! A minimal glTF-binary reader for the kit: nodes (rest TRS and parents), the first skin and its skinned mesh.
use bevy::math::{Mat4, Quat, Vec3};
use serde_json::Value;
use std::path::Path;

pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub t: Vec3,
    pub r: Quat,
    pub s: Vec3,
}

#[derive(Default)]
pub struct Mesh {
    pub pos: Vec<Vec3>,
    pub nrm: Vec<Vec3>,
    /// indices into `Glb::joints`
    pub joints: Vec<[usize; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
    /// per vertex: the material's own colour (display values), for a material that is unlit (KHR_materials_unlit:
    /// a screen's picture, a light) or that says `"extras": {"studio": "own"}`. The studio draws these vertices in
    /// that colour instead of the side tint
    pub paint: Vec<Option<Vec3>>,
    /// per vertex: the material is unlit, so the studio does not shade it
    pub glow: Vec<bool>,
}

pub struct Glb {
    pub nodes: Vec<Node>,
    /// skin joints (node indices); every node when there is no skin
    pub joints: Vec<usize>,
    pub mesh: Mesh,
}

impl Glb {
    /// The node's rest world matrix
    pub fn world(&self, i: usize) -> Mat4 {
        let n = &self.nodes[i];
        let m = Mat4::from_scale_rotation_translation(n.s, n.r, n.t);
        match n.parent {
            Some(p) => self.world(p) * m,
            None => m,
        }
    }
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn accessor(j: &Value, bin: &[u8], i: usize) -> Result<Vec<f32>, String> {
    let a = &j["accessors"][i];
    let n = match a["type"].as_str().unwrap_or("") {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        "MAT4" => 16,
        t => return Err(format!("accessor type {t}")),
    };
    let count = a["count"].as_u64().unwrap_or(0) as usize;
    let ct = a["componentType"].as_u64().unwrap_or(0);
    let norm = a["normalized"].as_bool().unwrap_or(false);
    let size = match ct {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        _ => return Err(format!("component type {ct}")),
    };
    let bv = &j["bufferViews"][a["bufferView"].as_u64().ok_or("sparse accessors are not supported")? as usize];
    let base = bv["byteOffset"].as_u64().unwrap_or(0) as usize + a["byteOffset"].as_u64().unwrap_or(0) as usize;
    let stride = bv["byteStride"].as_u64().map(|s| s as usize).unwrap_or(n * size);
    let mut out = Vec::with_capacity(count * n);
    for e in 0..count {
        for c in 0..n {
            let o = base + e * stride + c * size;
            if o + size > bin.len() {
                return Err("accessor past the end of the buffer".into());
            }
            let v = match ct {
                5126 => f32::from_le_bytes([bin[o], bin[o + 1], bin[o + 2], bin[o + 3]]),
                5125 => u32_at(bin, o) as f32,
                5123 => {
                    let x = u16::from_le_bytes([bin[o], bin[o + 1]]) as f32;
                    if norm { x / 65535.0 } else { x }
                }
                5122 => {
                    let x = i16::from_le_bytes([bin[o], bin[o + 1]]) as f32;
                    if norm { (x / 32767.0).max(-1.0) } else { x }
                }
                5121 => {
                    let x = bin[o] as f32;
                    if norm { x / 255.0 } else { x }
                }
                _ => {
                    let x = bin[o] as i8 as f32;
                    if norm { (x / 127.0).max(-1.0) } else { x }
                }
            };
            out.push(v);
        }
    }
    Ok(out)
}

pub fn load(path: &Path) -> Result<Glb, String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if b.len() < 20 || &b[0..4] != b"glTF" {
        return Err(format!("{} is not a .glb", path.display()));
    }
    let jl = u32_at(&b, 12) as usize;
    let j: Value = serde_json::from_slice(&b[20..(20 + jl).min(b.len())]).map_err(|e| format!("glb json: {e}"))?;
    let bo = 20 + jl;
    let bin: &[u8] = if b.len() >= bo + 8 {
        let bl = u32_at(&b, bo) as usize;
        &b[bo + 8..(bo + 8 + bl).min(b.len())]
    } else {
        &[]
    };
    let jn = j["nodes"].as_array().cloned().unwrap_or_default();
    let mut nodes: Vec<Node> = jn
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let f = |k: &str, d: &[f32]| -> Vec<f32> { n[k].as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect()).unwrap_or_else(|| d.to_vec()) };
            let t = f("translation", &[0.0; 3]);
            let r = f("rotation", &[0.0, 0.0, 0.0, 1.0]);
            let s = f("scale", &[1.0; 3]);
            Node { name: n["name"].as_str().map(String::from).unwrap_or(format!("node{i}")), parent: None, t: Vec3::new(t[0], t[1], t[2]), r: Quat::from_xyzw(r[0], r[1], r[2], r[3]).normalize(), s: Vec3::new(s[0], s[1], s[2]) }
        })
        .collect();
    for (i, n) in jn.iter().enumerate() {
        for c in n["children"].as_array().into_iter().flatten() {
            if let Some(x) = c.as_u64().and_then(|c| nodes.get_mut(c as usize)) {
                x.parent = Some(i);
            }
        }
    }
    let mut joints: Vec<usize> = j["skins"][0]["joints"].as_array().map(|a| a.iter().filter_map(|v| v.as_u64().map(|x| x as usize)).collect()).unwrap_or_default();
    if joints.is_empty() {
        joints = (0..nodes.len()).collect();
    }
    let mut mesh = Mesh::default();
    if let Some(mi) = jn.iter().find(|n| n.get("skin").is_some() && n.get("mesh").is_some()).and_then(|n| n["mesh"].as_u64()) {
        for p in j["meshes"][mi as usize]["primitives"].as_array().into_iter().flatten() {
            if p["mode"].as_u64().unwrap_or(4) != 4 {
                continue;
            }
            let at = &p["attributes"];
            let Some(pi) = at["POSITION"].as_u64() else { continue };
            let base = mesh.pos.len() as u32;
            let pos = accessor(&j, bin, pi as usize)?;
            let nv = pos.len() / 3;
            mesh.pos.extend(pos.chunks(3).map(|c| Vec3::new(c[0], c[1], c[2])));
            let mat = p["material"].as_u64().map(|m| &j["materials"][m as usize]);
            let unlit = mat.is_some_and(|m| m["extensions"].get("KHR_materials_unlit").is_some());
            let own = unlit || mat.is_some_and(|m| m["extras"]["studio"].as_str() == Some("own"));
            let paint = mat.filter(|_| own).map(|m| {
                let c = &m["pbrMetallicRoughness"]["baseColorFactor"];
                let ch = |i: usize| (c[i].as_f64().unwrap_or(1.0) as f32).clamp(0.0, 1.0).powf(1.0 / 2.2);
                Vec3::new(ch(0), ch(1), ch(2))
            });
            mesh.paint.extend(std::iter::repeat_n(paint, nv));
            mesh.glow.extend(std::iter::repeat_n(unlit, nv));
            match at["NORMAL"].as_u64() {
                Some(ni) => mesh.nrm.extend(accessor(&j, bin, ni as usize)?.chunks(3).map(|c| Vec3::new(c[0], c[1], c[2]))),
                None => mesh.nrm.extend(std::iter::repeat_n(Vec3::Y, nv)),
            }
            match (at["JOINTS_0"].as_u64(), at["WEIGHTS_0"].as_u64()) {
                (Some(ji), Some(wi)) => {
                    mesh.joints.extend(accessor(&j, bin, ji as usize)?.chunks(4).map(|c| [c[0] as usize, c[1] as usize, c[2] as usize, c[3] as usize]));
                    mesh.weights.extend(accessor(&j, bin, wi as usize)?.chunks(4).map(|c| {
                        let s = (c[0] + c[1] + c[2] + c[3]).max(1e-6);
                        [c[0] / s, c[1] / s, c[2] / s, c[3] / s]
                    }));
                }
                _ => {
                    mesh.joints.extend(std::iter::repeat_n([0usize; 4], nv));
                    mesh.weights.extend(std::iter::repeat_n([1.0, 0.0, 0.0, 0.0], nv));
                }
            }
            match p["indices"].as_u64() {
                Some(ii) => mesh.idx.extend(accessor(&j, bin, ii as usize)?.iter().map(|&x| base + x as u32)),
                None => mesh.idx.extend((0..nv as u32).map(|x| base + x)),
            }
        }
    }
    Ok(Glb { nodes, joints, mesh })
}
