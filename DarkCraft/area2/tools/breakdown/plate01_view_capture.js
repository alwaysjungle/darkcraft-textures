// Plate 01: viewer screenshots of the kit (the repository viewer, Map_Pieces/kit/viewer/index.html, in LOCAL mode) into OUT:
// every audit view in SHOTS (JPEG q92; window.shardFall.look(pos, at)) and the four preset views V_plate, V_in, V_out and
// V_aerial (PNG; window.shardFall.setView). 1280 x 720, Chromium with SwiftShader WebGL, header and footer hidden.
// With MAGENTA=1 the empty background is magenta (0xff00ff) and every shot is PNG: the gap test's input. With KIT_ONLY=1 as well,
// the frame shows only the kit's GLBs: the viewer's own sky meshes (the sky card above the hole, the light-shaft cones) and the
// mini-map are hidden, so every pixel the GLBs do not cover is magenta. (With them shown, the card can stand in for empty background
// seen through a gap, and the mini-map covers x 1040-1279, y 360-719 of the frame; road step 4.)
// With CLAY=1 every lit mesh is drawn plain grey (its colour map off, its normal and roughness maps kept) under one more light, a
// directional light that travels with the camera from its upper left, and the mini-map is hidden: a shading check that shows
// facets and seam lines the dark colour maps hide (road step 5). Shots are PNG.
//   env: S      a folder holding three.js r128 unpacked as cdn/pkg/package/{build,examples} (the viewer's CDN scripts are served from it)
//        PORT   a local http server whose root is Map_Pieces/ (python3 -m http.server PORT --bind 127.0.0.1 --directory .../Map_Pieces)
//        OUT    output folder; SHOTS the audit shots.json (Road_to_AAA/audit/shots.json)
//        ONLY   comma-separated view ids (optional); SKIP_AUDIT=1 for the four preset views only
//   S=... PORT=8767 OUT=/tmp/views SHOTS=.../audit/shots.json python3 DarkCraft/area2/tools/memcap.py 9000 -- node plate01_view_capture.js
// Captures are repeatable: the same kit captured twice gives identical pixels (road step 3 checked this).
const { chromium } = require('playwright'); const path = require('path'); const fs = require('fs');
const S = process.env.S, OUT = process.env.OUT, MAG = process.env.MAGENTA === '1', KIT_ONLY = process.env.KIT_ONLY === '1', CLAY = process.env.CLAY === '1', PORT = process.env.PORT || 8767;
const ONLY = (process.env.ONLY || '').split(',').filter(Boolean);
let shots = process.env.SKIP_AUDIT === '1' ? [] : JSON.parse(fs.readFileSync(process.env.SHOTS));
if (ONLY.length) shots = shots.filter(s => ONLY.includes(s.id));
const LOCAL = {'three.min.js': S + '/cdn/pkg/package/build/three.min.js', 'GLTFLoader.js': S + '/cdn/pkg/package/examples/js/loaders/GLTFLoader.js', 'OrbitControls.js': S + '/cdn/pkg/package/examples/js/controls/OrbitControls.js', 'PointerLockControls.js': S + '/cdn/pkg/package/examples/js/controls/PointerLockControls.js'};
(async () => {
  fs.mkdirSync(OUT, { recursive: true }); const t0 = Date.now();
  const b = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const page = await (await b.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage(); const errs = [];
  page.on('pageerror', e => errs.push(e.message)); page.on('console', m => { if (m.type() === 'error') errs.push(m.text()); });
  page.on('requestfailed', r => { if (!/fonts\.(googleapis|gstatic)\.com/.test(r.url())) errs.push('request failed: ' + r.url()); });
  await page.route(/cdnjs\.cloudflare\.com|cdn\.jsdelivr\.net/, r => { const f = LOCAL[path.basename(new URL(r.request().url()).pathname)]; return f ? r.fulfill({ path: f, contentType: 'application/javascript' }) : r.abort(); });
  await page.route(/fonts\.(googleapis|gstatic)\.com/, r => r.abort());
  if (MAG || KIT_ONLY || CLAY) await page.route(/index\.html$/, async r => {
    const resp = await r.fetch(); let body = await resp.text();
    if (MAG) { const n0 = body.length; body = body.replace('scene.background = new THREE.Color(0x0d0b0a)', 'scene.background = new THREE.Color(0xff00ff)'); if (body.length === n0 && !body.includes('0xff00ff')) errs.push('magenta: background line not found'); }
    const expose = [KIT_ONLY && 'sky', CLAY && 'scene'].filter(Boolean);
    if (expose.length) { const b0 = body; body = body.replace('window.shardFall = {camera,', `window.shardFall = {${expose.join(', ')}, camera,`); if (body === b0) errs.push('kit only / clay: shardFall line not found'); }
    r.fulfill({ response: resp, body }); });
  await page.goto(`http://127.0.0.1:${PORT}/kit/viewer/index.html`);
  await page.waitForFunction(() => document.getElementById('load').hidden, null, { timeout: 600000 });
  console.log('loaded in', ((Date.now() - t0) / 1000).toFixed(0), 's');
  await page.addStyleTag({ content: 'header,footer{display:none!important} body{display:block!important} #stage{position:fixed!important;inset:0!important}' });
  if (KIT_ONLY) { await page.addStyleTag({ content: '#mini{display:none!important}' }); console.log('kit only: sky meshes hidden:', await page.evaluate(() => { let n = 0; window.shardFall.sky.forEach(s => { if (s.isMesh) { s.visible = false; n++; } }); return n; }), '; mini-map hidden'); }
  if (CLAY) { await page.addStyleTag({ content: '#mini{display:none!important}' }); console.log('clay:', await page.evaluate(() => {
    const SF = window.shardFall; let n = 0;
    SF.scene.traverse(o => { if (!o.isMesh) return; for (const m of [].concat(o.material)) { if (!m || m.isShaderMaterial || m.isMeshBasicMaterial || !m.color || m.toneMapped === false) continue;
      m.map = null; m.color.setRGB(0.5, 0.5, 0.5); m.needsUpdate = true; n++; } });
    const L = new THREE.DirectionalLight(0xffffff, 1.4), T = new THREE.Object3D(); L.position.set(-4, 2.5, 0); T.position.set(0, 0, -6); SF.camera.add(L, T); L.target = T; SF.scene.add(SF.camera);
    return n + ' materials grey, a raking light on the camera'; })); }
  await page.waitForTimeout(1500);
  const snap = async (id, png) => { await page.waitForTimeout(500); const P = MAG || CLAY || png; const p = path.join(OUT, id + (P ? '.png' : '.jpg')); await page.screenshot({ path: p, type: P ? 'png' : 'jpeg', ...(P ? {} : { quality: 92 }) }); };
  for (const s of shots) { await page.evaluate(([p, a]) => window.shardFall.look(p, a), [s.pos, s.at]); await snap(s.id, false); }
  if (!ONLY.length || ONLY.includes('V_plate')) {
    await page.evaluate(() => window.shardFall.setView('plate')); await snap('V_plate', true);
    await page.evaluate(() => window.shardFall.setView('in')); await snap('V_in', true);
    await page.evaluate(() => window.shardFall.setView('out')); await snap('V_out', true);
    await page.evaluate(() => window.shardFall.setView('aerial')); await snap('V_aerial', true);
  }
  console.log('shots', shots.length, 'in', ((Date.now() - t0) / 1000).toFixed(0), 's; errors', errs.length ? errs : 'none'); await b.close();
})();
