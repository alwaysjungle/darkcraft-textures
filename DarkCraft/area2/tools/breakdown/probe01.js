// Method 14 probes for Plate 01 in the playable blockout: node probe01.js <harness.html> <shapes.json> <out.json>
const { chromium } = require('playwright'); const fs = require('fs');
(async () => {
  const [harness, shapesF, outF] = process.argv.slice(2); const sh = JSON.parse(fs.readFileSync(shapesF))['Shard Fall'];
  const b = await chromium.launch({args: ['--use-gl=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist']});
  const p = await b.newPage({viewport: {width: 640, height: 360}}); const errs = []; p.on('pageerror', e => errs.push(e.message));
  await p.goto('file://' + harness); await p.waitForTimeout(1500);
  const res = await p.evaluate(sh => {
    const G = window.GAME, out = {route: [], cells: {inside: 0, floor: 0, headroom_ok: 0, low: []}};
    const route = [[12, 12], [16, 12], [20, 12], [31.5, 12]]; const N = 300; let L = 0; const seg = [];
    for (let i = 1; i < route.length; i++) { const d = Math.hypot(route[i][0] - route[i - 1][0], route[i][1] - route[i - 1][1]); seg.push(d); L += d; }
    let z = -58.8, fails = 0, maxStep = 0;
    for (let k = 0; k < N; k++) {
      let t = L * k / (N - 1), i = 0; while (i < seg.length - 1 && t > seg[i]) { t -= seg[i]; i++; }
      const a = route[i], c = route[i + 1], f = t / seg[i], x = a[0] + (c[0] - a[0]) * f, y = a[1] + (c[1] - a[1]) * f;
      const fl = G.floorAt(x, y, z + 0.65, .2); const zn = fl ? fl.z : null; const head = fl ? fl.p.roof : null;
      const step = zn === null ? null : Math.abs(zn - z); if (step !== null) maxStep = Math.max(maxStep, step);
      const ok = zn !== null && step <= 0.6 && head >= 1.6; if (!ok) fails++;
      out.route.push({x: +x.toFixed(2), y: +y.toFixed(2), floor: zn, headroom: head, ok}); if (zn !== null) z = zn;
    }
    out.route_summary = {samples: N, passed: N - fails, max_step: +maxStep.toFixed(2)};
    const P = sh.outline, inside = (x, y) => { let c = false; for (let i = 0, j = P.length - 1; i < P.length; j = i++) { const [xi, yi] = P[i], [xj, yj] = P[j]; if ((yi > y) !== (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi) c = !c; } return c; };
    for (let x = 1.25; x < 23; x += .5) for (let y = 1.25; y < 23; y += .5) if (inside(x, y)) { out.cells.inside++;
      const fl = G.floorAt(x, y, -57.5, .2); if (fl) { out.cells.floor++; if (fl.p.roof >= 1.6) out.cells.headroom_ok++; else out.cells.low.push([x, y, fl.p.roof]); } }
    G.start(); G.step(150, 1 / 30); out.spawn = {after_s: 5, z: +G.doll.z.toFixed(2), dead: !!G.doll.dead, hp: G.S.hp};
    return out; }, sh);
  res.errors = errs.slice(0, 5); fs.writeFileSync(outF, JSON.stringify(res, null, 1));
  console.log(JSON.stringify({route: res.route_summary, cells: {inside: res.cells.inside, floor: res.cells.floor, headroom_ok: res.cells.headroom_ok}, spawn: res.spawn, errors: res.errors}));
  await b.close();
})();
