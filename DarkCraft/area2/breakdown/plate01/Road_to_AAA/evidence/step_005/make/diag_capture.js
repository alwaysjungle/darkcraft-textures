// Step 5 diagnosis: the same close-up views rendered with the kit pieces' shading changed one way at a time (P01-* pieces only, not the dressing):
//   base      as exported
//   nomap     normal map off
//   noshadow  the pieces receive no shadows
//   tangent   per-vertex tangents (BufferGeometry.computeTangents), so the normal map uses an interpolated frame, not per-triangle derivatives
//   smooth    vertex normals rebuilt: area-weighted face normals summed over every vertex at the same position (no splits at UV seams)
//   smoothK   as smooth, then K passes of averaging each position's normal with its edge neighbours'
// combine with '+'. env: S (three.js r128 package folder), PORT (http server on Map_Pieces/), OUT, VIEWS (JSON [{id,pos,at}]), VARIANTS (comma list)
const { chromium } = require('playwright'); const path = require('path'); const fs = require('fs');
const S = process.env.S, OUT = process.env.OUT, PORT = process.env.PORT || 8771; const VIEWS = JSON.parse(fs.readFileSync(process.env.VIEWS));
const VARIANTS = (process.env.VARIANTS || 'base').split(',');
const LOCAL = {'three.min.js': S + '/cdn/pkg/package/build/three.min.js', 'GLTFLoader.js': S + '/cdn/pkg/package/examples/js/loaders/GLTFLoader.js', 'OrbitControls.js': S + '/cdn/pkg/package/examples/js/controls/OrbitControls.js', 'PointerLockControls.js': S + '/cdn/pkg/package/examples/js/controls/PointerLockControls.js'};
(async () => {
  fs.mkdirSync(OUT, { recursive: true }); const t0 = Date.now();
  const b = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const page = await (await b.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage(); const errs = [];
  page.on('pageerror', e => errs.push(e.message)); page.on('console', m => { if (m.type() === 'error') errs.push(m.text()); else if (m.text().startsWith('[diag]')) console.log(m.text()); });
  await page.route(/cdnjs\.cloudflare\.com|cdn\.jsdelivr\.net/, r => { const f = LOCAL[path.basename(new URL(r.request().url()).pathname)]; return f ? r.fulfill({ path: f, contentType: 'application/javascript' }) : r.abort(); });
  await page.route(/fonts\.(googleapis|gstatic)\.com/, r => r.abort());
  await page.route(/index\.html$/, async r => { const resp = await r.fetch(); let body = await resp.text(); const b0 = body;
    body = body.replace('window.shardFall = {camera,', 'window.shardFall = {groups, scene, renderer, camera,'); if (body === b0) errs.push('shardFall line not found'); r.fulfill({ response: resp, body }); });
  await page.goto(`http://127.0.0.1:${PORT}/kit/viewer/index.html`);
  await page.waitForFunction(() => document.getElementById('load').hidden, null, { timeout: 600000 });
  console.log('loaded in', ((Date.now() - t0) / 1000).toFixed(0), 's');
  await page.addStyleTag({ content: 'header,footer{display:none!important} body{display:block!important} #stage{position:fixed!important;inset:0!important} #mini,#where{display:none!important}' });
  console.log(await page.evaluate(() => {
    const SF = window.shardFall; window.__base = [];
    for (const [name, g] of Object.entries(SF.groups)) { if (!/^P01-/.test(name) || name === 'P01-DRESSING') continue;
      g.traverse(o => { if (!o.isMesh) return; const geo = o.geometry, m = o.material;
        __base.push({name, o, map: m.map, color: m.color.clone(), normal: geo.attributes.normal.array.slice(), normalMap: m.normalMap, ns: m.normalScale.clone(), recv: o.receiveShadow, gid: null, nbr: null}); }); }
    function weld(B) { if (B.gid) return; const P = B.o.geometry.attributes.position.array, n = P.length / 3, key = new Map(), gid = new Int32Array(n); let k = 0;
      for (let i = 0; i < n; i++) { const s = P[3 * i] + ',' + P[3 * i + 1] + ',' + P[3 * i + 2]; let g = key.get(s); if (g === undefined) { g = k++; key.set(s, g); } gid[i] = g; }
      const idx = B.o.geometry.index.array, adj = Array.from({length: k}, () => new Set());
      for (let t = 0; t < idx.length; t += 3) { const a = gid[idx[t]], b = gid[idx[t + 1]], c = gid[idx[t + 2]]; adj[a].add(b).add(c); adj[b].add(a).add(c); adj[c].add(a).add(b); }
      B.gid = gid; B.k = k; B.nbr = adj.map(s => Int32Array.from(s)); }
    function smooth(B, passes) { weld(B); const geo = B.o.geometry, P = geo.attributes.position.array, idx = geo.index.array, gid = B.gid, k = B.k; let acc = new Float64Array(3 * k);
      for (let t = 0; t < idx.length; t += 3) { const a = idx[t], b = idx[t + 1], c = idx[t + 2];
        const e1x = P[3*b] - P[3*a], e1y = P[3*b+1] - P[3*a+1], e1z = P[3*b+2] - P[3*a+2], e2x = P[3*c] - P[3*a], e2y = P[3*c+1] - P[3*a+1], e2z = P[3*c+2] - P[3*a+2];
        let nx = e1y * e2z - e1z * e2y, ny = e1z * e2x - e1x * e2z, nz = e1x * e2y - e1y * e2x; const nl = Math.hypot(nx, ny, nz) || 1; nx /= nl; ny /= nl; nz /= nl;
        const Q = [[P[3*a], P[3*a+1], P[3*a+2]], [P[3*b], P[3*b+1], P[3*b+2]], [P[3*c], P[3*c+1], P[3*c+2]]], ids = [a, b, c];
        for (let q = 0; q < 3; q++) { const o = Q[q], u = Q[(q + 1) % 3], w = Q[(q + 2) % 3]; const ux = u[0] - o[0], uy = u[1] - o[1], uz = u[2] - o[2], wx = w[0] - o[0], wy = w[1] - o[1], wz = w[2] - o[2];
          const cr = Math.hypot(uy * wz - uz * wy, uz * wx - ux * wz, ux * wy - uy * wx), dt = ux * wx + uy * wy + uz * wz, ang = Math.atan2(cr, dt); const g = gid[ids[q]];
          acc[3*g] += nx * ang; acc[3*g+1] += ny * ang; acc[3*g+2] += nz * ang; } }
      const norm = A => { for (let g = 0; g < k; g++) { const l = Math.hypot(A[3*g], A[3*g+1], A[3*g+2]) || 1; A[3*g] /= l; A[3*g+1] /= l; A[3*g+2] /= l; } }; norm(acc);
      for (let p = 0; p < passes; p++) { const nx = new Float64Array(3 * k);
        for (let g = 0; g < k; g++) { let x = acc[3*g], y = acc[3*g+1], z = acc[3*g+2]; for (const h of B.nbr[g]) { x += acc[3*h]; y += acc[3*h+1]; z += acc[3*h+2]; } nx[3*g] = x; nx[3*g+1] = y; nx[3*g+2] = z; }
        norm(nx); acc = nx; }
      const N = geo.attributes.normal.array; for (let i = 0; i < N.length / 3; i++) { const g = gid[i]; N[3*i] = acc[3*g]; N[3*i+1] = acc[3*g+1]; N[3*i+2] = acc[3*g+2]; }
      geo.attributes.normal.needsUpdate = true; }

    function taubin(B, passes) { weld(B); const geo = B.o.geometry, P = geo.attributes.position.array, idx = geo.index.array, gid = B.gid, k = B.k;
      let X = new Float64Array(3 * k); for (let i = 0; i < P.length / 3; i++) { const g = gid[i]; X[3*g] = P[3*i]; X[3*g+1] = P[3*i+1]; X[3*g+2] = P[3*i+2]; }
      const step = f => { const Y = new Float64Array(3 * k); for (let g = 0; g < k; g++) { const nb = B.nbr[g]; let x = 0, y = 0, z = 0; for (const h of nb) { x += X[3*h]; y += X[3*h+1]; z += X[3*h+2]; } const m = nb.length || 1;
          Y[3*g] = X[3*g] + f * (x / m - X[3*g]); Y[3*g+1] = X[3*g+1] + f * (y / m - X[3*g+1]); Y[3*g+2] = X[3*g+2] + f * (z / m - X[3*g+2]); } X = Y; };
      for (let p = 0; p < passes; p++) { step(0.5); step(-0.53); }
      const acc = new Float64Array(3 * k);
      for (let t = 0; t < idx.length; t += 3) { const a = gid[idx[t]], b = gid[idx[t + 1]], c = gid[idx[t + 2]];
        const e1x = X[3*b] - X[3*a], e1y = X[3*b+1] - X[3*a+1], e1z = X[3*b+2] - X[3*a+2], e2x = X[3*c] - X[3*a], e2y = X[3*c+1] - X[3*a+1], e2z = X[3*c+2] - X[3*a+2];
        const nx = e1y * e2z - e1z * e2y, ny = e1z * e2x - e1x * e2z, nz = e1x * e2y - e1y * e2x;
        for (const g of [a, b, c]) { acc[3*g] += nx; acc[3*g+1] += ny; acc[3*g+2] += nz; } }
      const N = geo.attributes.normal.array; for (let i = 0; i < N.length / 3; i++) { const g = gid[i]; const l = Math.hypot(acc[3*g], acc[3*g+1], acc[3*g+2]) || 1; N[3*i] = acc[3*g] / l; N[3*i+1] = acc[3*g+1] / l; N[3*i+2] = acc[3*g+2] / l; }
      geo.attributes.normal.needsUpdate = true; }
    window.__variant = v => { const parts = v.split('+');
      for (const B of __base) { const o = B.o, geo = o.geometry, m = o.material;
        geo.attributes.normal.array.set(B.normal); geo.attributes.normal.needsUpdate = true; if (geo.attributes.tangent) geo.deleteAttribute('tangent');
        m.map = B.map; m.color.copy(B.color); m.normalMap = B.normalMap; m.normalScale.copy(B.ns); m.vertexTangents = false; o.receiveShadow = B.recv;
        for (const p of parts) { if (p === 'nomap') m.normalMap = null; if (p === 'noshadow') o.receiveShadow = false; if (p === 'clay') { m.map = null; m.color.setRGB(0.55, 0.55, 0.55); }
          const s = /^smooth(\d*)$/.exec(p); if (s) smooth(B, +(s[1] || 0)); const t = /^taubin(\d+)$/.exec(p); if (t) taubin(B, +t[1]); }
        if (parts.includes('tangent')) { geo.computeTangents(); m.vertexTangents = true; m.normalScale.y = -B.ns.y; }
        m.needsUpdate = true; }
      const cam = window.shardFall.camera; if (!window.__rake) { const L = new THREE.DirectionalLight(0xffffff, 2.2); L.position.set(-3, 2.5, 0); const T = new THREE.Object3D(); T.position.set(0, 0, -6); cam.add(L); cam.add(T); L.target = T; window.shardFall.scene.add(cam); window.__rake = L; }
      window.__rake.visible = parts.includes('clay'); return v; };
    return 'pieces: ' + __base.map(B => B.name).join(' ');
  }));
  for (const v of VARIANTS) {
    const t1 = Date.now(); await page.evaluate(v => window.__variant(v), v);
    for (const s of VIEWS) { await page.evaluate(([p, a]) => window.shardFall.look(p, a), [s.pos, s.at]); await page.waitForTimeout(700);
      await page.screenshot({ path: path.join(OUT, `${s.id}__${v.replace(/\+/g, '-')}.png`) }); }
    console.log(v, ((Date.now() - t1) / 1000).toFixed(0), 's');
  }
  console.log('done in', ((Date.now() - t0) / 1000).toFixed(0), 's; errors', errs.length ? errs : 'none'); await b.close();
})();
