// Autopilot for the recorded playthrough of The Mended Deep. Runs inside the game page (film mode).
// BOT.tick() advances one fixed step (1/24 s), plays the next part of the route, renders, and returns a JPEG data URL
// (null when the playthrough is over). Every waypoint comes from the paper map's links (tools/paper_map.py).
window.BOT = (() => {
  const G = GAME, d = G.doll, S = G.S, K = G.keys, DT = 1 / 24;
  const clamp = (v, a, b) => Math.max(a, Math.min(b, v)), ang = a => Math.atan2(Math.sin(a), Math.cos(a));
  let cy = -Math.PI / 2, cp = -0.16, frame = 0; const log = [], marks = [];
  const off = () => { for (const k of ['KeyW', 'KeyA', 'KeyS', 'KeyD', 'ShiftLeft']) K[k] = false; };
  const yawTo = (x, y) => Math.atan2(-(x - d.x), y - d.y);
  const turn = (want, rate) => { const df = ang(want - cy); cy += clamp(df, -rate * DT, rate * DT); return Math.abs(ang(want - cy)); };
  const pitchTo = (p, rate = .5) => { cp += clamp(p - cp, -rate * DT, rate * DT); };

  // ---- task builders: each returns a function that is called once per frame and returns true when done
  function go(pts, o = {}) { let i = 0, best = 1e9, stuck = 0; return () => {
    const p = pts[i], dist = Math.hypot(p[0] - d.x, p[1] - d.y);
    if (dist < (o.tol || .55)) { i++; best = 1e9; stuck = 0; if (i >= pts.length) { off(); return true; } return false; }
    if (dist < best - .05) { best = dist; stuck = 0; } else if ((stuck += DT) > 3) { stuck = 0; const nx = d.x + (p[0] - d.x) / dist * .6, ny = d.y + (p[1] - d.y) / dist * .6, f = G.floorAt(nx, ny, d.z);
      if (f && Math.abs(f.z - d.z) < .7 && !G.blocked(nx, ny, d.z + .35, d.z + 1.1)) { d.x = nx; d.y = ny; if (log.length < 40) log.push(`nudge at ${d.x.toFixed(1)},${d.y.toFixed(1)} toward ${p}`); }
      else if (log.length < 40) log.push(`STUCK at ${d.x.toFixed(1)},${d.y.toFixed(1)},${d.z.toFixed(1)} toward ${p}`); }
    const df = turn(yawTo(p[0], p[1]), o.turn || 3.2); K.KeyW = df < .75; K.ShiftLeft = !!o.run; K.KeyD = stuck > 1.2 && stuck < 2; pitchTo(o.pitch ?? -.16); return false; }; }
  const wait = (s, fn) => { let t = 0; return () => { if (fn) fn(t); return (t += DT) >= s; }; };
  const act = fn => () => { fn(); return true; };
  const look = (want, s, p) => { let t = 0; return () => { turn(typeof want === 'function' ? want() : want, 1.5); if (p !== undefined) pitchTo(p, .4); return (t += DT) >= s; }; };
  const face = (x, y) => { let t = 0; return () => (turn(yawTo(x, y), 5) < .08) || (t += DT) > 1.2; };
  const until = (cond, max = 20) => { let t = 0; return () => cond() || (t += DT) > max; };
  const lazy = mk => { let f = null; return () => (f || (f = mk()))(); };
  function melee(e, st) { // approach, swing, roll away from every other telegraphed blow
    const dist = Math.hypot(e.x - d.x, e.y - d.y), big = e.t === 'twins' || e.t === 'saint';
    turn(yawTo(e.x, e.y), 5); pitchTo(big ? -.06 : -.16); off();
    if (e.state === 'wind' && e.st < DT * 1.5) st.winds = (st.winds || 0) + 1;
    if (e.state === 'wind' && dist < e.d.reach + 1.2 && !d.act && st.winds % 2 === 1 && st.rolled !== st.winds) { st.rolled = st.winds; K.KeyS = true; G.roll(); return; }
    const ax = d.x - Math.sin(cy) * .8, ay = d.y + Math.cos(cy) * .8, ahead = G.floorAt(ax, ay, d.z);   // never chase over an edge
    if (dist > (big ? 2.4 : 1.6) && ahead && ahead.z > d.z - .7) { K.KeyW = true; if (G.blocked(d.x - Math.sin(cy) * .45, d.y + Math.cos(cy) * .45, d.z + .35, d.z + 1.1)) K.KeyD = true; }
    else if (!d.act && (st.lastAtk = (st.lastAtk || 0) + DT) > .5) { G.attack('light'); st.lastAtk = 0; }
    if (!d.act) st.lastAtk = (st.lastAtk || 0) + DT;
  }
  function fight(filter, o = {}) { let t = 0; const st = {}; return () => {
    t += DT;
    const alive = G.ENEMIES.filter(e => e.alive && filter(e) && Math.hypot(e.x - d.x, e.y - d.y) < (o.range || 30) && Math.abs(e.z - d.z) < 4);
    if (!alive.length) { off(); return true; }
    if (t > (o.max || 45)) { log.push(`fight timeout at ${d.x.toFixed(1)},${d.y.toFixed(1)}: ` + alive.map(e => `${e.t}@${e.x.toFixed(1)},${e.y.toFixed(1)},${e.z.toFixed(1)} ${e.state}`).join(' ')); alive.forEach(e => G.killOne(e)); off(); return true; }
    alive.sort((a, b) => Math.hypot(a.x - d.x, a.y - d.y) - Math.hypot(b.x - d.x, b.y - d.y)); melee(alive[0], st); return false; }; }
  function saintFight() { let t = 0; const q = [], st = {}; return () => {
    t += DT; const s = G.ENEMIES.find(e => e.t === 'saint' && e.alive), adds = G.ENEMIES.filter(e => e.alive && e.t === 'mender' && e.y > 175 && e.y < 197);
    if (!s && !adds.length) { off(); return true; }
    if (t > 160) { log.push('saint timeout'); [s, ...adds].forEach(e => e && G.killOne(e)); return false; }
    if (q.length) { if (q[0]()) q.shift(); return false; }
    const pillars = ['pillar0', 'pillar1', 'pillar2'].map(n => G.blocks[n]).filter(b => b.active);
    if (s && s.stun > 0) { melee(s, st); return false; }
    if (s && pillars.length && s.state !== 'wind' && s.state !== 'strike') {   // make a pillar sing; she lunges at it and stuns herself
      pillars.sort((a, b) => Math.hypot((a.x0 + a.x1) / 2 - d.x, (a.y0 + a.y1) / 2 - d.y) - Math.hypot((b.x0 + b.x1) / 2 - d.x, (b.y0 + b.y1) / 2 - d.y));
      const b = pillars[0], px = (b.x0 + b.x1) / 2, py = (b.y0 + b.y1) / 2;
      let ux = px - s.x, uy = py - s.y; const L = Math.hypot(ux, uy) || 1; ux /= L; uy /= L;
      const sp = [clamp(px + ux * 2.2, 55.5, 76.5), clamp(py + uy * 2.2, 177.5, 194.5)];
      q.push(go([sp], {turn: 6, run: true, tol: .45}), face(px, py), act(() => G.attack('light')), wait(.45),
             lazy(() => go([[clamp(d.x - uy * 2.6, 55.5, 76.5), clamp(d.y + ux * 2.6, 177.5, 194.5)]], {turn: 6, run: true})),
             lazy(() => look(() => yawTo(s.x, s.y), .2)), until(() => s.stun > 0 || !b.active || !s.alive, 3));
      return false;
    }
    melee(s || adds[0], st); return false; }; }

  // ---- the route (paper map waypoints, S1 then S2)
  const plan = [
    wait(2.2, t => { cy = -Math.PI / 2; pitchTo(-.32, .2); }),                                 // the fall into the Shard Fall
    look(-Math.PI / 2 + .5, 1.2, -.12), look(-Math.PI / 2, 1),
    go([[20, 12], [30, 12], [37.2, 12]]), wait(1.4),                                           // R01; the crazed pocket gives way (H01a)
    go([[39.6, 12], [46, 12], [52, 12]]),                                                      // climb out; R02 into the Listening Hall
    fight(e => e.t === 'mender' && e.y < 30, {range: 16}),                                      // E01, the blind Mender
    go([[66, 12], [72, 12], [78, 14], [78, 24], [78, 30], [71.5, 30]]),                        // R03, R05 to the Mended Chapel
    act(() => G.interact()), wait(1.6, () => pitchTo(-.3, .3)),                                // rest (CP01)
    go([[78, 30], [78, 39.5]]), look(0, .8, -.2), go([[78, 47], [78, 52.5]], {turn: 2}), wait(2.2), // VT01: the platter lowers under the doll
    go([[78, 55.5], [75, 58.5], [73.7, 58.5]]), lazy(() => face(64, 58.5)),                    // the Gallery of Saints, beside the crazed panel
    until(() => G.ENEMIES.some(e => e.alive && e.t === 'mender' && e.x > 64.5 && e.x < 71.5 && Math.abs(e.y - 58.5) < 3), 9),
    act(() => G.attack('heavy')), wait(2.2),                                                   // shatter H01b under the Mender
    go([[74, 63.8], [66, 64.4], [58, 64.2], [55, 60], [50, 58], [46.3, 58.2]]),               // around the hole; the other Mender is stranded across it look(Math.PI / 2, 1, -.2),                          // R11 to the Fracture's east lip; V01
    until(() => S.time % 14 > 4.7 && S.time % 14 < 5.6, 16),                                   // wait out the Settle
    go([[38, 58.2], [32, 58.2], [27, 58]]),                                                    // R12, the Settling Bridge
    go([[22.5, 62], [18.5, 63.5]]), lazy(() => face(16, 66)), act(() => G.interact()), wait(2.2), // Old Kint
    go([[22.5, 62], [26, 64], [26, 70], [29.6, 73.8]]), act(() => G.interact()),               // R14, the drawbridge winch
    look(-Math.PI / 2, 3.4, -.22),
    go([[26, 77], [26, 88.5], [36, 89], [41, 89], [45, 90]]),                              // R17 through the Thread Veil
    fight(e => e.t.startsWith('twin'), {range: 40, max: 90}),                                  // the Gilded Twins, then the two halves
    wait(1.2), go([[46, 90], [54, 90], [56.5, 86], [62, 86], [67, 86], [74.8, 86]]), look(0, .5),
    go([[75, 89], [75, 97.4]], {turn: 2}), go([[74, 100.5]]),                                  // VT04, the Glaze Chute, to P1
    go([[74, 106], [74, 112], [69.5, 114]]), lazy(() => face(64.6, 113)), act(() => G.attack('light')), wait(1.8), // ring a geode
    fight(e => e.t === 'mender' && e.y > 108 && e.y < 130, {range: 14}),
    go([[76, 124], [76, 131], [76, 137]]), look(Math.PI / 2, 1),                               // the fork
    go([[66, 138], [52, 138.4], [46.2, 140.6]]), act(() => G.lever('sled')), until(() => !d.sled, 8), // VT06, the scree sled
    fight(e => e.t === 'hound', {range: 30}),
    go([[52, 161.5], [58, 162.5], [64.5, 166]]), go([[57, 169.6], [48.5, 171.5]]), act(() => G.interact()), wait(1.4), // CP03
    go([[57, 169.6], [64, 170.5], [64, 173.6], [64.6, 179.2]]),                                // the Throat
    saintFight(),
    wait(1.5), go([[66, 193.5], [66, 198.6]], {turn: 4}), look(0, .6),
    act(() => { S.liftSpeed = 5.5; G.lever('lift'); }), look(0, 2.5, .25), until(() => S.doorsT !== undefined, 40), // VT08, the Reliquary Lift
    look(0, 1, -.04), go([[66, 204.3]], {turn: 2}), wait(7, () => pitchTo(.02, .2)),           // the doors open: the green world
  ];
  let i = 0;
  return {
    tick(dry) {
      if (i >= plan.length) return null;
      if (plan[i]()) { i++; marks.push([frame, i]); }
      if (d.dead && !this.deadLogged) { this.deadLogged = true; log.push(`DIED frame ${frame} task ${i} at ${d.x.toFixed(1)},${d.y.toFixed(1)},${d.z.toFixed(1)}: ${document.getElementById('deadwhy').textContent} hp ${S.hp}`); }
      if (S.slow > 0 && !this.slowLogged) { this.slowLogged = true; log.push(`slowed frame ${frame} task ${i}`); }
      G.look(cy, cp); frame++;
      if (dry) { G.step(1, DT); return 'ok'; }
      return G.shoot(DT, .9);
    },
    dry(max = 12000) { let n = 0; while (n < max && this.tick(true)) n++; return {frames: n, seconds: +(n / 24).toFixed(1), done: i >= plan.length, task: i, log, marks: marks.slice(),
      state: {twins: S.flags.twins_dead, saint: S.flags.saint_dead, doors: S.doorsT !== undefined, pos: [d.x.toFixed(1), d.y.toFixed(1), d.z.toFixed(1)]}}; },
    status() { return {frame, task: i, of: plan.length, pos: [d.x.toFixed(1), d.y.toFixed(1), d.z.toFixed(1)], log: log.slice(-6)}; },
    log,
  };
})();
