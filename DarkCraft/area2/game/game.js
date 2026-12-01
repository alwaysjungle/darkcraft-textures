// The Mended Deep: a playable blockout of DarkCraft Area 2, built from the paper map (level.js).
// Paper coordinates (x east, y north, z up) map to three.js as (x, z, -y). Units: u; the doll is 1.2 tall.
(() => {
'use strict';
const L = window.LEVEL, T = THREE;
const STEP = 0.62, GRAV = 30, RAD = 0.32, CELL = 0.5;
const $ = id => document.getElementById(id);
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
const lerp = (a, b, t) => a + (b - a) * t;
const v3 = (x, y, z) => new T.Vector3(x, z, -y);

// ------------------------------------------------------------ renderer and scene
const canvas = $('c');
const renderer = new T.WebGLRenderer({canvas, antialias: true});
renderer.setPixelRatio(Math.min(devicePixelRatio, 1.75));
const scene = new T.Scene();
const DARK = new T.Color(0x0f0b12);
scene.background = DARK.clone();
scene.fog = new T.FogExp2(0x0f0b12, 0.045);
const camera = new T.PerspectiveCamera(62, 1, 0.05, 2500);
const hemi = new T.HemisphereLight(0x9c88c8, 0x2a1d16, 0.62); scene.add(hemi);
const sun = new T.DirectionalLight(0xfff2d8, 0); sun.position.set(80, 200, -400); scene.add(sun);
const glowLights = []; for (let i = 0; i < 8; i++) { const l = new T.PointLight(0xa47aff, 1.5, 16, 1.6); scene.add(l); glowLights.push(l); }
function resize() { const w = innerWidth, h = innerHeight; renderer.setSize(w, h, false); camera.aspect = w / h; camera.updateProjectionMatrix(); }
addEventListener('resize', resize); resize();

// ------------------------------------------------------------ procedural textures (the materials are the world)
function tex(draw, size = 256) {
  const c = document.createElement('canvas'); c.width = c.height = size; const g = c.getContext('2d'); draw(g, size);
  const t = new T.CanvasTexture(c); t.wrapS = t.wrapT = T.RepeatWrapping; t.anisotropy = 4; return t;
}
let seed = 7; const rnd = () => (seed = seed * 16807 % 2147483647) / 2147483647;
function cracks(g, s, n, col, w) {
  g.strokeStyle = col; g.lineWidth = w;
  for (let i = 0; i < n; i++) { let x = rnd() * s, y = rnd() * s; g.beginPath(); g.moveTo(x, y);
    for (let k = 0; k < 6; k++) { x += (rnd() - .5) * s * .25; y += (rnd() - .5) * s * .25; g.lineTo(x, y); } g.stroke(); }
}
const TX = {
  plate: tex((g, s) => { g.fillStyle = '#b8a387'; g.fillRect(0, 0, s, s);
    for (let i = 0; i < 40; i++) { g.fillStyle = `rgba(${200 + rnd() * 40 | 0},${185 + rnd() * 35 | 0},${160 + rnd() * 30 | 0},.35)`; g.beginPath(); g.arc(rnd() * s, rnd() * s, 8 + rnd() * 30, 0, 7); g.fill(); }
    cracks(g, s, 26, 'rgba(60,40,30,.55)', 1.2); cracks(g, s, 9, '#d6a93a', 2.4); }),
  clay: tex((g, s) => { for (let y = 0; y < s; y += 6) { const v = 90 + rnd() * 40 | 0; g.fillStyle = `rgb(${v + 20},${v * .5 | 0},${v * .35 | 0})`; g.fillRect(0, y, s, 6); }
    g.strokeStyle = '#c9a24a'; g.lineWidth = 1.6; for (let i = 0; i < 5; i++) { g.beginPath(); let y = rnd() * s; g.moveTo(0, y); for (let x = 0; x <= s; x += 16) g.lineTo(x, y += (rnd() - .5) * 10); g.stroke(); }
    cracks(g, s, 6, '#d6a93a', 1.8); }),
  geodeRock: tex((g, s) => { g.fillStyle = '#3a3046'; g.fillRect(0, 0, s, s);
    for (let i = 0; i < 300; i++) { g.fillStyle = `rgba(${150 + rnd() * 80 | 0},${110 + rnd() * 60 | 0},255,${.15 + rnd() * .4})`; g.fillRect(rnd() * s, rnd() * s, 1 + rnd() * 3, 1 + rnd() * 3); }
    for (let y = 0; y < s; y += 9) { g.fillStyle = `rgba(20,10,30,${rnd() * .3})`; g.fillRect(0, y, s, 4); } cracks(g, s, 5, '#d6a93a', 1.5); }),
  craze: tex((g, s) => { g.fillStyle = '#e7dcc4'; g.fillRect(0, 0, s, s); cracks(g, s, 60, '#c29a3a', 1.4); cracks(g, s, 30, 'rgba(70,50,30,.6)', .8); }),
  scree: tex((g, s) => { g.fillStyle = '#8e8172'; g.fillRect(0, 0, s, s);
    for (let i = 0; i < 400; i++) { const v = 120 + rnd() * 100 | 0; g.fillStyle = `rgb(${v},${v * .93 | 0},${v * .82 | 0})`; g.beginPath(); g.ellipse(rnd() * s, rnd() * s, 2 + rnd() * 7, 1 + rnd() * 4, rnd() * 3, 0, 7); g.fill(); } }),
  wood: tex((g, s) => { g.fillStyle = '#6b4a31'; g.fillRect(0, 0, s, s); g.strokeStyle = 'rgba(30,18,10,.5)'; for (let x = 0; x < s; x += 4 + rnd() * 6) { g.beginPath(); g.moveTo(x, 0); g.lineTo(x + rnd() * 6, s); g.stroke(); } }),
  glaze: tex((g, s) => { const gr = g.createLinearGradient(0, 0, s, s); gr.addColorStop(0, '#cfe3e8'); gr.addColorStop(1, '#9fc0c9'); g.fillStyle = gr; g.fillRect(0, 0, s, s); cracks(g, s, 12, 'rgba(40,70,80,.4)', 1); }),
};
const M = {
  floor: new T.MeshStandardMaterial({map: TX.plate, roughness: .85}),
  wallS1: new T.MeshStandardMaterial({map: TX.clay, roughness: .95}),
  wallS2: new T.MeshStandardMaterial({map: TX.geodeRock, roughness: .9}),
  roof: new T.MeshStandardMaterial({map: TX.clay, color: 0x6a5a5a, roughness: 1}),
  roof2: new T.MeshStandardMaterial({map: TX.geodeRock, color: 0x777777, roughness: 1}),
  craze: new T.MeshStandardMaterial({map: TX.craze, roughness: .6, emissive: 0x3a2a08, emissiveIntensity: .4}),
  scree: new T.MeshStandardMaterial({map: TX.scree, roughness: 1}),
  shards: new T.MeshStandardMaterial({map: TX.plate, color: 0xcfc4b0, roughness: .7}),
  wood: new T.MeshStandardMaterial({map: TX.wood, roughness: .9}),
  glaze: new T.MeshStandardMaterial({map: TX.glaze, roughness: .15, metalness: .1}),
  pit: new T.MeshStandardMaterial({color: 0x0b080d, roughness: 1}),
  gold: new T.MeshStandardMaterial({color: 0xd9a93c, roughness: .35, metalness: .8, emissive: 0x3a2604, emissiveIntensity: .5}),
  veil: new T.MeshStandardMaterial({color: 0xbfb6c8, transparent: true, opacity: .45, side: T.DoubleSide, depthWrite: false}),
  geode: new T.MeshStandardMaterial({color: 0xb58cff, emissive: 0x6d3fd1, emissiveIntensity: 1.1, roughness: .3, metalness: .2}),
  geodeBlock: new T.MeshStandardMaterial({color: 0x7d5bb8, emissive: 0x3a1f78, emissiveIntensity: .45, roughness: .35, metalness: .2}),
  lacquer: new T.MeshStandardMaterial({color: 0xc99a3a, roughness: .2, metalness: .3, transparent: true, opacity: .85}),
};
const PALETTE = {S1: {wall: M.wallS1, roof: M.roof}, S1L: {wall: M.wallS1, roof: M.roof}, S2: {wall: M.wallS2, roof: M.roof2}, TOP: {wall: M.wallS2, roof: M.roof2}};

// ------------------------------------------------------------ geometry builder (world-space UVs, auto winding)
class GB {
  constructor() { this.p = []; this.n = []; this.u = []; this.i = []; }
  quad(a, b, c, d, nrm) { // a..d in paper coords; nrm in paper coords
    const P = [a, b, c, d].map(q => v3(...q)), N = v3(...nrm).normalize();
    const e1 = P[1].clone().sub(P[0]), e2 = P[2].clone().sub(P[0]); if (e1.cross(e2).dot(N) < 0) P.reverse();
    const base = this.p.length / 3, ax = Math.abs(N.x), ay = Math.abs(N.y);
    for (const q of P) { this.p.push(q.x, q.y, q.z); this.n.push(N.x, N.y, N.z);
      if (ay > .5) this.u.push(q.x / 4, q.z / 4); else if (ax > .5) this.u.push(q.z / 4, q.y / 4); else this.u.push(q.x / 4, q.y / 4); }
    this.i.push(base, base + 1, base + 2, base, base + 2, base + 3);
  }
  box(x0, y0, x1, y1, zb, t00, t10, t11, t01, faces = 'all') { // t = top z at the corners (x0y0, x1y0, x1y1, x0y1)
    const all = faces === 'all';
    if (all || faces.includes('t')) this.quad([x0, y0, t00], [x1, y0, t10], [x1, y1, t11], [x0, y1, t01], [0, 0, 1]);
    if (all || faces.includes('b')) this.quad([x0, y0, zb], [x1, y0, zb], [x1, y1, zb], [x0, y1, zb], [0, 0, -1]);
    if (all || faces.includes('s')) {
      this.quad([x0, y0, zb], [x1, y0, zb], [x1, y0, t10], [x0, y0, t00], [0, -1, 0]);
      this.quad([x0, y1, zb], [x1, y1, zb], [x1, y1, t11], [x0, y1, t01], [0, 1, 0]);
      this.quad([x0, y0, zb], [x0, y1, zb], [x0, y1, t01], [x0, y0, t00], [-1, 0, 0]);
      this.quad([x1, y0, zb], [x1, y1, zb], [x1, y1, t11], [x1, y0, t10], [1, 0, 0]);
    }
  }
  mesh(mat) {
    const g = new T.BufferGeometry();
    g.setAttribute('position', new T.Float32BufferAttribute(this.p, 3)); g.setAttribute('normal', new T.Float32BufferAttribute(this.n, 3));
    g.setAttribute('uv', new T.Float32BufferAttribute(this.u, 2)); g.setIndex(this.i); return new T.Mesh(g, mat);
  }
}
const corners = p => { // top z at the four corners of a piece
  const z0 = p.z, z1 = p.slope ? p.z1 : p.z;
  if (p.slope === 'x') return [z0, z1, z1, z0];
  if (p.slope === 'y') return [z0, z0, z1, z1];
  return [z0, z0, z0, z0];
};

// ------------------------------------------------------------ world state and flags
const S = {flags: {}, broken: {}, taken: {}, seeds: 0, maxFlask: 3, flask: 3, hp: 100, maxHp: 100, cp: null, time: 0, deaths: 0,
           platter: {a: 0, mode: 'level'}, bridge: 0, draw: {a: Math.PI / 2, mode: 'up'}, slabs: 0, basket: {z: -69, to: -69},
           lift: {z: -88, moving: false}, doors: 0, ended: false, slow: 0, trapsArmed: true};
const PIECES = L.pieces.map((p, i) => Object.assign({id: i}, p));
const byName = {}; PIECES.forEach(p => { if (p.name) byName[p.name] = p; });
const BLOCKS = L.blocks.map((b, i) => Object.assign({id: i, active: true}, b));
const blockByName = {}; BLOCKS.forEach(b => { if (b.name) blockByName[b.name] = b; });

// dynamic tops
const PL_MAX = Math.atan(6 / 14);
let mapOn = false, started = false;
function pieceTop(p, x, y) {
  if (x < p.x0 - 1e-4 || x > p.x1 + 1e-4 || y < p.y0 - 1e-4 || y > p.y1 + 1e-4) return null;
  if (p.mat === 'void' || p.mat === 'hole') return null;
  if (S.broken[p.name]) return null;
  switch (p.dyn) {
    case 'platter': return -63 - (y - 40) * Math.tan(S.platter.a);
    case 'bridge': return -70.5 + (y - 58.25) * Math.sin(S.bridge);
    case 'drawbridge': return S.draw.a < 0.04 ? -72 : null;
    case 'slab': return S.slabs > p.k + 0.95 ? p.z : null;
    case 'basket': return S.basket.z;
    case 'lift': return S.lift.z;
  }
  if (p.slope === 'x') return p.z + (p.z1 - p.z) * (x - p.x0) / (p.x1 - p.x0);
  if (p.slope === 'y') return p.z + (p.z1 - p.z) * (y - p.y0) / (p.y1 - p.y0);
  return p.z;
}
// spatial index of pieces (8 u buckets)
const BK = new Map(), bk = (i, j) => i * 1000 + j;
PIECES.forEach(p => { for (let i = Math.floor(p.x0 / 8); i <= Math.floor(p.x1 / 8); i++) for (let j = Math.floor(p.y0 / 8); j <= Math.floor(p.y1 / 8); j++) { const k = bk(i, j); if (!BK.has(k)) BK.set(k, []); BK.get(k).push(p); } });
function floorAt(x, y, zRef, step = STEP) {
  const list = BK.get(bk(Math.floor(x / 8), Math.floor(y / 8))) || []; let best = null, bp = null;
  for (const p of list) { const t = pieceTop(p, x, y); if (t === null) continue; if (t <= zRef + step && (best === null || t > best)) { best = t; bp = p; } }
  return best === null ? null : {z: best, p: bp};
}
function pieceAt(x, y, zRef) { const f = floorAt(x, y, zRef, 0.3); return f && f.p; }

// ------------------------------------------------------------ walls: per storey, from floor coverage on a 0.5 grid
const WALLS = new Map(); // cell -> [[lo, hi]]
const wk = (i, j) => i * 4096 + j;
const openings = L.openings || [];
function buildWorld() {
  const storeys = [...new Set(PIECES.map(p => p.st))];
  for (const st of storeys) {
    const ps = PIECES.filter(p => p.st === st);
    let X0 = 1e9, Y0 = 1e9, X1 = -1e9, Y1 = -1e9; ps.forEach(p => { X0 = Math.min(X0, p.x0); Y0 = Math.min(Y0, p.y0); X1 = Math.max(X1, p.x1); Y1 = Math.max(Y1, p.y1); });
    const I0 = Math.floor(X0 / CELL) - 2, J0 = Math.floor(Y0 / CELL) - 2, I1 = Math.ceil(X1 / CELL) + 2, J1 = Math.ceil(Y1 / CELL) + 2;
    const W = I1 - I0, H = J1 - J0, cov = new Array(W * H).fill(null);
    for (const p of ps) for (let i = Math.floor(p.x0 / CELL); i < Math.ceil(p.x1 / CELL); i++) for (let j = Math.floor(p.y0 / CELL); j < Math.ceil(p.y1 / CELL); j++) {
      const cx = (i + .5) * CELL, cy = (j + .5) * CELL; if (cx < p.x0 || cx > p.x1 || cy < p.y0 || cy > p.y1) continue;
      const k = (i - I0) * H + (j - J0); const top = p.slope === 'x' ? p.z + (p.z1 - p.z) * (cx - p.x0) / (p.x1 - p.x0) : p.slope === 'y' ? p.z + (p.z1 - p.z) * (cy - p.y0) / (p.y1 - p.y0) : p.z;
      const cur = cov[k]; if (!cur || top > cur.t) cov[k] = {t: p.mat === 'void' ? p.z : top, r: p.roof};
    }
    const gb = new GB(), rows = new Map();
    for (let a = 1; a < W - 1; a++) for (let b = 1; b < H - 1; b++) {
      if (cov[a * H + b]) continue;
      const cx = (a + I0 + .5) * CELL, cy = (b + J0 + .5) * CELL;
      if (openings.some(o => cx > o[0] && cx < o[2] && cy > o[1] && cy < o[3])) continue;
      let lo = 1e9, hi = -1e9;
      for (let da = -1; da <= 1; da++) for (let db = -1; db <= 1; db++) { const c = cov[(a + da) * H + b + db]; if (c) { lo = Math.min(lo, c.t); hi = Math.max(hi, c.t + c.r); } }
      if (lo > 1e8) continue;
      lo -= 1.5; hi = Math.round(hi * 2) / 2; lo = Math.round(lo * 2) / 2;
      const key = wk(a + I0, b + J0); if (!WALLS.has(key)) WALLS.set(key, []); WALLS.get(key).push([lo, hi]);
      const rk = `${b + J0}|${lo}|${hi}`; if (!rows.has(rk)) rows.set(rk, {j: b + J0, lo, hi, is: []}); rows.get(rk).is.push(a + I0);
    }
    for (const {j, lo, hi, is} of rows.values()) { is.sort((m, n) => m - n);
      let s = is[0], prev = is[0];
      const flush = (e) => gb.box(s * CELL, j * CELL, (e + 1) * CELL, (j + 1) * CELL, lo, hi, hi, hi, hi);
      for (let q = 1; q <= is.length; q++) { if (q < is.length && is[q] === prev + 1) { prev = is[q]; continue; } flush(prev); if (q < is.length) { s = prev = is[q]; } }
    }
    scene.add(gb.mesh(PALETTE[st].wall));
    // floors and roofs (static pieces), merged by material
    const groups = {};
    const gbOf = m => groups[m] || (groups[m] = new GB());
    const roofGB = new GB();
    for (const p of ps) {
      const [a, b, c, d] = corners(p);
      if (p.mat === 'hole') continue;
      if (p.mat === 'void') { gbOf('pit').box(p.x0, p.y0, p.x1, p.y1, p.z - 1, p.z, p.z, p.z, p.z, 't'); }
      else if (!p.dyn && !p.breakable) gbOf(p.mat).box(p.x0, p.y0, p.x1, p.y1, Math.min(a, b, c, d) - 1, a, b, c, d);
      const rz = [a, b, c, d].map(z => z + p.roof);
      if (p.sky) { const [hx0, hy0, hx1, hy1] = p.sky;
        for (const r of [[p.x0, p.y0, p.x1, hy0], [p.x0, hy1, p.x1, p.y1], [p.x0, hy0, hx0, hy1], [hx1, hy0, p.x1, hy1]]) roofGB.quad([r[0], r[1], rz[0]], [r[2], r[1], rz[0]], [r[2], r[3], rz[0]], [r[0], r[3], rz[0]], [0, 0, -1]);
      } else if (p.dyn !== 'slab' && p.mat !== 'pit') roofGB.quad([p.x0, p.y0, rz[0]], [p.x1, p.y0, rz[1]], [p.x1, p.y1, rz[2]], [p.x0, p.y1, rz[3]], [0, 0, -1]);
    }
    for (const m in groups) scene.add(groups[m].mesh(m === 'floor' ? M.floor : M[m] || M.floor));
    // roofs face down only: seen from inside the tunnels, invisible to a camera above them
    scene.add(roofGB.mesh(PALETTE[st].roof));
  }
}
// roof boxes were built with only the bottom face; make sure its normal points down (GB winds faces to their normal).
buildWorld();
M.roof.side = T.FrontSide; M.roof2.side = T.FrontSide;

// ------------------------------------------------------------ dynamic meshes
const DYN = {};
function boxMesh(w, h, d, mat) { const m = new T.Mesh(new T.BoxGeometry(w, h, d), mat); return m; }
{ // platter (hinge at y 40, z -63)
  const g = new T.Group(); g.position.copy(v3(78, 40, -63)); const m = boxMesh(5, .5, 14, M.platterMat = new T.MeshStandardMaterial({map: TX.plate, color: 0xe0c89a, roughness: .7}));
  m.position.set(0, -.25, -7); g.add(m);
  const cw = boxMesh(1.2, 1.2, 1.2, M.gold); cw.position.set(0, 3.5, 1.4); g.add(cw); scene.add(g); DYN.platter = g; }
{ const g = new T.Group(); g.position.copy(v3(38, 58.25, -70.5)); const m = boxMesh(12, .5, 2.5, M.wood); m.position.y = -.25; g.add(m);
  for (let i = -5; i <= 5; i += 2) { const s = boxMesh(1.6, .06, 2.5, M.gold); s.position.set(i, .02, 0); g.add(s); } scene.add(g); DYN.bridge = g; }
{ const g = new T.Group(); g.position.copy(v3(34, 74, -72)); const m = boxMesh(8, .5, 3, M.wood); m.position.set(4, -.25, 0); g.add(m); scene.add(g); DYN.draw = g; }
DYN.slabs = [];
for (let k = 0; k < 12; k++) { const p = byName['slab' + k]; const m = boxMesh(4, .4, 1, M.platterMat); m.position.copy(v3(112, p.y0 + .5, p.z - .2)); scene.add(m); DYN.slabs.push({m, p}); }
{ const g = new T.Group(); const m = boxMesh(2, .3, 2, M.wood); m.position.y = -.15; g.add(m);
  for (const [dx, dz] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) { const r = boxMesh(.08, .9, .08, M.wood); r.position.set(dx * .95, .45, dz * .95); g.add(r); }
  const rope = boxMesh(.05, 9, .05, M.gold); rope.position.y = 4.8; g.add(rope); scene.add(g); DYN.basket = g; }
{ const g = new T.Group(); const m = boxMesh(4, .4, 4, M.wood); m.position.y = -.2; g.add(m);
  for (const [dx, dz] of [[-2, -2], [2, -2], [-2, 2], [2, 2]]) { const r = boxMesh(.12, 3, .12, M.gold); r.position.set(dx * .97, 1.5, dz * .97); g.add(r); }
  const top = boxMesh(4, .12, 4, M.gold); top.position.y = 3; g.add(top); scene.add(g); DYN.lift = g; }
// breakable floor panels and blocks as their own meshes
DYN.panels = {};
for (const p of PIECES.filter(q => q.breakable)) { const gb = new GB(); const [a, b, c, d] = corners(p); gb.box(p.x0, p.y0, p.x1, p.y1, a - .6, a, b, c, d); const m = gb.mesh(M.craze); scene.add(m); DYN.panels[p.name] = m; }
for (const b of BLOCKS) { if (b.mat === 'invisible') continue;
  const gb = new GB(); gb.box(b.x0, b.y0, b.x1, b.y1, b.z0, b.z1, b.z1, b.z1, b.z1);
  const mat = b.mat === 'veil' ? M.veil : b.mat === 'gold' ? M.gold : b.mat === 'geode' ? M.geode : b.mat === 'craze' ? M.craze : b.mat === 'wood' ? M.wood : M.wallS2;
  b.mesh = gb.mesh(b.mat === 'geode' ? M.geodeBlock : mat); scene.add(b.mesh);
  if (b.climb) { for (let z = b.z0 + .25; z < b.z1; z += .25) { const r = boxMesh(.9, .05, .12, M.gold); r.position.copy(v3((b.x0 + b.x1) / 2, b.y1 + .05, z)); scene.add(r); } }
}
for (const n of ['veil_twins', 'veil_saint']) { blockByName[n].active = false; blockByName[n].mesh.visible = false; }   // veils open until a boss fight starts
// geode crystals, the only light (H3)
const GEODES = L.geodes.map(([x, y]) => { const f = floorAt(x, y, 10, 200) || {z: -70}; const z = f.z + 1.6 + rnd() * .8; const grp = new T.Group();
  for (let i = 0; i < 4; i++) { const c = new T.Mesh(new T.OctahedronGeometry(.18 + rnd() * .25), M.geode); c.position.set((rnd() - .5) * .6, (rnd() - .5) * .6, (rnd() - .5) * .6); c.scale.y = 1.8; c.rotation.z = rnd(); grp.add(c); }
  grp.position.copy(v3(x, y, z)); scene.add(grp); return {x, y, z, grp}; });
// the arrival shaft of light through the crazed sky at N01
{ const s = new T.Mesh(new T.CylinderGeometry(1.8, 2.4, 9, 16, 1, true), new T.MeshBasicMaterial({color: 0xfff1d0, transparent: true, opacity: .07, side: T.DoubleSide, depthWrite: false}));
  s.position.copy(v3(12, 12, -55.5)); scene.add(s); }
// lacquer pools, trap props
for (const t of L.traps) {
  if (t.t === 'lacquer') { const [x0, y0, x1, y1] = t.zone; const m = boxMesh(x1 - x0, .05, y1 - y0, M.lacquer); m.position.copy(v3((x0 + x1) / 2, (y0 + y1) / 2, t.z + .03)); scene.add(m); }
  if (t.t === 'deadfall') { const [x0, y0, x1, y1] = t.hit; const g = new T.Group(); for (let i = 0; i < 6; i++) { const d = new T.Mesh(new T.CylinderGeometry(1.4, 1.5, .18, 20), M.platterMat); d.position.y = i * .2; g.add(d); }
    g.position.copy(v3((x0 + x1) / 2, (y0 + y1) / 2, t.z + 4.2)); scene.add(g); t.mesh = g; t.home = g.position.y;
    const wire = boxMesh(.03, .03, t.wire[3] - t.wire[1], M.gold); wire.position.copy(v3(60, (t.wire[1] + t.wire[3]) / 2, t.z + .15)); scene.add(wire); }
  if (t.t === 'press') { const [x0, y0, x1, y1] = t.hit; const m = boxMesh(x1 - x0, 1.2, y1 - y0, M.gold); m.position.copy(v3((x0 + x1) / 2, (y0 + y1) / 2, t.z + 3.6)); scene.add(m); t.mesh = m; t.home = m.position.y;
    const pl = boxMesh(t.plate[2] - t.plate[0], .06, t.plate[3] - t.plate[1], M.gold); pl.position.copy(v3((t.plate[0] + t.plate[2]) / 2, (t.plate[1] + t.plate[3]) / 2, t.z + .03)); scene.add(pl); }
}
for (const z of L.zones) if (z.t === 'spikes') { const [x0, y0, x1, y1] = z.zone; const g = new T.Group();
  for (let i = 0; i < 10; i++) { const c = new T.Mesh(new T.ConeGeometry(.18, 1.2, 6), M.geode); c.rotation.x = Math.PI; c.position.set(x0 + rnd() * (x1 - x0) - (x0 + x1) / 2, 0, -(y0 + rnd() * (y1 - y0) - (y0 + y1) / 2)); g.add(c); }
  g.position.copy(v3((x0 + x1) / 2, (y0 + y1) / 2, z.z + 3.4)); scene.add(g); z.mesh = g; z.home = g.position.y; }

// ------------------------------------------------------------ collision against walls and blocks
function blockedAt(x, y, zLo, zHi) {
  for (let i = Math.floor((x - RAD) / CELL); i <= Math.floor((x + RAD) / CELL); i++) for (let j = Math.floor((y - RAD) / CELL); j <= Math.floor((y + RAD) / CELL); j++) {
    const ws = WALLS.get(wk(i, j)); if (!ws) continue;
    for (const [lo, hi] of ws) if (hi > zLo && lo < zHi) { // circle vs cell square
      const cx = clamp(x, i * CELL, (i + 1) * CELL), cy = clamp(y, j * CELL, (j + 1) * CELL); if ((cx - x) ** 2 + (cy - y) ** 2 < RAD * RAD) return true; }
  }
  for (const b of BLOCKS) { if (!b.active) continue; if (b.z1 <= zLo || b.z0 >= zHi) continue;
    const cx = clamp(x, b.x0, b.x1), cy = clamp(y, b.y0, b.y1); if ((cx - x) ** 2 + (cy - y) ** 2 < RAD * RAD) return true; }
  return false;
}
function moveBody(o, dx, dy, h = 1.1) { // axis-separated slide
  const zLo = o.z + .35, zHi = o.z + h;
  if (!blockedAt(o.x + dx, o.y, zLo, zHi)) o.x += dx;
  if (!blockedAt(o.x, o.y + dy, zLo, zHi)) o.y += dy;
}

// ------------------------------------------------------------ audio and captions (every sound cue also has a caption)
let AC = null;
function tone(f, d, type = 'sine', v = .15, slide = 0) { try { AC = AC || new AudioContext(); const o = AC.createOscillator(), g = AC.createGain(); o.type = type; o.frequency.value = f;
  if (slide) o.frequency.exponentialRampToValueAtTime(Math.max(20, f + slide), AC.currentTime + d); g.gain.value = v; g.gain.exponentialRampToValueAtTime(.001, AC.currentTime + d); o.connect(g); g.connect(AC.destination); o.start(); o.stop(AC.currentTime + d); } catch (e) {} }
const SFX = {ring: () => { tone(880, 1.4, 'sine', .12); tone(1320, 1.1, 'sine', .06); }, groan: () => tone(70, 1.4, 'sawtooth', .07, -20), thud: () => tone(90, .4, 'square', .12, -60),
  hit: () => tone(240, .12, 'square', .08, -120), crack: () => tone(1400, .25, 'triangle', .07, -900), rest: () => { tone(392, 1.2, 'sine', .08); tone(587, 1.6, 'sine', .06); }};
const capEl = $('cap'); let capT = 0;
function caption(t, s = 2.2) { capEl.textContent = t; capEl.hidden = false; capT = s; }
const toastEl = $('toast'); let toastT = 0;
function toast(t, s = 3.5) { toastEl.textContent = t; toastEl.hidden = false; toastT = s; }

// ------------------------------------------------------------ noise: the Menders are blind and hunt by sound
const NOISE = [];
function noise(x, y, z, r, src = 'doll') { NOISE.push({x, y, z, r, src, t: 0}); }

// ------------------------------------------------------------ the doll
const doll = {x: L.spawn[0], y: L.spawn[1], z: L.spawn[2], vz: 0, yaw: Math.PI, ground: null, fallFrom: null, act: null, actT: 0, inv: 0, climb: false, sled: false, healT: 0, dead: false, noiseT: 0};
const dollG = new T.Group();
{ const burlap = new T.MeshStandardMaterial({color: 0xb08a5a, roughness: 1}); const b = new T.Mesh(new T.CylinderGeometry(.26, .32, .75, 10), burlap); b.position.y = .45; dollG.add(b);
  const h = new T.Mesh(new T.SphereGeometry(.24, 14, 10), burlap); h.position.y = 1.0; dollG.add(h);
  for (const s of [-.09, .09]) { const e = new T.Mesh(new T.CylinderGeometry(.055, .055, .03, 10), new T.MeshStandardMaterial({color: 0x111111, roughness: .2})); e.rotation.x = Math.PI / 2; e.position.set(s, 1.03, -.22); dollG.add(e); }
  const sw = new T.Mesh(new T.BoxGeometry(.05, .05, .9), new T.MeshStandardMaterial({color: 0xcfd4da, metalness: .8, roughness: .3})); sw.position.set(.32, .55, -.4); dollG.add(sw); dollG.sword = sw;
  scene.add(dollG); }
const keys = {}; let yaw = Math.PI, pitch = -.25, locked = false;
addEventListener('keydown', e => { keys[e.code] = true; if (['Space', 'ArrowUp', 'ArrowDown'].includes(e.code)) e.preventDefault(); onKey(e.code); });
addEventListener('keyup', e => { keys[e.code] = false; });
canvas.addEventListener('mousedown', e => { if (!started) return; if (!locked) { try { canvas.requestPointerLock(); } catch (er) {} } if (e.button === 0) attack('light'); if (e.button === 2) attack('heavy'); });
canvas.addEventListener('contextmenu', e => e.preventDefault());
document.addEventListener('pointerlockchange', () => { locked = document.pointerLockElement === canvas; });
let dragX = null;
addEventListener('mousemove', e => { if (locked) { yaw -= e.movementX * .0025; pitch = clamp(pitch - e.movementY * .002, -1.1, .6); } else if (e.buttons && dragX !== null) { yaw -= (e.clientX - dragX) * .005; } dragX = e.clientX; });

function onKey(c) {
  if (!started) return;
  if (c === 'KeyJ') attack('light'); if (c === 'KeyK') attack('heavy');
  if (c === 'Space') roll(); if (c === 'KeyQ') heal(); if (c === 'KeyE') interact();
  if (c === 'KeyM') { mapOn = !mapOn; $('map').hidden = !mapOn; }
  if (c === 'Enter' && doll.dead) respawn();
}

// ------------------------------------------------------------ enemies
const TYPES = {
  mender: {hp: 40, sp: 2.2, run: 3.4, reach: 2.0, wind: .9, dmg: 18, rec: 1.2, hear: 1, h: 1.35, col: 0xa98458, leash: 22},
  crab: {hp: 14, sp: 3.6, run: 3.6, reach: 1.3, wind: .45, dmg: 8, rec: .7, hear: 0, h: .5, col: 0xd9c6a4, leash: 14},
  tender: {hp: 30, sp: 1.8, run: 2.2, reach: 1.6, wind: .7, dmg: 8, rec: 1, hear: 1, h: 1.9, col: 0xcfc4b0, leash: 14, ranged: true},
  hound: {hp: 25, sp: 4, run: 6.5, reach: 1.6, wind: .4, dmg: 10, rec: .8, hear: 1.3, h: .8, col: 0xc9a24a, leash: 40},
  twins: {hp: 220, sp: 2.0, run: 2.6, reach: 3.5, wind: 1.1, dmg: 25, rec: 1.5, hear: 2, h: 2.4, col: 0xc29a5a, leash: 60, boss: true, arena: 'twins'},
  twinA: {hp: 70, sp: 3.2, run: 4.2, reach: 2.0, wind: .6, dmg: 15, rec: .9, hear: 2, h: 1.6, col: 0xd8b070, leash: 60, boss: true, arena: 'twins'},
  twinB: {hp: 90, sp: 1.8, run: 2.2, reach: 3.0, wind: 1.0, dmg: 28, rec: 1.4, hear: 2, h: 1.8, col: 0xa6824c, leash: 60, boss: true, arena: 'twins'},
  saint: {hp: 400, sp: 2.4, run: 3.0, reach: 2.6, wind: 1.0, dmg: 30, rec: 1.6, hear: 3, h: 4.5, col: 0xe8dcc0, leash: 60, boss: true, arena: 'saint'},
};
function enemyMesh(t) {
  const d = TYPES[t], g = new T.Group(), mat = new T.MeshStandardMaterial({color: d.col, roughness: .9, emissive: 0x000000});
  const gold = M.gold;
  if (t === 'crab') { const s = new T.Mesh(new T.CylinderGeometry(.6, .7, .18, 16), new T.MeshStandardMaterial({map: TX.plate, color: 0xf0e2c8, roughness: .5})); s.position.y = .35; g.add(s);
    for (let i = 0; i < 6; i++) { const l = new T.Mesh(new T.CylinderGeometry(.03, .03, .6, 4), gold); const a = i / 6 * Math.PI * 2; l.position.set(Math.cos(a) * .55, .2, Math.sin(a) * .55); l.rotation.z = Math.cos(a) * .9; l.rotation.x = Math.sin(a) * .9; g.add(l); } }
  else if (t === 'hound') { const b = new T.Mesh(new T.BoxGeometry(.45, .4, 1.3), new T.MeshStandardMaterial({color: d.col, metalness: .7, roughness: .4, wireframe: false})); b.position.y = .6; g.add(b);
    const h = new T.Mesh(new T.BoxGeometry(.32, .3, .5), b.material); h.position.set(0, .75, -.8); g.add(h);
    for (const [x, z] of [[-.18, -.5], [.18, -.5], [-.18, .5], [.18, .5]]) { const l = new T.Mesh(new T.CylinderGeometry(.04, .04, .45, 4), gold); l.position.set(x, .22, z); g.add(l); } }
  else { const w = t === 'twins' ? 1.2 : t === 'saint' ? 1.1 : .32; const hh = d.h;
    const b = new T.Mesh(new T.CylinderGeometry(w * .8, w, hh * .7, 12), mat); b.position.y = hh * .38; g.add(b);
    const head = new T.Mesh(new T.SphereGeometry(w * .62 + .06, 14, 10), mat); head.position.y = hh * .82; g.add(head);
    const band = new T.Mesh(new T.TorusGeometry(w * .62 + .06, .05, 6, 20), gold); band.position.y = hh * .83; band.rotation.x = Math.PI / 2; g.add(band);
    const seam = new T.Mesh(new T.BoxGeometry(.05, hh * .7, w * 2.02), gold); seam.position.y = hh * .38; g.add(seam);
    const arm = new T.Mesh(new T.BoxGeometry(.12, hh * .45, .12), mat); arm.position.set(w + .1, hh * .55, 0); g.add(arm); g.arm = arm;
    const tool = new T.Mesh(new T.BoxGeometry(.08, .08, t === 'saint' ? 4 : 1.1), gold); tool.position.set(w + .1, hh * .35, -.5); g.add(tool); g.tool = tool;
    if (t === 'twins') { const arm2 = arm.clone(); arm2.position.x = -w - .1; g.add(arm2); const a3 = arm.clone(); a3.position.y = hh * .4; g.add(a3); const a4 = arm2.clone(); a4.position.y = hh * .4; g.add(a4); }
    if (t === 'saint') { const halo = new T.Mesh(new T.TorusGeometry(1.3, .06, 6, 40), gold); halo.position.y = hh * 1.02; halo.rotation.x = Math.PI / 2.3; g.add(halo); }
    if (t === 'tender') { const pot = new T.Mesh(new T.CylinderGeometry(.3, .35, .5, 10), M.lacquer); pot.position.set(0, hh * .55, .35); g.add(pot); } }
  g.mat = mat; scene.add(g); return g;
}
const ENEMIES = [];
function spawnEnemy(def, extra = {}) {
  const d = TYPES[def.t]; const e = Object.assign({t: def.t, d, x: def.p[0], y: def.p[1], z: def.p[2], post: [def.p[0], def.p[1], def.p[2]], hp: d.hp, state: 'idle', st: 0,
    target: null, heard: 0, yaw: 0, vz: 0, patrol: def.patrol, pi: 0, def, mesh: enemyMesh(def.t), alive: true, boss: !!d.boss, stun: 0}, extra);
  ENEMIES.push(e); return e;
}
function resetEnemies(full) {
  for (const e of ENEMIES) scene.remove(e.mesh); ENEMIES.length = 0;
  for (const def of L.enemies) {
    if (def.t === 'twins' && S.flags.twins_dead) continue; if (def.t === 'saint' && S.flags.saint_dead) continue;
    spawnEnemy(def);
  }
  S.bossActive = null; S.twinsSplit = false; S.saintPhase = 1; S.saintAdds = false;
  for (const p of ['pillar0', 'pillar1', 'pillar2']) { const b = blockByName[p]; b.active = true; b.mesh.visible = true; }
  for (const t of L.traps) { t.state = 'armed'; t.tt = 0; if (t.mesh) t.mesh.position.y = t.home; }
  for (const z of L.zones) { z.state = 'armed'; z.tt = 0; if (z.mesh) { z.mesh.position.y = z.home; z.mesh.visible = true; } }
  if (S.broken.H01c) { S.broken.H01c = false; DYN.panels.H01c.visible = true; }  // the fault floor heals on rest (H01c)
}

// ------------------------------------------------------------ actions
function attack(kind) {
  if (doll.dead || doll.act || doll.climb || doll.sled || S.ended) return;
  if (!(keys.KeyW || keys.KeyA || keys.KeyS || keys.KeyD)) doll.yaw = yaw;   // standing still: swing where the camera looks
  doll.act = kind; doll.actT = 0; doll.hitDone = false;
  noise(doll.x, doll.y, doll.z, 8);
}
function roll() { if (doll.dead || doll.act || doll.climb || doll.sled || !doll.ground || S.slow > 0 || S.ended) return; doll.act = 'roll'; doll.actT = 0; doll.rollYaw = null; noise(doll.x, doll.y, doll.z, 9); }
function heal() { if (doll.dead || doll.act || S.flask <= 0 || S.hp >= S.maxHp) return; S.flask--; doll.act = 'heal'; doll.actT = 0; }
function damage(n, from) {
  if (S.film) return false;   // the recorded playthrough never dies
  if (doll.dead || doll.inv > 0 || (doll.act === 'roll' && doll.actT > .08 && doll.actT < .42)) return false;
  S.hp -= n; doll.inv = .45; SFX.hit(); flash(); if (S.hp <= 0) die('Torn apart'); return true;
}
let flashT = 0; function flash() { flashT = .25; }
function die(why) {
  if (doll.dead) return; doll.dead = true; S.deaths++; S.hp = 0; $('dead').hidden = false; $('deadwhy').textContent = why; if (document.pointerLockElement) document.exitPointerLock();
}
function respawn() {
  const cp = S.cp ? L.checkpoints[S.cp] : L.spawn; doll.x = cp[0]; doll.y = cp[1] + (S.cp ? 1.5 : 0); doll.z = cp[2] + (S.cp ? .2 : 0); doll.vz = 0; doll.fallFrom = null;
  doll.dead = false; doll.act = null; doll.climb = false; doll.sled = false; S.hp = S.maxHp; S.flask = S.maxFlask; S.slow = 0; $('dead').hidden = true;
  resetEnemies(); for (const n of ['veil_twins', 'veil_saint']) { blockByName[n].active = false; blockByName[n].mesh.visible = false; }
}
function near(p, r) { return (doll.x - p[0]) ** 2 + (doll.y - p[1]) ** 2 < r * r && Math.abs(doll.z - p[2]) < 2.5; }
let kintLine = 0;
function interactTarget() {
  for (const [k, p] of Object.entries(L.checkpoints)) if (near(p, 2.2)) return {label: 'Rest at the pin cushion', fn: () => rest(k)};
  if (near(L.npc.pos, 2.4)) return {label: 'Talk to Old Kint', fn: () => { caption('Old Kint: ' + L.npc.lines[kintLine % L.npc.lines.length], 5); kintLine++; }};
  for (const it of L.items) if (!S.taken[it.name + it.p] && near(it.p, 1.8)) return {label: 'Pick up: ' + it.name, fn: () => { S.taken[it.name + it.p] = true; it.mesh.visible = false; toast(it.note); if (it.seed) { S.maxFlask++; S.flask++; } }};
  if (doll.climb) return null;
  const stp = blockByName.staples; const sb = [70, 92.9, -80], st = [70, 91.1, -74];
  if (near(sb, 1.4) && Math.abs(doll.z + 80) < .8) return S.flags.twins_dead ? {label: 'Climb the staples', fn: () => startClimb(-80)} : {label: 'The crack is sealed with gold', fn: () => caption('[the staples are gilded shut]')};
  if (near(st, 1.4) && Math.abs(doll.z + 74) < .8 && S.flags.twins_dead) return {label: 'Climb down the staples', fn: () => startClimb(-74)};
  for (const lv of L.levers) if (near(lv.p, 1.8)) {
    if (lv.id === 'drawbridge' && S.draw.mode !== 'up') continue;
    if (lv.id === 'slabs' && S.slabs > 0) continue;
    if (lv.id === 'platter_pawl' && !(S.platter.mode === 'down' && onPiece('platter'))) continue;
    if (lv.id === 'platter_chain' && S.platter.mode !== 'level') continue;
    if ((lv.id === 'basket_bottom' || lv.id === 'basket_top') && S.basketMoving) continue;
    if (lv.id === 'lift' && (!S.flags.saint_dead || S.lift.moving || S.lift.z > -87)) continue;
    return {label: lv.label, fn: () => lever(lv.id)};
  }
  if (onPiece('basket') && !S.basketMoving) return {label: 'Pull the hoist chain', fn: () => lever('basket_bottom')};
  if (onPiece('lift') && S.flags.saint_dead && !S.lift.moving && S.lift.z < -87) return {label: 'Pull the cage lever', fn: () => lever('lift')};
  return null;
}
function onPiece(name) { return doll.ground && doll.ground.p && doll.ground.p.name === name; }
function interact() { if (doll.dead || S.ended) return; const t = interactTarget(); if (t) t.fn(); }
function rest(k) { S.cp = k; S.hp = S.maxHp; S.flask = S.maxFlask; resetEnemies(); SFX.rest(); caption('[you rest; the gilded ones return to their posts]', 3); }
function lever(id) {
  SFX.thud();
  if (id === 'drawbridge') { S.draw.mode = 'lowering'; caption('[the drawbridge chain runs out]'); }
  if (id === 'slabs') { S.slabsGo = true; caption('[stone grinds: slabs slide out of the cliff]'); }
  if (id === 'platter_pawl') { S.platter.mode = 'raising'; caption('[the counterweight drops; the platter lifts]'); }
  if (id === 'platter_chain') { S.platter.mode = 'lowering'; }
  if (id === 'basket_bottom' || id === 'basket_top') { S.basket.to = Math.abs(S.basket.z + 76) < .1 ? -69 : -76; S.basketMoving = true; caption('[the hoist chain rattles]', 1.5); }
  if (id === 'sled') { doll.sled = true; doll.x = 46; doll.y = 141; caption('[you ride a plate down the scree: loud]'); }
  if (id === 'lift') { S.lift.moving = true; caption('[the gate latches; the cage begins to rise]', 3); }
}
function startClimb(z) { doll.climb = true; doll.x = 70; doll.y = 92.85; doll.z = z === -80 ? -80 : -75.2; doll.vz = 0; doll.yaw = 0; }

// ------------------------------------------------------------ player update
function updateDoll(dt) {
  if (doll.dead || S.ended) return;
  doll.inv = Math.max(0, doll.inv - dt); S.slow = Math.max(0, S.slow - dt);
  if (doll.climb) { // VT05 staple climb
    const dz = (keys.KeyW ? 1 : 0) - (keys.KeyS ? 1 : 0); doll.z += dz * 1.2 * dt;
    if (doll.z >= -74.2) { doll.climb = false; doll.z = -74; doll.y = 90.4; doll.yaw = Math.PI; yaw = Math.PI; keys.KeyW = false; }
    if (doll.z <= -80) { doll.climb = false; doll.z = -80; doll.y = 93.4; }
    return;
  }
  if (doll.sled) { // VT06 scree sled: fast, one-way, loud
    doll.y += 5.25 * dt; doll.x = clamp(doll.x + ((keys.KeyD ? 1 : 0) - (keys.KeyA ? 1 : 0)) * 2 * dt, 44.4, 47.6);
    const f = floorAt(doll.x, doll.y, doll.z + 1, 2); if (f) doll.z = f.z; doll.yaw = Math.PI;
    if ((doll.noiseT -= dt) < 0) { noise(doll.x, doll.y, doll.z, 20); doll.noiseT = .3; }
    if (doll.y >= 160) { doll.sled = false; } return;
  }
  // input direction relative to the camera
  let ix = (keys.KeyD ? 1 : 0) - (keys.KeyA ? 1 : 0), iy = (keys.KeyW ? 1 : 0) - (keys.KeyS ? 1 : 0);
  if (keys.ArrowLeft) yaw += 2.2 * dt; if (keys.ArrowRight) yaw -= 2.2 * dt;
  const fx = -Math.sin(yaw), fy = Math.cos(yaw); // camera forward in paper (x, y)
  let mx = fx * iy + fy * ix, my = fy * iy - fx * ix; const ml = Math.hypot(mx, my); if (ml > 0) { mx /= ml; my /= ml; }
  const running = keys.ShiftLeft || keys.ShiftRight;
  let speed = running ? 6 : 3; if (S.slow > 0 || inZone('lacquer')) speed = 1.5;
  const g = doll.ground && doll.ground.p;
  if (g && g.dyn === 'platter' && S.platter.mode !== 'level' && S.platter.mode !== 'down') speed = Math.min(speed, 3);
  if (doll.act === 'heal') { speed = 1; doll.actT += dt; if (doll.actT > .8) { S.hp = Math.min(S.maxHp, S.hp + 45); doll.act = null; } }
  let vx = mx * speed, vy = my * speed;
  if (doll.act === 'roll') { doll.actT += dt; const a = ml > 0 ? Math.atan2(-mx, my) : doll.yaw; if (doll.rollYaw == null) doll.rollYaw = a; vx = -Math.sin(doll.rollYaw) * 7; vy = Math.cos(doll.rollYaw) * 7; if (doll.actT > .5) doll.act = null; }
  else if (doll.act === 'light' || doll.act === 'heavy') { vx *= .25; vy *= .25; }
  if (ml > 0 && doll.act !== 'roll') doll.yaw = Math.atan2(-mx, my);
  // hazards that move the doll
  if (g && g.slide) { vy = 8; vx *= .5; }                                   // VT04 glaze chute: slide downhill (+y)
  if (g && g.dyn === 'bridge' && Math.abs(S.bridge) > .05 && (running || doll.act === 'roll')) vy += -Math.sign(S.bridge) * 3; // H02
  if (doll.act !== 'light' && doll.act !== 'heavy' && isFinite(vx) && isFinite(vy)) moveBody(doll, vx * dt, vy * dt);
  // noise from movement (M08)
  if ((doll.noiseT -= dt) < 0 && ml > 0 && doll.ground) { const scree = g && g.scree || inZone('scree'); noise(doll.x, doll.y, doll.z, (running ? 14 : 6) * (scree ? 1.45 : 1)); doll.noiseT = .3; }
  // vertical: ground, falling, landing
  const f = floorAt(doll.x, doll.y, doll.z);
  if (f && doll.vz <= 0 && doll.z - f.z <= (doll.ground ? STEP : .05)) {
    if (!doll.ground && doll.fallFrom !== null && !S.film) { const h = doll.fallFrom - f.z; if (h > 8) { die('Shattered by the fall'); return; } if (h > 3) { S.hp -= (h - 3) * 12; flash(); SFX.thud(); if (S.hp <= 0) { die('Shattered by the fall'); return; } } }
    doll.z = f.z; doll.vz = 0; doll.ground = f; doll.fallFrom = null;
  } else {
    if (doll.ground) doll.fallFrom = doll.z; doll.ground = null; doll.vz -= GRAV * dt; doll.z += doll.vz * dt;
    if (f && doll.z < f.z && doll.vz < 0) { doll.z = f.z; }
    if (doll.z < -110) die('Lost to the dark below');
  }
  // breakable floors under the doll
  if (doll.ground && doll.ground.p && doll.ground.p.breakable === 'step') { const p = doll.ground.p; p.stepT = (p.stepT || 0) + dt;
    if (p.stepT > (p.lethal ? .45 : .3)) breakPanel(p.name); else if (p.stepT < dt * 1.5) caption('[the floor crackles]', 1.2); }
  // attacks
  if (doll.act === 'light' || doll.act === 'heavy') {
    doll.actT += dt; const hitAt = doll.act === 'light' ? .15 : .6, end = doll.act === 'light' ? .38 : .95;
    if (!doll.hitDone && doll.actT >= hitAt) { doll.hitDone = true; strike(doll.act); }
    if (doll.actT >= end) doll.act = null;
  }
  // traps and zones
  for (const t of L.traps) {
    if (t.t === 'deadfall' && t.state === 'armed' && inRect(t.wire, doll) && Math.abs(doll.z - t.z) < 1) { t.state = 'falling'; t.tt = 0; caption('[a wire snaps; something shifts overhead]'); }
    if (t.t === 'press' && t.state === 'armed' && inRect(t.plate, doll) && Math.abs(doll.z - t.z) < 1) { t.state = 'dropping'; t.tt = 0; caption('[the press screw turns]'); }
  }
  if (inZone('lacquer') && doll.ground) S.slow = Math.max(S.slow, .2);
}
function inRect(r, o) { return o.x > r[0] && o.x < r[2] && o.y > r[1] && o.y < r[3]; }
function inZone(t) { for (const z of L.zones) if (z.t === t && inRect(z.zone, doll)) return true; for (const tr of L.traps) if (tr.t === t && inRect(tr.zone, doll) && Math.abs(doll.z - tr.z) < 1) return true; return false; }
function breakPanel(name) {
  if (S.broken[name]) return; S.broken[name] = true; DYN.panels[name].visible = false; SFX.crack(); caption('[the crazing shatters]'); noise(...centerOf(byName[name]), 18);
  if (name === 'H01b') toast('The panel gives way into the dark below.');
}
function centerOf(p) { return [(p.x0 + p.x1) / 2, (p.y0 + p.y1) / 2, p.z]; }
function strike(kind) {
  const fx = -Math.sin(doll.yaw), fy = Math.cos(doll.yaw), reach = kind === 'light' ? 2.2 : 2.6, dmg = kind === 'light' ? 12 : 30;
  let any = false;
  for (const e of ENEMIES) { if (!e.alive) continue; const dx = e.x - doll.x, dy = e.y - doll.y, d = Math.hypot(dx, dy);
    const size = e.t === 'twins' || e.t === 'saint' ? 1.1 : .3;
    if (d < reach + size && Math.abs(e.z - doll.z) < 2.5 && (dx * fx + dy * fy) / (d || 1) > .35) { hurtEnemy(e, dmg, dx, dy, kind); any = true; } }
  if (any) SFX.hit();
  noise(doll.x, doll.y, doll.z, kind === 'heavy' ? 14 : 10);
  const px = doll.x + fx * 1.6, py = doll.y + fy * 1.6;
  // rings: geodes and pillars answer a blow (M07, the S2 twist)
  for (const gd of GEODES) if (Math.hypot(gd.x - px, gd.y - py) < 2.4 && Math.abs(gd.z - doll.z) < 3.5) ringAt(gd.x, gd.y, gd.z);
  for (const b of BLOCKS) { if (!b.active) continue; const cx = clamp(px, b.x0, b.x1), cy = clamp(py, b.y0, b.y1);
    if (Math.hypot(cx - px, cy - py) > 1.3 || doll.z + 1 < b.z0 || doll.z > b.z1) continue;
    if (b.pillar) { ringAt((b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2, doll.z, b); }
    if (b.breakable === 'ring3') { b.rings = (b.rings || 0) + 1; ringAt(px, py, doll.z); if (b.rings >= 3) breakBlock(b, 'The singing geode splits open.'); }
    if (kind === 'heavy' && b.breakable === 'heavy') breakBlock(b, 'The crazed wall caves in.');
    if (kind === 'heavy' && b.breakable === 'heavy_from_north' && doll.y > 165.4) breakBlock(b, 'The cracked geode panel falls away: a way back to the scree.');
  }
  for (const z of L.zones) if (z.t === 'spikes' && z.state === 'armed' && Math.hypot(z.trigger[0] - px, z.trigger[1] - py) < 2.2) { z.state = 'falling'; z.tt = 0; ringAt(z.trigger[0], z.trigger[1], doll.z); caption('[the ceiling crystals sing]'); }
  if (kind === 'heavy') for (const p of PIECES) if (p.breakable === 'heavy' && !S.broken[p.name] && px > p.x0 - .8 && px < p.x1 + .8 && py > p.y0 - .8 && py < p.y1 + .8 && Math.abs(p.z - doll.z) < 1.2) breakPanel(p.name);
}
function breakBlock(b, msg) { b.active = false; b.mesh.visible = false; SFX.crack(); toast(msg); noise((b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2, b.z0, 18); }
function ringAt(x, y, z, pillar) { SFX.ring(); caption('[a geode rings]', 1.4); noise(x, y, z, 16, pillar ? 'pillar' : 'geode'); if (pillar) S.ringPillar = {b: pillar, t: 0}; }
function hurtEnemy(e, dmg, dx, dy, kind) {
  let m = 1; const back = -Math.sin(e.yaw) * dx + Math.cos(e.yaw) * dy; if (back > 0) m = e.t === 'twins' ? 2 : 1.5; if (e.stun > 0) m *= 1.5;
  e.hp -= dmg * m * (S.filmDmg || 1); e.mesh.mat && e.mesh.mat.emissive.setHex(0x553322); e.hitT = .12;
  if (e.state === 'idle' || e.state === 'move') { e.target = [doll.x, doll.y, doll.z]; e.heard = 6; e.state = 'move'; }
  if (e.hp <= 0) killEnemy(e, kind);
}
function killEnemy(e, kind) {
  e.alive = false; scene.remove(e.mesh);
  if (e.t === 'crab' && kind === 'heavy' && !e.mini) for (const s of [-.6, .6]) { const c = spawnEnemy({t: 'crab', p: [e.x + s, e.y, e.z]}, {mini: true, hp: 6, state: 'move', target: [doll.x, doll.y, doll.z], heard: 4}); c.mesh.scale.setScalar(.6); }
  if (e.t === 'twins') { S.twinsSplit = true; caption('[the seam tears: two dolls stand where one was]', 3);
    spawnEnemy({t: 'twinA', p: [e.x - 1, e.y, e.z]}, {state: 'move', heard: 9, target: [doll.x, doll.y, doll.z]}); spawnEnemy({t: 'twinB', p: [e.x + 1, e.y, e.z]}, {state: 'move', heard: 9, target: [doll.x, doll.y, doll.z]}); }
  if ((e.t === 'twinA' || e.t === 'twinB') && !ENEMIES.some(o => o.alive && (o.t === 'twinA' || o.t === 'twinB'))) {
    S.flags.twins_dead = true; blockByName.gate_twins.active = false; blockByName.gate_twins.mesh.visible = false; blockByName.veil_twins.active = false; blockByName.veil_twins.mesh.visible = false;
    blockByName.staples.mesh.material = M.wood; toast('THE GILDED TWINS: UNMENDED. The east gate and the staples are open.', 5); S.bossActive = null; }
  if (e.t === 'saint') { S.flags.saint_dead = true; for (const n of ['gate_lift', 'veil_saint']) { blockByName[n].active = false; blockByName[n].mesh.visible = false; }
    toast('THE SAINT OF SEAMS: UNMENDED. The gold seam on the lift gate cracks open.', 6); S.bossActive = null; }
}

// ------------------------------------------------------------ enemy AI: listen, close in, telegraph, strike
function updateEnemies(dt) {
  for (const n of NOISE) {
    for (const e of ENEMIES) { if (!e.alive || !e.d.hear) continue; const d = Math.hypot(e.x - n.x, e.y - n.y);
      if (e.t === 'saint' && S.bossActive && n.src === 'pillar' && d < 10 && (e.state === 'move' || e.state === 'idle') && e.stun <= 0) { e.state = 'wind'; e.st = 0; e.aim = [n.x, n.y]; continue; }
      if (d < n.r * e.d.hear && Math.abs(e.z - n.z) < 6 && (e.state === 'idle' || e.state === 'move' || e.state === 'return')) {
        if (e.boss && !S.bossActive) continue;
        e.target = [n.x, n.y, n.z]; e.heard = 6; if (e.state !== 'move') e.state = 'move'; e.heardSrc = n.src; } }
  }
  NOISE.length = 0;
  for (const e of ENEMIES) {
    if (!e.alive) continue; const d = e.d; e.st += dt; e.stun = Math.max(0, e.stun - dt);
    if (e.hitT > 0 && (e.hitT -= dt) <= 0 && e.mesh.mat) e.mesh.mat.emissive.setHex(0x000000);
    const pd = Math.hypot(doll.x - e.x, doll.y - e.y), pz = Math.abs(doll.z - e.z);
    if (e.boss && !S.bossActive) { idleBob(e, dt); continue; }
    if (e.stun > 0) { e.mesh.rotation.z = Math.sin(S.time * 20) * .05; continue; }
    if (e.t === 'crab' && e.state === 'idle' && pd < 3 && pz < 2) { e.state = 'move'; e.target = [doll.x, doll.y, doll.z]; e.heard = 5; }
    if (e.state === 'idle') { if (e.patrol) { const p = e.patrol[e.pi]; if (stepToward(e, p[0], p[1], d.sp * .7, dt) < .5) e.pi = (e.pi + 1) % e.patrol.length; } idleBob(e, dt); }
    if (e.state === 'move') {
      e.heard -= dt; if (pd < 3.5 && pz < 2.5 && !doll.dead) e.target = [doll.x, doll.y, doll.z]; // close enough to feel the doll
      if (e.t === 'tender' && pd < 15 && pd > 3 && e.st > 2.8 && !doll.dead) { throwLacquer(e); e.st = 0; }
      else if (pd < d.reach + .2 && pz < 2.2 && !doll.dead) { e.state = 'wind'; e.st = 0; e.aim = [doll.x, doll.y]; if (e.t === 'saint') e.aim = lungeTarget(e); }
      else if (e.target) { const leash = Math.hypot(e.target[0] - e.post[0], e.target[1] - e.post[1]) > d.leash; if (leash || e.heard <= 0) e.state = 'return';
        else stepToward(e, e.target[0], e.target[1], d.run, dt); }
    }
    if (e.state === 'return') { if (stepToward(e, e.post[0], e.post[1], d.sp, dt) < .5) { e.state = 'idle'; e.target = null; } }
    if (e.state === 'wind') { // the tell: arm and tool raised, a pale flash
      const k = clamp(e.st / d.wind, 0, 1); if (e.mesh.arm) { e.mesh.arm.rotation.x = -k * 2.2; e.mesh.tool.position.y = e.mesh.arm.position.y + k * .6; }
      if (e.mesh.mat) e.mesh.mat.emissive.setHex(k > .5 ? 0x443322 : 0x221100);
      if (e.st >= d.wind) { e.state = 'strike'; e.st = 0; if (e.t === 'saint') e.lunge = {from: [e.x, e.y], to: e.aim, t: 0}; }
    }
    if (e.state === 'strike') {
      if (e.t === 'saint') { // lunge along the line to the loudest sound
        e.lunge.t += dt / .35; const t = clamp(e.lunge.t, 0, 1); const nx = lerp(e.lunge.from[0], e.lunge.to[0], t), ny = lerp(e.lunge.from[1], e.lunge.to[1], t);
        if (!blockedAt(nx, ny, e.z + .5, e.z + 3)) { e.x = nx; e.y = ny; }
        if (Math.hypot(doll.x - e.x, doll.y - e.y) < 2.4 && Math.abs(doll.z - e.z) < 2.5 && !e.hitP) { if (damage(d.dmg)) e.hitP = true; }
        if (t >= 1) { e.hitP = false; checkPillarHit(e); e.state = 'rec'; e.st = 0; }
      } else {
        const fx = -Math.sin(e.yaw), fy = Math.cos(e.yaw), dx = doll.x - e.x, dy = doll.y - e.y, dd = Math.hypot(dx, dy);
        const arc = e.t === 'twins' ? -.7 : .2;
        if (dd < d.reach * 1.15 && Math.abs(doll.z - e.z) < 2.2 && (dx * fx + dy * fy) / (dd || 1) > arc) damage(d.dmg);
        e.state = 'rec'; e.st = 0; SFX.thud();
      }
      if (e.mesh.arm) { e.mesh.arm.rotation.x = .6; }
    }
    if (e.state === 'rec') { if (e.mesh.mat) e.mesh.mat.emissive.setHex(0); if (e.mesh.arm) e.mesh.arm.rotation.x *= .9; if (e.st >= d.rec) { e.state = 'move'; e.heard = Math.max(e.heard, 2); } }
    // gravity for enemies (a broken panel drops them)
    const f = floorAt(e.x, e.y, e.z);
    if (f && e.z - f.z <= .6) { if (e.fallFrom !== undefined && e.fallFrom - f.z > 3) { e.hp -= (e.fallFrom - f.z - 3) * 14; if (e.fallFrom - f.z > 8 || e.hp <= 0) { killEnemy(e, 'fall'); continue; } } e.z = f.z; e.vz = 0; e.fallFrom = undefined; }
    else { if (e.fallFrom === undefined) e.fallFrom = e.z; e.vz -= GRAV * dt; e.z += e.vz * dt; if (e.z < -110) { killEnemy(e, 'fall'); continue; } }
    e.mesh.position.copy(v3(e.x, e.y, e.z)); e.mesh.rotation.y = e.yaw;
  }
  if (S.bossActive === 'saint') saintPhase();
}
function idleBob(e, dt) { e.mesh.position.copy(v3(e.x, e.y, e.z)); e.mesh.rotation.y = e.yaw + Math.sin(S.time * .7 + e.x) * .15; }
function stepToward(e, tx, ty, sp, dt) {
  const dx = tx - e.x, dy = ty - e.y, d = Math.hypot(dx, dy); if (d < .05) return d;
  e.yaw = Math.atan2(-dx, dy); const s = Math.min(d, sp * dt), nx = e.x + dx / d * s, ny = e.y + dy / d * s;
  const f = floorAt(nx, ny, e.z); if (!f || e.z - f.z > 1.4) return d;   // never walk off an edge on purpose
  const o = {x: e.x, y: e.y, z: e.z}; const r0 = RAD; moveBody(o, nx - e.x, ny - e.y, e.d.h); e.x = o.x; e.y = o.y; return d;
}
const PROJ = [];
function throwLacquer(e) { const m = new T.Mesh(new T.SphereGeometry(.25, 10, 8), M.lacquer); scene.add(m);
  const tx = (e.target || [doll.x, doll.y])[0], ty = (e.target || [doll.x, doll.y])[1];
  PROJ.push({m, x: e.x, y: e.y, z: e.z + 1.8, tx, ty, tz: doll.z, t: 0, T: .9}); caption('[a wet slap of lacquer]', 1.2); }
function updateProj(dt) {
  for (let i = PROJ.length - 1; i >= 0; i--) { const p = PROJ[i]; p.t += dt; const k = p.t / p.T;
    const x = lerp(p.x, p.tx, k), y = lerp(p.y, p.ty, k), z = lerp(p.z, p.tz, k) + Math.sin(k * Math.PI) * 2; p.m.position.copy(v3(x, y, z));
    if (k >= 1) { if (Math.hypot(doll.x - p.tx, doll.y - p.ty) < 1.6 && Math.abs(doll.z - p.tz) < 2) { S.slow = 3; damage(4); caption('[lacquer: you are glued and slowed]', 2); } scene.remove(p.m); PROJ.splice(i, 1); } }
}
function lungeTarget(e) { // blind: she lunges at the loudest recent sound (a ringing pillar beats the doll)
  if (S.ringPillar && S.ringPillar.t < 2.5) { const b = S.ringPillar.b; return [(b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2]; }
  const dx = doll.x - e.x, dy = doll.y - e.y, d = Math.hypot(dx, dy) || 1, L2 = Math.min(6, d + 1); return [e.x + dx / d * L2, e.y + dy / d * L2];
}
function checkPillarHit(e) {
  for (const n of ['pillar0', 'pillar1', 'pillar2']) { const b = blockByName[n]; if (!b.active) continue;
    if (Math.hypot((b.x0 + b.x1) / 2 - e.x, (b.y0 + b.y1) / 2 - e.y) < 2.6) { b.active = false; b.mesh.visible = false; e.stun = 3; SFX.crack(); caption('[the pillar shatters: the Saint reels]', 2.5); S.ringPillar = null; return; } }
}
function saintPhase() {
  const s = ENEMIES.find(e => e.t === 'saint' && e.alive); if (!s) return;
  if (S.saintPhase === 1 && s.hp < 240) { S.saintPhase = 2; caption('[she tears her seam: mended dolls fall loose]', 3);
    if (!S.saintAdds) { S.saintAdds = true; spawnEnemy({t: 'mender', p: [57, 179, -88]}, {state: 'move', heard: 8, target: [doll.x, doll.y, doll.z]}); spawnEnemy({t: 'mender', p: [75, 193, -88]}, {state: 'move', heard: 8, target: [doll.x, doll.y, doll.z]}); } }
  if (S.saintPhase === 2) { S.ringT = (S.ringT || 0) + 1 / 60;
    if (S.ringT > 12 && !S.ring) { S.ring = {x: s.x, y: s.y, t: 0}; caption('[gold glows around her: lacquer is coming]', 1.5); }
    if (S.ring) { S.ring.t += 1 / 60; if (S.ring.t > 1.5 && Math.hypot(doll.x - S.ring.x, doll.y - S.ring.y) < 6) S.slow = Math.max(S.slow, .3); if (S.ring.t > 6.5) { S.ring = null; S.ringT = 0; } } }
}

// ------------------------------------------------------------ mechanisms, traps, bosses
function updateWorld(dt) {
  // VT01 platter
  const P = S.platter, onPl = onPiece('platter');
  if (P.mode === 'level' && onPl && doll.y > 47) P.mode = 'lowering';
  if (P.mode === 'lowering') { P.a = Math.min(PL_MAX, P.a + PL_MAX / 3 * dt); if (P.a >= PL_MAX) P.mode = 'down'; }
  if (P.mode === 'raising') { P.a = Math.max(0, P.a - PL_MAX / 4 * dt); if (P.a <= 0) P.mode = 'level'; }
  DYN.platter.rotation.x = -P.a;
  // R12 the Settle: groan, then 3 s of tilt every 14 s
  const c = S.time % 14; const was = S.bridgeWarn;
  S.bridgeWarn = c < 1.5; if (S.bridgeWarn && !was && Math.hypot(doll.x - 38, doll.y - 58) < 14) { SFX.groan(); caption('[the bridge groans; dust falls]', 1.6); }
  const tilt = c > 1.5 && c < 4.5 ? Math.sin((c - 1.5) / 3 * Math.PI) : 0; S.bridge = tilt * 10 * Math.PI / 180 * (Math.floor(S.time / 14) % 2 ? 1 : -1);
  DYN.bridge.rotation.x = S.bridge;
  // R15 drawbridge
  if (S.draw.mode === 'lowering') { S.draw.a = Math.max(0, S.draw.a - Math.PI / 2 / 3 * dt); if (S.draw.a <= 0) { S.draw.mode = 'down'; S.flags.drawbridge = true; } }
  DYN.draw.rotation.z = S.draw.a;
  // VT07 drawer slabs
  if (S.slabsGo && S.slabs < 12) S.slabs = Math.min(12, S.slabs + dt * 6);
  DYN.slabs.forEach(({m, p}) => { const e = clamp(S.slabs - p.k, 0, 1); m.position.x = lerp(112, 108, e); });
  // VT03 basket
  if (S.basketMoving) { const d = S.basket.to - S.basket.z, s = Math.sign(d) * 1.4 * dt; if (Math.abs(d) <= Math.abs(s)) { S.basket.z = S.basket.to; S.basketMoving = false; } else S.basket.z += s; }
  DYN.basket.position.copy(v3(78, 62, S.basket.z));
  // VT08 lift and the reveal
  if (S.lift.moving) { blockByName.gate_lift.active = true; S.lift.z = Math.min(0, S.lift.z + (S.liftSpeed || 2) * dt); if (onPiece('lift')) doll.z = S.lift.z;
    if (S.lift.z >= 0) { S.lift.moving = false; blockByName.gate_lift.active = false; openDoors(); } }
  DYN.lift.position.copy(v3(66, 199, S.lift.z));
  if (S.doorsT !== undefined) { S.doorsT += dt; const k = clamp(S.doorsT / 2.5, 0, 1); doorL.position.x = 65 - k * 2.2; doorR.position.x = 67 + k * 2.2;
    const day = clamp(S.doorsT / 3, 0, 1); scene.background.copy(DARK).lerp(new T.Color(0x9fc6e8), day); scene.fog.color.copy(DARK).lerp(new T.Color(0xc9dcea), day); scene.fog.density = lerp(.045, .0018, day);
    hemi.intensity = lerp(.62, 1.1, day); hemi.color.setHex(0xe8f0ff); sun.intensity = day * 1.3;
    if (S.doorsT > 6 && !S.ended) endDemo(); }
  // traps
  for (const t of L.traps) {
    if (t.t === 'deadfall' && t.state === 'falling') { t.tt += dt; if (t.tt > .8) { t.mesh.position.y = lerp(t.mesh.position.y, t.z + .1, .5);
      if (!t.hitDone) { t.hitDone = true; SFX.thud(); if (inRect(t.hit, doll) && Math.abs(doll.z - t.z) < 2) damage(40); for (const e of ENEMIES) if (e.alive && inRect(t.hit, e)) { e.hp -= 40; if (e.hp <= 0) killEnemy(e); } t.state = 'spent'; } } }
    if (t.t === 'press') { if (t.state === 'dropping') { t.tt += dt; if (t.tt > 1) { t.mesh.position.y = t.z + .6; if (!t.hitDone) { t.hitDone = true; SFX.thud(); if (inRect(t.hit, doll) && Math.abs(doll.z - t.z) < 2) damage(60);
          for (const e of ENEMIES) if (e.alive && inRect(t.hit, e)) { e.hp -= 60; if (e.hp <= 0) killEnemy(e); } } if (t.tt > 5) { t.state = 'rising'; } } }
      if (t.state === 'rising') { t.mesh.position.y = lerp(t.mesh.position.y, t.home, .05); t.tt += dt; if (t.tt > 6.5) { t.state = 'armed'; t.hitDone = false; t.mesh.position.y = t.home; } }
      if (t.state === 'armed') for (const e of ENEMIES) if (e.alive && inRect(t.plate, e)) { t.state = 'dropping'; t.tt = 0; } }
  }
  for (const z of L.zones) if (z.t === 'spikes' && z.state === 'falling') { z.tt += dt; if (z.tt > 1) { z.mesh.position.y = lerp(z.mesh.position.y, z.z + .5, .5);
    if (!z.hitDone) { z.hitDone = true; SFX.crack(); if (inRect(z.zone, doll)) damage(30); for (const e of ENEMIES) if (e.alive && inRect(z.zone, e)) { e.hp -= 30; if (e.hp <= 0) killEnemy(e); } } if (z.tt > 2) { z.mesh.visible = false; z.state = 'spent'; } } }
  // boss arenas: the veil closes behind the doll (Thread Veil)
  for (const p of PIECES) if (p.arena && doll.ground && doll.ground.p === p && !S.bossActive) {
    const flag = p.arena === 'twins' ? 'twins_dead' : 'saint_dead'; if (S.flags[flag]) continue;
    const veil = blockByName[p.arena === 'twins' ? 'veil_twins' : 'veil_saint']; if (p.arena === 'twins' && doll.x < 43.5) continue; if (p.arena === 'saint' && doll.y < 177.5) continue;
    veil.active = true; veil.mesh.visible = true; S.bossActive = p.arena; caption('[the thread veil knits shut behind you]', 2.5);
    for (const e of ENEMIES) if (e.alive && e.boss) { e.state = 'move'; e.heard = 8; e.target = [doll.x, doll.y, doll.z]; }
  }
  // the sled starts from its lever point, the basket from its chain
  if (S.ringPillar) S.ringPillar.t += dt;
  // items spin
  for (const it of L.items) if (it.mesh) it.mesh.rotation.y += dt;
  // nearest geode lights
  if ((S.lightT = (S.lightT || 0) - dt) < 0) { S.lightT = .4; const sorted = GEODES.slice().sort((a, b) => ((a.x - doll.x) ** 2 + (a.y - doll.y) ** 2 + (a.z - doll.z) ** 2 * 4) - ((b.x - doll.x) ** 2 + (b.y - doll.y) ** 2 + (b.z - doll.z) ** 2 * 4));
    glowLights.forEach((l, i) => { const g = sorted[i]; if (g) { l.position.copy(v3(g.x, g.y, g.z)); l.visible = true; } else l.visible = false; }); }
}
// doors and the outside world (built when the doors open)
const doorL = boxMesh(2.2, 3.5, .3, M.gold), doorR = boxMesh(2.2, 3.5, .3, M.gold);
doorL.position.copy(v3(65, 206, 1.75)); doorR.position.copy(v3(67, 206, 1.75)); scene.add(doorL, doorR); blockByName.doors.mesh.visible = false;
function openDoors() {
  S.doorsT = 0; blockByName.doors.active = false; caption('[the doors grind open: daylight]', 3);
  const world = new T.Group(); const green = new T.MeshStandardMaterial({color: 0x5f9a3a, roughness: 1}), moss = new T.MeshStandardMaterial({color: 0x3f6e2a, roughness: 1});
  const ground = new T.Mesh(new T.PlaneGeometry(3000, 3000), green); ground.rotation.x = -Math.PI / 2; ground.position.copy(v3(66, 900, -.05)); world.add(ground);
  for (let i = 0; i < 40; i++) { const h = new T.Mesh(new T.SphereGeometry(40 + rnd() * 90, 24, 12), rnd() > .5 ? green : moss); h.scale.y = .25 + rnd() * .2; h.position.copy(v3(-600 + rnd() * 1300, 300 + rnd() * 900, -10)); world.add(h); }
  const trunk = new T.MeshStandardMaterial({color: 0x5a3e28}), leaf = new T.MeshStandardMaterial({color: 0x2f5e24, roughness: 1});
  for (let i = 0; i < 260; i++) { const x = -300 + rnd() * 760, y = 240 + rnd() * 700; if (Math.abs(x - 66) < 30 && y < 300) continue; const t = new T.Group(); const s = 4 + rnd() * 8;
    const tr = new T.Mesh(new T.CylinderGeometry(.4 * s / 6, .6 * s / 6, s * .6, 6), trunk); tr.position.y = s * .3; t.add(tr); const cn = new T.Mesh(new T.ConeGeometry(s * .45, s * 1.4, 8), leaf); cn.position.y = s * 1.1; t.add(cn); t.position.copy(v3(x, y, 0)); world.add(t); }
  const crag = new T.MeshStandardMaterial({color: 0x8d8d86, roughness: .9}); for (let i = 0; i < 12; i++) { const c = new T.Mesh(new T.BoxGeometry(20 + rnd() * 40, 30 + rnd() * 80, 20 + rnd() * 30), crag); c.position.copy(v3(-500 + rnd() * 400, 500 + rnd() * 400, 15)); c.rotation.y = rnd() * 3; world.add(c); }
  const river = new T.Mesh(new T.PlaneGeometry(40, 1600), new T.MeshStandardMaterial({color: 0x6aa4c8, roughness: .15, metalness: .2})); river.rotation.x = -Math.PI / 2; river.rotation.z = .4; river.position.copy(v3(150, 800, .1)); world.add(river);
  const lip = new T.Mesh(new T.BoxGeometry(14, .5, 30), green); lip.position.copy(v3(66, 222, -.25)); world.add(lip);
  scene.add(world);
}
function endDemo() { S.ended = true; $('end').hidden = false; $('endstats').textContent = `Time ${Math.floor(S.time / 60)}:${String(Math.floor(S.time % 60)).padStart(2, '0')}  •  Deaths ${S.deaths}  •  Thimble charges ${S.maxFlask}`; if (document.pointerLockElement) document.exitPointerLock(); }

// items
for (const it of L.items) { const m = new T.Mesh(new T.OctahedronGeometry(.25), M.gold); m.position.copy(v3(it.p[0], it.p[1], it.p[2] + .6)); scene.add(m); it.mesh = m; }
// pin cushions and Old Kint
for (const [k, p] of Object.entries(L.checkpoints)) { const g = new T.Group(); const base = boxMesh(1, .5, 1, M.wood); base.position.y = .25; g.add(base);
  const c = new T.Mesh(new T.SphereGeometry(.55, 16, 10), new T.MeshStandardMaterial({color: 0xc04a5a, roughness: .8, emissive: 0x3a0a10})); c.scale.y = .6; c.position.y = .75; g.add(c);
  for (let i = 0; i < 7; i++) { const pin = new T.Mesh(new T.CylinderGeometry(.015, .015, .5, 4), M.gold); pin.position.set((rnd() - .5) * .6, 1, (rnd() - .5) * .6); pin.rotation.set(rnd() - .5, 0, rnd() - .5); g.add(pin); }
  g.position.copy(v3(...p)); scene.add(g); }
{ const k = L.npc.pos, g = new T.Group(); const felt = new T.MeshStandardMaterial({color: 0x8a8a92, roughness: 1});
  const b = new T.Mesh(new T.CylinderGeometry(.24, .3, .6, 10), felt); b.position.y = .3; g.add(b); const h = new T.Mesh(new T.SphereGeometry(.22, 12, 10), felt); h.position.y = .78; g.add(h);
  const plate = new T.Mesh(new T.CylinderGeometry(.35, .35, .04, 20), M.platterMat); plate.position.set(0, .55, -.35); g.add(plate); g.position.copy(v3(...k)); scene.add(g); DYN.kint = g; }

// ------------------------------------------------------------ camera (third person, kept inside the tunnel)
let camPos = v3(doll.x, doll.y - 4, doll.z + 2);
function ceilingAt(x, y, z) { const f = floorAt(x, y, z, .2); return f ? f.z + f.p.roof : null; }
function cameraBlocked(x, y, z) {
  const ws = WALLS.get(wk(Math.floor(x / CELL), Math.floor(y / CELL))); if (ws) for (const [lo, hi] of ws) if (z > lo - .1 && z < hi + .1) return true;
  const c = ceilingAt(x, y, z); if (c !== null && z > c - .25) return true; return false;
}
function updateCamera(dt) {
  const tx = doll.x, ty = doll.y, tz = doll.z + 1.15; const dist = S.doorsT !== undefined ? 3 : 4.3;
  const fx = -Math.sin(yaw), fy = Math.cos(yaw);
  let best = .6;
  for (let d = .6; d <= dist; d += .15) { const x = tx - fx * d * Math.cos(pitch), y = ty - fy * d * Math.cos(pitch), z = tz - d * Math.sin(pitch) + .35; if (cameraBlocked(x, y, z)) break; best = d; }
  const want = v3(tx - fx * best * Math.cos(pitch), ty - fy * best * Math.cos(pitch), tz - best * Math.sin(pitch) + .35);
  camPos.lerp(want, 1 - Math.exp(-dt * 14)); camera.position.copy(camPos); camera.lookAt(v3(tx, ty, tz));
}

// ------------------------------------------------------------ HUD
const hpEl = $('hp'), flaskEl = $('flask'), promptEl = $('prompt'), areaEl = $('area'), bossEl = $('boss'), bossName = $('bossname'), bossHp = $('bosshp');
let lastArea = '';
function updateHUD(dt) {
  hpEl.style.width = clamp(S.hp / S.maxHp, 0, 1) * 100 + '%'; flaskEl.textContent = `Thimble ${S.flask}/${S.maxFlask}`;
  const t = !doll.dead && !S.ended && interactTarget(); promptEl.hidden = !t; if (t) promptEl.textContent = 'E  ' + t.label;
  const a = doll.ground && doll.ground.p && doll.ground.p.area; if (a && a !== lastArea) { lastArea = a; areaEl.textContent = a; areaEl.classList.remove('show'); void areaEl.offsetWidth; areaEl.classList.add('show'); }
  if (S.bossActive) { const bs = ENEMIES.filter(e => e.alive && e.boss && TYPES[e.t].arena === S.bossActive); const hp = bs.reduce((s, e) => s + Math.max(0, e.hp), 0);
    const max = S.bossActive === 'twins' ? (S.twinsSplit ? 160 : 220) : 400; bossEl.hidden = false; bossName.textContent = S.bossActive === 'twins' ? 'The Gilded Twins' : 'The Saint of Seams'; bossHp.style.width = clamp(hp / max, 0, 1) * 100 + '%'; }
  else bossEl.hidden = true;
  if (capT > 0 && (capT -= dt) <= 0) capEl.hidden = true; if (toastT > 0 && (toastT -= dt) <= 0) toastEl.hidden = true;
  if (flashT > 0) { flashT -= dt; $('flash').style.opacity = flashT * 2; } else $('flash').style.opacity = 0;
  if (mapOn) drawMap();
}
const mapC = $('mapc'), mg = mapC.getContext('2d');
function drawMap() {
  const W = mapC.width, H = mapC.height, s = Math.min(W / 125, H / 215); mg.fillStyle = '#16121b'; mg.fillRect(0, 0, W, H);
  const X = x => 8 + x * s, Y = y => H - 8 - y * s;
  for (const p of PIECES) { if (p.mat === 'hole') continue; mg.fillStyle = p.mat === 'void' ? '#3a2d55' : p.st === 'S1L' ? 'rgba(80,140,150,.6)' : p.mat === 'pit' ? '#222' : p.mat === 'scree' ? '#8e8172' : p.mat === 'craze' ? '#d6b45a' : '#b9a58c';
    mg.fillRect(X(p.x0), Y(p.y1), (p.x1 - p.x0) * s, (p.y1 - p.y0) * s); }
  mg.fillStyle = '#c04a5a'; for (const p of Object.values(L.checkpoints)) { mg.beginPath(); mg.arc(X(p[0]), Y(p[1]), 4, 0, 7); mg.fill(); }
  mg.fillStyle = '#e04030'; for (const e of ENEMIES) if (e.alive) { mg.fillRect(X(e.x) - 1.5, Y(e.y) - 1.5, 3, 3); }
  mg.save(); mg.translate(X(doll.x), Y(doll.y)); mg.rotate(-doll.yaw); mg.fillStyle = '#4fa3ff'; mg.beginPath(); mg.moveTo(0, -7); mg.lineTo(5, 5); mg.lineTo(-5, 5); mg.fill(); mg.restore();
}

// ------------------------------------------------------------ main loop
let last = performance.now();
$('start').addEventListener('click', () => { started = true; $('intro').hidden = true; try { canvas.requestPointerLock(); } catch (e) {} AC = AC || (window.AudioContext ? new AudioContext() : null); caption('[you fall through the crazing]', 2.5); });
$('again').addEventListener('click', respawn);
resetEnemies();
function frame(now) {
  const dt = Math.min(.05, (now - last) / 1000); last = now;
  if (S.film) { requestAnimationFrame(frame); return; }   // film mode: the recorder steps and renders each frame itself
  if (started) { S.time += dt; updateDoll(dt); updateWorld(dt); updateEnemies(dt); updateProj(dt); }
  drawFrame(dt); requestAnimationFrame(frame);
}
function drawFrame(dt) {
  dollG.position.copy(v3(doll.x, doll.y, doll.z)); dollG.rotation.y = doll.yaw; dollG.visible = !doll.dead;
  dollG.sword.rotation.x = doll.act === 'light' ? -Math.sin(doll.actT / .38 * Math.PI) * 1.6 : doll.act === 'heavy' ? (doll.actT < .6 ? doll.actT / .6 * 1.2 : 1.2 - (doll.actT - .6) * 8) : 0;
  dollG.rotation.x = doll.act === 'roll' ? -doll.actT / .5 * Math.PI * 2 : 0; dollG.position.y += doll.act === 'roll' ? .3 : 0;
  updateCamera(dt); updateHUD(dt);
  renderer.render(scene, camera);
}
requestAnimationFrame(frame);

// debug and test hooks (used by the automated checks)
window.GAME = {S, doll, ENEMIES, floorAt, teleport(x, y, z) { doll.x = x; doll.y = y; doll.z = z; doll.vz = 0; doll.fallFrom = null; doll.ground = null; },
  start() { started = true; $('intro').hidden = true; }, setFlag(k, v) { S.flags[k] = v; }, lever, kill(t) { for (const e of ENEMIES) if (e.t === t && e.alive) killEnemy(e); },
  look(y, p) { yaw = y; pitch = p; }, keys, attack, interact, interactTarget, roll, blocks: blockByName, blocked: blockedAt, killOne: e => { if (e.alive) killEnemy(e); },
  step(n, dt = 1 / 30) { for (let i = 0; i < n; i++) { S.time += dt; updateDoll(dt); updateWorld(dt); updateEnemies(dt); updateProj(dt); } },
  // film mode: one fixed step, one render, one JPEG frame
  film(on) { S.film = on; document.body.classList.toggle('film', on); started = true; $('intro').hidden = true; },
  shoot(dt, q = .9) { S.time += dt; updateDoll(dt); updateWorld(dt); updateEnemies(dt); updateProj(dt); drawFrame(dt); return renderer.domElement.toDataURL('image/jpeg', q); },
  ready() { return GEODES.length; },
  // reference shots for image generation: no doll, enemies, NPC or items; brighter, a fixed camera
  refshot(o) {
    S.film = true; dollG.visible = false; DYN.kint.visible = false; for (const e of ENEMIES) e.mesh.visible = false; for (const it of L.items) it.mesh.visible = false;
    if (o.state) o.state(GAME);
    doll.x = o.cam[0]; doll.y = o.cam[1]; doll.z = o.cam[2] - 1; S.lightT = 0; updateWorld(0);
    if (S.doorsT === undefined) { hemi.intensity = o.hemi || 1.45; scene.fog.density = o.fog ?? .014; }
    camera.fov = o.fov || 64; camera.updateProjectionMatrix(); camera.position.copy(v3(...o.cam)); camera.lookAt(v3(...o.at));
    renderer.render(scene, camera); return renderer.domElement.toDataURL('image/jpeg', .92);
  },
  openDoors() { S.lift.z = 0; openDoors(); S.doorsT = 9; }, PIECES, byName};
})();
