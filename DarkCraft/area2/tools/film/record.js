// Record the autopilot playthrough frame by frame (fixed 1/24 s steps), then the caller encodes with ffmpeg.
//   node record.js <harness.html> <outdir> [maxFrames]
const { chromium } = require('playwright'); const fs = require('fs'); const path = require('path'); const { spawn } = require('child_process');
(async () => {
  const [harness, out, maxF] = [process.argv[2], process.argv[3], +(process.argv[4] || 9000)];
  fs.mkdirSync(path.join(out, 'frames'), {recursive: true});
  const b = await chromium.launch({args: ['--use-gl=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist']});
  const p = await b.newPage({viewport: {width: 1280, height: 720}, deviceScaleFactor: 1});
  const errs = []; p.on('pageerror', e => errs.push(e.message));
  await p.goto('file://' + harness); await p.waitForTimeout(2500);
  await p.addScriptTag({path: path.join(__dirname, 'bot.js')});
  await p.evaluate(() => { GAME.film(true); GAME.S.filmDmg = 2.5; });
  // frames stream straight into ffmpeg (Matroska survives an interrupted run); every 48th frame is also kept as a still
  const ff = spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', '24', '-c:v', 'mjpeg', '-i', '-', '-c:v', 'libx264', '-preset', 'medium', '-crf', '18', '-pix_fmt', 'yuv420p', path.join(out, 'playthrough.mkv')]);
  ff.stderr.on('data', x => process.stdout.write('ffmpeg: ' + x));
  const t0 = Date.now(); let f = 0;
  for (; f < maxF; f++) {
    const url = await p.evaluate(() => BOT.tick()); if (!url) break;
    const buf = Buffer.from(url.split(',')[1], 'base64');
    if (!ff.stdin.write(buf)) await new Promise(r => ff.stdin.once('drain', r));
    if (f % 48 === 0) fs.writeFileSync(path.join(out, 'frames', `f${String(f).padStart(5, '0')}.jpg`), buf);
    if (f % 240 === 0) { const s = await p.evaluate(() => BOT.status()); console.log(`frame ${f} (${(f / 24).toFixed(0)} s of video) ${((Date.now() - t0) / 1000).toFixed(0)} s elapsed`, JSON.stringify(s)); }
  }
  console.log('DONE frames', f, 'errors', JSON.stringify(errs.slice(0, 5)), 'log', JSON.stringify(await p.evaluate(() => BOT.log)));
  await b.close(); ff.stdin.end(); await new Promise(r => ff.on('close', r)); console.log('ENCODED', path.join(out, 'playthrough.mkv'));
})();
