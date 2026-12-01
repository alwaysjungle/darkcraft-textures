// Render the clean grey-box reference for every plate: node refshots.js <harness.html> <shots.json> <outdir>
const { chromium } = require('playwright'); const fs = require('fs');
(async () => {
  const [harness, shotsF, out] = process.argv.slice(2); const shots = JSON.parse(fs.readFileSync(shotsF)); fs.mkdirSync(out, {recursive: true});
  const b = await chromium.launch({args: ['--use-gl=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist']});
  const p = await b.newPage({viewport: {width: 1280, height: 720}}); const errs = []; p.on('pageerror', e => errs.push(e.message));
  for (const s of shots) {
    await p.goto('file://' + harness); await p.waitForTimeout(1800);
    const url = await p.evaluate(s => { const st = s.state ? new Function('G', s.state) : null; GAME.refshot({cam: s.cam, at: s.at, fov: s.fov, state: st}); return GAME.refshot({cam: s.cam, at: s.at, fov: s.fov}); }, s);
    fs.writeFileSync(`${out}/${String(s.id).padStart(2, '0')}.jpg`, Buffer.from(url.split(',')[1], 'base64')); console.log('shot', s.id);
  }
  console.log('errors', JSON.stringify(errs.slice(0, 5))); await b.close();
})();
