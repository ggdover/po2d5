'use strict';
// ---------------------------------------------------------------------------
// game.js — main loop, input, isometric rendering, dynamic lighting and UI
// ---------------------------------------------------------------------------

const canvas = document.getElementById('game');
const ctx = canvas.getContext('2d');
canvas.width = VIEW_W; canvas.height = VIEW_H;
ctx.imageSmoothingEnabled = false;

const lightC = document.createElement('canvas');
lightC.width = VIEW_W; lightC.height = VIEW_H;
const lightG = lightC.getContext('2d');

let SCALE = 1;
function resize() {
  SCALE = Math.max(1, Math.floor(Math.min(window.innerWidth / VIEW_W, window.innerHeight / VIEW_H)));
  canvas.style.width = (VIEW_W * SCALE) + 'px';
  canvas.style.height = (VIEW_H * SCALE) + 'px';
}
window.addEventListener('resize', resize);
resize();

// --- input ------------------------------------------------------------------
const INPUT = { keys: {}, mx: VIEW_W / 2, my: VIEW_H / 2, mb: {} };

window.addEventListener('keydown', function (e) {
  if (['w', 'a', 's', 'd', ' '].indexOf(e.key.toLowerCase()) >= 0) e.preventDefault();
  if (e.key.toLowerCase() === 'g') { gearMenuToggle(); return; }
  if (e.key === 'Escape' && GEARMENU.open) { GEARMENU.open = false; return; }
  if (GEARMENU.open) return;
  INPUT.keys[e.key.toLowerCase()] = true;
  if (e.key === 'Enter' && G.state === 'dead') startRun();
  if (e.key.toLowerCase() === 'm') { const m2 = SFX.toggleMute(); msg(m2 ? 'MUTED' : 'SOUND ON'); }
});
window.addEventListener('keyup', function (e) { INPUT.keys[e.key.toLowerCase()] = false; });
window.addEventListener('blur', function () { INPUT.keys = {}; INPUT.mb = {}; });
canvas.addEventListener('contextmenu', function (e) { e.preventDefault(); });
canvas.addEventListener('mousemove', function (e) {
  const r = canvas.getBoundingClientRect();
  INPUT.mx = (e.clientX - r.left) / SCALE;
  INPUT.my = (e.clientY - r.top) / SCALE;
});
canvas.addEventListener('mousedown', function (e) {
  e.preventDefault();
  if (GEARMENU.open) { if (e.button === 0) gearMenuClick(INPUT.mx, INPUT.my); return; }
  if (G.state === 'title') { startGame(); return; }
  INPUT.mb[e.button] = true;
});
window.addEventListener('mouseup', function (e) { INPUT.mb[e.button] = false; });

function mouseWorld() {
  const sx = INPUT.mx + G.cam.x - VIEW_W / 2;
  const sy = INPUT.my + G.cam.y - VIEW_H / 2;
  return [s2wx(sx, sy), s2wy(sx, sy)];
}

// --- game setup ---------------------------------------------------------------
function startGame() {
  SFX.init();
  startRun();
}

function startRun() {
  G.monsters = []; G.projectiles = []; G.effects = []; G.decals = [];
  G.texts = []; G.drops = []; G.particles = []; G.timers = []; G.fxLights = [];
  G.kills = 0; G.msgs = []; G.time = 0;
  G.world = genWorld();
  G.player = newPlayer();
  const start = pick(GEM_DROP_POOL);
  addGem(start);
  // initial packs scattered away from spawn
  for (let i = 0; i < 16; i++) {
    let x = rand(6, MAP_W - 6), y = rand(6, MAP_H - 6), tries = 0;
    while (dist(x, y, G.player.x, G.player.y) < 12 && tries++ < 40) {
      x = rand(6, MAP_W - 6); y = rand(6, MAP_H - 6);
    }
    spawnPack(x, y, false);
  }
  G.nextWave = 18;
  G.state = 'play';
  msg('THE ASHEN MOOR HUNGERS. SURVIVE.', '#9a8f7a');
  if (location.search.indexOf('demo') >= 0) {
    for (const id of GEM_DROP_POOL) if (!G.player.gems[id]) addGem(id);
    for (let i = 0; i < 3; i++) spawnPack(G.player.x + rand(-7, 7), G.player.y + rand(-7, 7), true);
  }
}

// --- player update -------------------------------------------------------------
// the default attack borrows its timing from the equipped weapon, so a crossbow
// snaps and a greataxe winds up
function attackTiming(p, gemId) {
  const gem = GEMS[gemId];
  if (gemId !== 'strike') return { ct: gem.ct, hitFrac: gem.hitFrac };
  const w = weaponOf(p);
  return { ct: w.ct, hitFrac: w.hitFrac };
}

function startReload(p) {
  const w = weaponOf(p);
  if (!w.ammo || p.reloadT > 0 || p.ammo >= w.ammo) return;
  p.reloadT = w.reload;
  p.lock = w.reload;
  p.cast = null;
  p.anim = 'reload'; p.animT = 0; p.animDur = w.reload;
  SFX.reload();
}

function tryCastSlot(i) {
  const p = G.player, slot = p.slots[i];
  if (!slot) return;
  const gem = GEMS[slot.id];
  if (p.lock > 0 || p.dash > 0 || p.reloadT > 0) return;
  if ((p.cds[slot.id] || 0) > 0) return;
  if (p.mana < gem.mana) return;
  const w = weaponOf(p);
  if (slot.id === 'strike' && w.ammo && p.ammo <= 0) { startReload(p); return; }
  const tm = attackTiming(p, slot.id);
  p.mana -= gem.mana;
  p.cds[slot.id] = gem.cd;
  p.lock = tm.ct;
  p.anim = gem.anim; p.animT = 0; p.animDur = tm.ct;
  const mw = mouseWorld();
  p.cast = { gem: slot.id, lvl: slot.lvl, ax: mw[0], ay: mw[1], fireAt: G.time + tm.ct * tm.hitFrac, done: false };
}

function updatePlayer(dt) {
  const p = G.player;
  if (p.hp <= 0) return;

  p.hp = Math.min(p.hpMax, p.hp + 2.2 * dt);
  p.mana = Math.min(p.manaMax, p.mana + 9 * dt);
  p.iframes = Math.max(0, p.iframes - dt);
  p.hurtT = Math.max(0, p.hurtT - dt);
  p.dashCd = Math.max(0, p.dashCd - dt);
  p.lock = Math.max(0, p.lock - dt);
  p.pickupCd = Math.max(0, p.pickupCd - dt);
  for (const k in p.cds) p.cds[k] = Math.max(0, p.cds[k] - dt);
  p.animT += dt;

  // aim
  const mw = mouseWorld();
  p.aim = Math.atan2(mw[1] - p.y, mw[0] - p.x);
  p.dir = dirIndex(p.aim);

  // pending cast release
  if (p.cast && !p.cast.done && G.time >= p.cast.fireAt) {
    p.cast.done = true;
    GEMS[p.cast.gem].fire(p, p.cast);
  }

  // crossbow: crank a fresh bolt in once the magazine runs dry
  if (p.reloadT > 0) {
    p.reloadT -= dt;
    if (p.reloadT <= 0) { p.ammo = weaponOf(p).ammo; p.reloadT = 0; }
  } else if (weaponOf(p).ammo && p.ammo <= 0 && p.lock <= 0 && p.dash <= 0) {
    startReload(p);
  }

  // movement input (screen-relative WASD mapped into iso world space)
  let sx = 0, sy = 0;
  if (INPUT.keys['w']) sy -= 1;
  if (INPUT.keys['s']) sy += 1;
  if (INPUT.keys['a']) sx -= 1;
  if (INPUT.keys['d']) sx += 1;
  const wv = norm(sx / 2 + sy, sy - sx / 2);

  // dash
  if (INPUT.keys[' '] && p.dashCd <= 0 && p.dash <= 0) {
    let dv = wv;
    if (!dv[0] && !dv[1]) dv = [Math.cos(p.aim), Math.sin(p.aim)];
    p.dash = 0.16; p.dashCd = 0.9;
    p.dvx = dv[0]; p.dvy = dv[1];
    p.iframes = Math.max(p.iframes, 0.2);
    p.lock = 0; p.cast = null;
    p.anim = 'dash'; p.animT = 0; p.animDur = 0.16;
    SFX.dash();
  }

  if (p.dash > 0) {
    p.dash -= dt;
    tryMove(p, p.dvx * 15 * dt, p.dvy * 15 * dt);
    p.trail.push({ x: p.x, y: p.y, dir: p.dir, ttl: 0.25 });
  } else if (p.lock <= 0) {
    if (wv[0] || wv[1]) {
      tryMove(p, wv[0] * p.speed * dt, wv[1] * p.speed * dt);
      p.runT = (p.runT || 0) + dt;
      p.anim = 'run';
    } else {
      p.anim = 'idle';
    }
  }
  for (let i = p.trail.length - 1; i >= 0; i--) {
    p.trail[i].ttl -= dt;
    if (p.trail[i].ttl <= 0) p.trail.splice(i, 1);
  }

  // skill slots
  if (INPUT.mb[0]) tryCastSlot(0);
  if (INPUT.mb[2]) tryCastSlot(1);
  for (let i = 2; i < SLOT_KEYS.length; i++) {
    if (INPUT.keys[SLOT_KEYS[i].key]) tryCastSlot(i);
  }

  // blade vortex ticks
  if (p.bv) {
    if (G.time > p.bv.until) { p.bv = null; }
    else {
      p.bv.ang += dt * 7;
      if (G.time >= p.bv.tickAt) {
        p.bv.tickAt = G.time + 0.35;
        aoeMonsters(p.x, p.y, 1.5, gemDmg(8, p.bv.lvl), { hitFx: 'spark' });
      }
    }
  }

  // pickups
  for (let i = G.drops.length - 1; i >= 0; i--) {
    const d = G.drops[i];
    d.t += dt;
    if (d.grace > 0) { d.grace -= dt; continue; }   // don't re-grab what you just swapped off
    if (dist(d.x, d.y, p.x, p.y) < 0.8) {
      if (d.kind === 'item') {
        if (p.pickupCd > 0) continue;               // one swap per pass, or you ping-pong on a pile
        const prev = equipItem(p, d.item);
        p.pickupCd = 0.8;
        SFX.equip();
        msg('EQUIPPED: ' + d.item.name, TIER_COL[d.item.tier]);
        addText(p.x, p.y, d.item.name, TIER_COL[d.item.tier]);
        if (prev) {
          const dp = dropItem(p.x + rand(-0.7, 0.7), p.y + rand(-0.7, 0.7), prev);
          if (dp) dp.grace = 3;                     // leave room to walk off it
        }
      } else if (d.kind === 'gem') addGem(d.gem);
      else if (d.kind === 'hporb') { p.hp = Math.min(p.hpMax, p.hp + p.hpMax * 0.25); SFX.pickup(); addText(p.x, p.y, 'LIFE', '#e05a5a'); }
      else { p.mana = Math.min(p.manaMax, p.mana + p.manaMax * 0.4); SFX.pickup(); addText(p.x, p.y, 'MANA', '#5a8ae0'); }
      G.drops.splice(i, 1);
    }
  }
}

// --- world update ---------------------------------------------------------------
function update(dt) {
  G.time += dt;

  for (let i = G.timers.length - 1; i >= 0; i--) {
    if (G.time >= G.timers[i].at) {
      const fn = G.timers[i].fn;
      G.timers.splice(i, 1);
      fn();
    }
  }

  updatePlayer(dt);
  updateMonsters(dt);
  updateProjectiles(dt);
  updateEffects(dt);

  // wave director
  if (G.time > G.nextWave && G.monsters.length < 60 && G.player.hp > 0) {
    G.nextWave = G.time + rand(14, 20);
    const a = rand(0, TAU);
    const x = clamp(G.player.x + Math.cos(a) * rand(13, 17), 4, MAP_W - 4);
    const y = clamp(G.player.y + Math.sin(a) * rand(13, 17), 4, MAP_H - 4);
    spawnPack(x, y, G.player.level >= 5);
  }

  for (let i = G.texts.length - 1; i >= 0; i--) {
    const t = G.texts[i]; t.t += dt;
    if (t.t > 0.9) G.texts.splice(i, 1);
  }
  for (let i = G.decals.length - 1; i >= 0; i--) {
    G.decals[i].ttl -= dt;
    if (G.decals[i].ttl <= 0) G.decals.splice(i, 1);
  }
  for (let i = G.msgs.length - 1; i >= 0; i--) {
    G.msgs[i].ttl -= dt;
    if (G.msgs[i].ttl <= 0) G.msgs.splice(i, 1);
  }
  for (let i = G.fxLights.length - 1; i >= 0; i--) {
    G.fxLights[i].ttl -= dt;
    if (G.fxLights[i].ttl <= 0) G.fxLights.splice(i, 1);
  }
  for (let i = G.particles.length - 1; i >= 0; i--) {
    const pt = G.particles[i];
    pt.ttl -= dt;
    pt.x += pt.vx * dt; pt.y += pt.vy * dt;
    pt.z += pt.vz * dt; pt.vz -= (pt.grav || 0) * dt;
    if (pt.z < 0) pt.z = 0;
    if (pt.ttl <= 0) G.particles.splice(i, 1);
  }
  // drifting embers
  if (chance(dt * 5)) {
    const mw = [G.player.x + rand(-8, 8), G.player.y + rand(-8, 8)];
    G.particles.push({ x: mw[0], y: mw[1], z: rand(0, 6), vx: rand(-0.3, 0.3), vy: rand(-0.3, 0.3),
                       vz: rand(2, 5), grav: -1, col: pick(['#ff9a3c', '#e0561f', '#ffd27a']),
                       ttl: rand(1.5, 3), size: 1, glow: true });
  }

  // camera
  const tx = w2sx(G.player.x, G.player.y), ty = w2sy(G.player.x, G.player.y);
  G.cam.x = lerp(G.cam.x, tx, Math.min(1, dt * 8));
  G.cam.y = lerp(G.cam.y, ty, Math.min(1, dt * 8));
  G.cam.shake = Math.max(0, G.cam.shake - dt * 18);
}

// --- rendering -------------------------------------------------------------------
function sxOf(wx, wy) { return w2sx(wx, wy) - G.cam.x + VIEW_W / 2 + G.shx; }
function syOf(wx, wy) { return w2sy(wx, wy) - G.cam.y + VIEW_H / 2 + G.shy; }

function drawShadow(sx, sy, rx, ry) {
  ctx.globalAlpha = 0.35;
  ctx.fillStyle = '#08070e';
  ctx.beginPath();
  ctx.ellipse(Math.round(sx), Math.round(sy), rx, ry, 0, 0, TAU);
  ctx.fill();
  ctx.globalAlpha = 1;
}

function drawPlayerAt(p, sx, sy, alpha) {
  const sheet = playerSheet(p.eq);   // cached per gear combination
  let anim = p.anim, tv;
  const a = sheet.anims[anim] || sheet.anims.idle;
  if (!sheet.anims[anim]) anim = 'idle';
  if (a.loop) tv = anim === 'run' ? p.runT : G.time;
  else tv = clamp(p.animT / p.animDur, 0, 0.999);
  const fi = frameOf(sheet, anim, tv);
  if (alpha !== undefined) ctx.globalAlpha = alpha;
  blit(ctx, sheet, anim, p.dir, fi, sx, sy);
  ctx.globalAlpha = 1;
  if (p.iframes > 0.25 && p.hurtT > 0) {
    blitTinted(ctx, sheet, anim, p.dir, fi, sx, sy, 'rgba(255,80,60,0.6)', 0.6);
  }
  return fi;
}

function render() {
  const shakeAmt = G.cam.shake;
  G.shx = shakeAmt > 0 ? rand(-shakeAmt, shakeAmt) : 0;
  G.shy = shakeAmt > 0 ? rand(-shakeAmt, shakeAmt) * 0.6 : 0;

  ctx.fillStyle = '#07060c';
  ctx.fillRect(0, 0, VIEW_W, VIEW_H);

  const w = G.world;

  // ---- ground tiles ----
  for (let ty = 0; ty < w.H; ty++) {
    for (let tx = 0; tx < w.W; tx++) {
      const sx = sxOf(tx, ty), sy = syOf(tx, ty);
      if (sx < -34 || sx > VIEW_W + 2 || sy < -18 || sy > VIEW_H + 2) continue;
      ctx.drawImage(SHEETS.tiles[w.tiles[ty * w.W + tx]], Math.round(sx - 16), Math.round(sy));
    }
  }

  // ---- decals ----
  for (const d of G.decals) {
    const sx = sxOf(d.x, d.y), sy = syOf(d.x, d.y);
    if (sx < -40 || sx > VIEW_W + 40 || sy < -30 || sy > VIEW_H + 30) continue;
    ctx.globalAlpha = clamp(d.ttl / 6, 0, 1) * 0.9;
    ctx.drawImage(d.img, Math.round(sx - d.ax), Math.round(sy - d.ay));
  }
  ctx.globalAlpha = 1;

  // ---- build depth-sorted draw list ----
  const list = [];

  for (const pr of w.props) {
    const sx = sxOf(pr.x, pr.y), sy = syOf(pr.x, pr.y);
    if (sx < -40 || sx > VIEW_W + 40 || sy < -60 || sy > VIEW_H + 40) continue;
    list.push({ sy: sy, draw: (function (pr2, sx2, sy2) { return function () {
      if (pr2.r > 0) drawShadow(sx2, sy2 - 1, 7, 3);
      ctx.drawImage(pr2.def.img, Math.round(sx2 - pr2.def.ax), Math.round(sy2 - pr2.def.ay));
      if (pr2.def.torch) {
        const fl = SHEETS.fx.flame;
        blit(ctx, fl, 'a', 0, frameOf(fl, 'a', G.time + pr2.flick), sx2, sy2 - 17);
      }
    }; })(pr, sx, sy) });
  }

  for (const d of G.drops) {
    const sx = sxOf(d.x, d.y), sy = syOf(d.x, d.y);
    if (sx < -20 || sx > VIEW_W + 20 || sy < -20 || sy > VIEW_H + 20) continue;
    list.push({ sy: sy, draw: (function (d2, sx2, sy2) { return function () {
      const bobv = Math.sin(d2.t * 3) * 1.5;
      drawShadow(sx2, sy2, 4, 2);
      if (d2.kind === 'item') {
        const ic = bakeItemIcon(d2.item);
        const col = TIER_COL[d2.item.tier];
        if (d2.item.tier > 0) {                       // rarity beacon
          ctx.globalAlpha = 0.16 + 0.09 * Math.sin(d2.t * 4);
          ctx.fillStyle = col;
          ctx.fillRect(Math.round(sx2 - 5), Math.round(sy2 - 24 - bobv), 10, 24);
          ctx.globalAlpha = 1;
        }
        ctx.drawImage(ic.img, Math.round(sx2 - ic.ax), Math.round(sy2 - ic.ay - 2 - bobv));
      } else if (d2.kind === 'gem') {
        const gs = gemSheet(GEMS[d2.gem].color);
        blit(ctx, gs, 'a', 0, frameOf(gs, 'a', d2.t), sx2, sy2 - 3 - bobv);
      } else {
        const o = d2.kind === 'hporb' ? SHEETS.orbHp : SHEETS.orbMp;
        ctx.drawImage(o.img, Math.round(sx2 - o.ax), Math.round(sy2 - o.ay - 2 - bobv));
      }
    }; })(d, sx, sy) });
  }

  for (const m of G.monsters) {
    const sx = sxOf(m.x, m.y), sy = syOf(m.x, m.y);
    if (sx < -40 || sx > VIEW_W + 40 || sy < -50 || sy > VIEW_H + 40) continue;
    list.push({ sy: sy, draw: (function (m2, sx2, sy2) { return function () { drawMonster(m2, sx2, sy2); }; })(m, sx, sy) });
  }

  // player
  {
    const p = G.player;
    const sx = sxOf(p.x, p.y), sy = syOf(p.x, p.y);
    list.push({ sy: sy, draw: function () {
      for (const tr of p.trail) {
        drawPlayerAt(p, sxOf(tr.x, tr.y), syOf(tr.x, tr.y), tr.ttl * 1.6);
      }
      drawShadow(sx, sy - 1, 6, 3);
      drawPlayerAt(p, sx, sy);
      if (p.bv) {
        for (let i = 0; i < 4; i++) {
          const a = p.bv.ang + i * TAU / 4;
          const bx = sx + Math.cos(a) * 20, by = sy - 10 + Math.sin(a) * 10;
          blit(ctx, SHEETS.proj.knife, 'a', 0, i % 4, bx, by, { rot: a + Math.PI / 2 });
        }
      }
    } });
  }

  for (const pr of G.projectiles) {
    const sx = sxOf(pr.x, pr.y), sy = syOf(pr.x, pr.y);
    if (sx < -20 || sx > VIEW_W + 20 || sy < -20 || sy > VIEW_H + 20) continue;
    list.push({ sy: sy, draw: (function (p2, sx2, sy2) { return function () {
      drawShadow(sx2, sy2, 3, 1.5);
      const sd = screenDir(p2.vx, p2.vy);
      const rot = Math.atan2(sd[1], sd[0]);
      const sheet = SHEETS.proj[p2.sheet];
      blit(ctx, sheet, 'a', 0, frameOf(sheet, 'a', p2.t), sx2, sy2 - 10, { rot: rot });
    }; })(pr, sx, sy) });
  }

  // ground-level effect sheets (dust, novas) go under the sort too
  for (const e of G.effects) {
    if (e.kind !== 'sheet') continue;
    if (e.sheet !== SHEETS.fx.slamdust && e.sheet !== SHEETS.fx.frostnova) continue;
    const sx = sxOf(e.x, e.y), sy = syOf(e.x, e.y);
    list.push({ sy: sy - 900, draw: (function (e2, sx2, sy2) { return function () {
      blit(ctx, e2.sheet, 'a', 0, Math.min(e2.sheet.anims.a.frames - 1, Math.floor(e2.t * e2.sheet.anims.a.fps)), sx2, sy2);
    }; })(e, sx, sy) });
  }

  list.sort(function (a, b) { return a.sy - b.sy; });
  for (const it of list) it.draw();

  // ---- lighting ----
  lightG.globalCompositeOperation = 'source-over';
  lightG.fillStyle = '#5b5880';
  lightG.fillRect(0, 0, VIEW_W, VIEW_H);
  lightG.globalCompositeOperation = 'lighter';

  function addLight(sx, sy, r, col) {
    if (sx < -r || sx > VIEW_W + r || sy < -r || sy > VIEW_H + r) return;
    const grd = lightG.createRadialGradient(sx, sy, 1, sx, sy, r);
    grd.addColorStop(0, col);
    grd.addColorStop(1, 'rgba(0,0,0,0)');
    lightG.fillStyle = grd;
    lightG.fillRect(sx - r, sy - r, r * 2, r * 2);
  }

  const p = G.player;
  addLight(sxOf(p.x, p.y), syOf(p.x, p.y) - 8, 135, 'rgba(255,225,185,0.9)');
  for (const l of w.lights) {
    const flick = l.def.torch ? 0.85 + Math.sin(G.time * 9 + l.flick * 7) * 0.12 : 1;
    addLight(sxOf(l.x, l.y), syOf(l.x, l.y) - (l.def.torch ? 18 : 2), l.def.light.r * flick, l.def.light.col);
  }
  for (const d of G.drops) {
    if (d.kind === 'gem') addLight(sxOf(d.x, d.y), syOf(d.x, d.y) - 4, 26, 'rgba(190,190,255,0.45)');
  }
  for (const fl of G.fxLights) {
    addLight(sxOf(fl.x, fl.y), syOf(fl.x, fl.y), fl.r, fl.col);
  }
  for (const pr of G.projectiles) {
    if (pr.light) addLight(sxOf(pr.x, pr.y), syOf(pr.x, pr.y) - 10, 34, pr.light);
  }
  for (const m of G.monsters) {
    if (m.rare) addLight(sxOf(m.x, m.y), syOf(m.x, m.y) - 8, 34, 'rgba(160,140,220,0.45)');
  }

  ctx.globalCompositeOperation = 'multiply';
  ctx.drawImage(lightC, 0, 0);
  ctx.globalCompositeOperation = 'source-over';

  // ---- emissive / overlay effects (after lighting) ----
  drawOverlayEffects();
  drawParticles();
  drawLootBeams();
  drawFloatingText();
  drawVignette();
  if (G.state !== 'title') {
    if (GEARMENU.open) drawGearMenu();   // the menu replaces the HUD while it is up
    else drawUI();
    drawCursor();
  }
}

function drawMonster(m, sx, sy) {
  const sheet = SHEETS[m.def.sheet];
  drawShadow(sx, sy - 1, 6 * m.scale, 3 * m.scale);
  let anim = sheet.anims[m.anim] ? m.anim : 'idle';
  const aDef = sheet.anims[anim];
  let fi;
  if (aDef.loop) fi = frameOf(sheet, anim, m.animT);
  else fi = Math.min(aDef.frames - 1, Math.floor((m.atkT / (aDef.frames / aDef.fps)) * aDef.frames));
  if (fi < 0 || isNaN(fi)) fi = 0;

  if (m.dying >= 0) {
    // collapse: rotate & squash & fade
    const t = m.dying / 0.5;
    ctx.save();
    ctx.translate(Math.round(sx), Math.round(sy));
    ctx.rotate(t * 1.4 * (m.dir % 2 === 0 ? 1 : -1));
    ctx.scale(1, 1 - t * 0.5);
    ctx.globalAlpha = 1 - t * 0.9;
    ctx.drawImage(sheet.img, fi * sheet.fw, (sheet.anims[anim].row + m.dir) * sheet.fh,
                  sheet.fw, sheet.fh, -sheet.ax * m.scale, -sheet.ay * m.scale,
                  sheet.fw * m.scale, sheet.fh * m.scale);
    ctx.restore();
    ctx.globalAlpha = 1;
    return;
  }

  blit(ctx, sheet, anim, m.dir, fi, sx, sy, { scale: m.scale });
  if (m.flash > 0) blitTinted(ctx, sheet, anim, m.dir, fi, sx, sy, 'rgba(255,255,255,0.9)', 0.8, m.scale);
  else if (m.chill > 0) blitTinted(ctx, sheet, anim, m.dir, fi, sx, sy, 'rgba(120,200,255,0.7)', 0.4, m.scale);
  else if (m.shock > 0 && Math.floor(G.time * 14) % 3 === 0) blitTinted(ctx, sheet, anim, m.dir, fi, sx, sy, 'rgba(255,235,130,0.8)', 0.5, m.scale);
  if (m.ignite > 0) {
    const fl = SHEETS.fx.flame;
    blit(ctx, fl, 'a', 0, frameOf(fl, 'a', G.time * 2 + m.x), sx, sy - 14 * m.scale, { alpha: 0.85 });
  }
}

function drawOverlayEffects() {
  for (const e of G.effects) {
    if (e.kind === 'sheet') {
      if (e.sheet === SHEETS.fx.slamdust || e.sheet === SHEETS.fx.frostnova) continue; // drawn in sorted pass
      const a = e.sheet.anims.a;
      const fi = Math.min(a.frames - 1, Math.floor(e.t * a.fps));
      blit(ctx, e.sheet, 'a', 0, fi, sxOf(e.x, e.y), syOf(e.x, e.y) - (e.z || 0), { scale: e.scale });
    } else if (e.kind === 'arc') {
      const flick = Math.floor(e.t * 40);
      const rnd = mulberry32(e.seed + flick);
      for (let pass = 0; pass < 2; pass++) {
        ctx.strokeStyle = pass === 0 ? 'rgba(255,240,160,0.9)' : 'rgba(255,255,255,0.9)';
        ctx.lineWidth = pass === 0 ? 2 : 1;
        for (let i = 0; i < e.pts.length - 1; i++) {
          const x0 = sxOf(e.pts[i][0], e.pts[i][1]), y0 = syOf(e.pts[i][0], e.pts[i][1]) - 10;
          const x1 = sxOf(e.pts[i + 1][0], e.pts[i + 1][1]), y1 = syOf(e.pts[i + 1][0], e.pts[i + 1][1]) - 10;
          ctx.beginPath();
          ctx.moveTo(x0, y0);
          const segs = 4;
          for (let s2 = 1; s2 <= segs; s2++) {
            const t = s2 / segs;
            const jx = s2 === segs ? 0 : (rnd() - 0.5) * 10;
            const jy = s2 === segs ? 0 : (rnd() - 0.5) * 8;
            ctx.lineTo(lerp(x0, x1, t) + jx, lerp(y0, y1, t) + jy);
          }
          ctx.stroke();
        }
      }
    } else if (e.kind === 'meteor') {
      // falling meteor streak
      const t = e.t / e.ttl;
      const sx = sxOf(e.x, e.y), sy = syOf(e.x, e.y);
      const fall = (1 - t) * 90;
      blit(ctx, SHEETS.proj.fireball, 'a', 0, Math.floor(e.t * 20) % 4, sx + fall * 0.4, sy - fall, { rot: 1.9, scale: 1.3 });
      // target marker
      ctx.globalAlpha = 0.5 + Math.sin(G.time * 20) * 0.2;
      ctx.strokeStyle = '#e0561f';
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.ellipse(Math.round(sx), Math.round(sy), 10 * (1 - t * 0.4), 5 * (1 - t * 0.4), 0, 0, TAU);
      ctx.stroke();
      ctx.globalAlpha = 1;
    } else if (e.kind === 'levelup') {
      const t = e.t / e.ttl;
      ctx.globalAlpha = 1 - t;
      ctx.strokeStyle = '#ffd24a';
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.ellipse(sxOf(e.x, e.y), syOf(e.x, e.y), t * 40, t * 20, 0, 0, TAU);
      ctx.stroke();
      ctx.globalAlpha = 1;
    }
  }
}

function drawParticles() {
  for (const pt of G.particles) {
    const sx = sxOf(pt.x, pt.y), sy = syOf(pt.x, pt.y) - pt.z;
    if (sx < -4 || sx > VIEW_W + 4 || sy < -4 || sy > VIEW_H + 4) continue;
    ctx.globalAlpha = clamp(pt.ttl * 2, 0, 1) * (pt.glow ? 0.9 : 0.8);
    ctx.fillStyle = pt.col;
    ctx.fillRect(Math.round(sx), Math.round(sy), pt.size, pt.size);
  }
  ctx.globalAlpha = 1;
}

function drawLootBeams() {
  const p = G.player;
  for (const d of G.drops) {
    if (d.kind !== 'gem') continue;
    const sx = sxOf(d.x, d.y), sy = syOf(d.x, d.y);
    if (sx < -20 || sx > VIEW_W + 20) continue;
    const col = GEMS[d.gem].color;
    const grd = ctx.createLinearGradient(0, sy - 46, 0, sy);
    grd.addColorStop(0, 'rgba(0,0,0,0)');
    grd.addColorStop(1, col);
    ctx.globalAlpha = 0.4 + Math.sin(d.t * 4) * 0.1;
    ctx.fillStyle = grd;
    ctx.fillRect(Math.round(sx - 1), Math.round(sy - 46), 2, 44);
    ctx.globalAlpha = 1;
    if (dist(d.x, d.y, p.x, p.y) < 3.5) {
      drawTextS(ctx, GEMS[d.gem].name, sx, sy - 28, col, 1, 'center');
    }
  }
}

function drawFloatingText() {
  for (const t of G.texts) {
    const sx = sxOf(t.x, t.y), sy = syOf(t.x, t.y) - 22 - t.t * 26;
    ctx.globalAlpha = clamp(1.4 - t.t * 1.5, 0, 1);
    drawTextS(ctx, t.txt, sx, sy, t.col, t.big ? 2 : 1, 'center');
  }
  ctx.globalAlpha = 1;
  // monster hp bars & rare names
  for (const m of G.monsters) {
    if (m.dying >= 0 || (m.hp >= m.hpMax && !m.rare) || !m.aggroed) continue;
    const sx = sxOf(m.x, m.y), sy = syOf(m.x, m.y) - 30 * m.scale;
    if (sx < 0 || sx > VIEW_W || sy < 0 || sy > VIEW_H) continue;
    const wd = m.rare ? 22 : 14;
    ctx.fillStyle = '#0a0810';
    ctx.fillRect(Math.round(sx - wd / 2) - 1, Math.round(sy) - 1, wd + 2, 4);
    ctx.fillStyle = '#3a0f12';
    ctx.fillRect(Math.round(sx - wd / 2), Math.round(sy), wd, 2);
    ctx.fillStyle = m.rare ? '#ffd24a' : '#c22a2a';
    ctx.fillRect(Math.round(sx - wd / 2), Math.round(sy), Math.round(wd * clamp(m.hp / m.hpMax, 0, 1)), 2);
    if (m.rare) drawTextS(ctx, m.name, sx, sy - 8, m.rareCol, 1, 'center');
  }
}

let vignetteC = null;
function drawVignette() {
  if (!vignetteC) {
    vignetteC = document.createElement('canvas');
    vignetteC.width = VIEW_W; vignetteC.height = VIEW_H;
    const vg = vignetteC.getContext('2d');
    const grd = vg.createRadialGradient(VIEW_W / 2, VIEW_H / 2, VIEW_H * 0.45, VIEW_W / 2, VIEW_H / 2, VIEW_W * 0.62);
    grd.addColorStop(0, 'rgba(5,4,10,0)');
    grd.addColorStop(1, 'rgba(5,4,10,0.75)');
    vg.fillStyle = grd;
    vg.fillRect(0, 0, VIEW_W, VIEW_H);
  }
  ctx.drawImage(vignetteC, 0, 0);
  const p = G.player;
  if (p && p.hurtT > 0) {
    ctx.globalAlpha = p.hurtT * 0.9;
    ctx.strokeStyle = '#a01818';
    ctx.lineWidth = 6;
    ctx.strokeRect(3, 3, VIEW_W - 6, VIEW_H - 6);
    ctx.globalAlpha = 1;
  }
}

// --- UI -----------------------------------------------------------------------
function drawOrb(cx, cy, r, pct, colTop, colBottom, label) {
  // glass back
  ctx.fillStyle = '#0c0a14';
  ctx.beginPath(); ctx.arc(cx, cy, r, 0, TAU); ctx.fill();
  // liquid
  ctx.save();
  ctx.beginPath(); ctx.arc(cx, cy, r - 1, 0, TAU); ctx.clip();
  const top = cy + r - pct * r * 2;
  const grd = ctx.createLinearGradient(0, top, 0, cy + r);
  grd.addColorStop(0, colTop); grd.addColorStop(1, colBottom);
  ctx.fillStyle = grd;
  ctx.fillRect(cx - r, top, r * 2, r * 2);
  ctx.fillStyle = 'rgba(255,255,255,0.25)';
  ctx.fillRect(cx - r, top, r * 2, 1);
  ctx.restore();
  // glass shine + gold rim
  ctx.strokeStyle = '#8a6a3a'; ctx.lineWidth = 2;
  ctx.beginPath(); ctx.arc(cx, cy, r, 0, TAU); ctx.stroke();
  ctx.strokeStyle = '#c8a05a'; ctx.lineWidth = 1;
  ctx.beginPath(); ctx.arc(cx, cy, r, 0, TAU); ctx.stroke();
  ctx.fillStyle = 'rgba(255,255,255,0.18)';
  ctx.fillRect(cx - r * 0.4, cy - r * 0.6, 3, 2);
  drawTextS(ctx, label, cx, cy - 2, '#f0e8d8', 1, 'center');
}

function drawUI() {
  const p = G.player;
  if (!p) return;

  // message log
  let my2 = VIEW_H - 66;
  for (let i = G.msgs.length - 1; i >= 0; i--) {
    const m2 = G.msgs[i];
    ctx.globalAlpha = clamp(m2.ttl, 0, 1);
    drawTextS(ctx, m2.t, VIEW_W / 2, my2, m2.col, 1, 'center');
    my2 -= 8;
  }
  ctx.globalAlpha = 1;

  // orbs
  drawOrb(26, VIEW_H - 26, 17, clamp(p.hp / p.hpMax, 0, 1), '#e04a3a', '#7a1616', Math.ceil(p.hp));
  drawOrb(VIEW_W - 26, VIEW_H - 26, 17, clamp(p.mana / p.manaMax, 0, 1), '#4a7ae0', '#16267a', Math.ceil(p.mana));

  // xp bar
  const xw = 170, xx = VIEW_W / 2 - xw / 2, xy = VIEW_H - 8;
  ctx.fillStyle = '#0a0810'; ctx.fillRect(xx - 1, xy - 1, xw + 2, 5);
  ctx.fillStyle = '#2a2438'; ctx.fillRect(xx, xy, xw, 3);
  ctx.fillStyle = '#c8a05a'; ctx.fillRect(xx, xy, Math.round(xw * clamp(p.xp / xpFor(p.level), 0, 1)), 3);
  drawTextS(ctx, 'LV ' + p.level, xx - 8, xy - 1, '#c8b98a', 1, 'right');
  drawTextS(ctx, G.kills + ' KILLS', xx + xw + 8, xy - 1, '#8a806c', 1, 'left');

  // skill bar
  const n = SLOT_KEYS.length, sw = 19;
  const bx = VIEW_W / 2 - (n * sw) / 2, by = VIEW_H - 34;
  for (let i = 0; i < n; i++) {
    const x = bx + i * sw;
    const slot = p.slots[i];
    // socket
    ctx.fillStyle = '#0c0a14'; ctx.fillRect(x, by, 17, 17);
    ctx.strokeStyle = '#3a3446'; ctx.lineWidth = 1;
    ctx.strokeRect(x + 0.5, by + 0.5, 16, 16);
    if (slot) {
      const gem = GEMS[slot.id];
      ctx.drawImage(SHEETS.icons[slot.id], x + 2, by + 2);
      // cooldown sweep
      const cd = p.cds[slot.id] || 0;
      if (cd > 0) {
        ctx.fillStyle = 'rgba(8,6,14,0.75)';
        ctx.fillRect(x + 1, by + 1, 15, Math.round(15 * clamp(cd / gem.cd, 0, 1)));
      }
      if (p.mana < gem.mana) {
        ctx.fillStyle = 'rgba(30,40,120,0.5)';
        ctx.fillRect(x + 1, by + 1, 15, 15);
      }
      if (slot.lvl > 1) drawTextS(ctx, slot.lvl, x + 15, by + 11, '#ffd24a', 1, 'right');
      ctx.strokeStyle = gem.color; ctx.globalAlpha = 0.6;
      ctx.strokeRect(x + 0.5, by + 0.5, 16, 16);
      ctx.globalAlpha = 1;
    }
    drawTextS(ctx, SLOT_KEYS[i].label, x + 8, by + 19, '#8a806c', 1, 'center');
  }

  // equipment panel — what you are wearing, and what it is called
  const eqOrder = ['helm', 'body', 'weapon'];
  for (let i = 0; i < 3; i++) {
    const it = p.eq[eqOrder[i]];
    const x = 4 + i * 17, y = 4;
    ctx.fillStyle = '#0c0a14'; ctx.fillRect(x, y, 15, 15);
    ctx.strokeStyle = '#3a3446'; ctx.lineWidth = 1;
    ctx.strokeRect(x + 0.5, y + 0.5, 14, 14);
    const ic = bakeItemIcon(it);
    ctx.drawImage(ic.img, x - 1, y - 1);
    if (it.tier > 0) {
      ctx.strokeStyle = TIER_COL[it.tier]; ctx.globalAlpha = 0.7;
      ctx.strokeRect(x + 0.5, y + 0.5, 14, 14);
      ctx.globalAlpha = 1;
    }
  }
  const wq = weaponOf(p);
  drawTextS(ctx, wq.name, 4, 22, TIER_COL[wq.tier], 1, 'left');

  // crossbow magazine
  if (wq.ammo) {
    for (let i = 0; i < wq.ammo; i++) {
      const bx2 = 4 + i * 5, by2 = 30;
      ctx.fillStyle = i < p.ammo ? '#c8d2dd' : '#3a3446';
      ctx.fillRect(bx2, by2, 3, 5);
    }
    if (p.reloadT > 0) {
      const rw = Math.round(28 * (1 - p.reloadT / wq.reload));
      ctx.fillStyle = '#0a0810'; ctx.fillRect(4, 38, 28, 3);
      ctx.fillStyle = '#c8a05a'; ctx.fillRect(4, 38, rw, 3);
      drawTextS(ctx, 'RELOAD', 36, 37, '#c8a05a', 1, 'left');
    }
  }

  // dash indicator
  const dc = clamp(1 - p.dashCd / 0.9, 0, 1);
  drawTextS(ctx, 'SPACE', 40, VIEW_H - 52, dc >= 1 ? '#c8b98a' : '#4a4456', 1, 'center');
  ctx.fillStyle = '#0a0810'; ctx.fillRect(24, VIEW_H - 45, 32, 3);
  ctx.fillStyle = dc >= 1 ? '#c8a05a' : '#5a5468'; ctx.fillRect(24, VIEW_H - 45, Math.round(32 * dc), 3);

  if (G.state === 'dead') drawDeadScreen();
}

function drawCursor() {
  const x = Math.round(INPUT.mx), y = Math.round(INPUT.my);
  ctx.fillStyle = '#0a0810';
  ctx.fillRect(x - 4, y - 1, 9, 3); ctx.fillRect(x - 1, y - 4, 3, 9);
  ctx.fillStyle = G.state === 'play' ? '#e8d8a0' : '#c8c8c8';
  ctx.fillRect(x - 3, y, 7, 1); ctx.fillRect(x, y - 3, 1, 7);
}

function drawTitle() {
  ctx.fillStyle = 'rgba(5,4,9,0.55)';
  ctx.fillRect(0, 0, VIEW_W, VIEW_H);
  const cx = VIEW_W / 2;
  drawTextS(ctx, 'ASHEN EXILE', cx + 2, 52, '#3a1414', 5, 'center');
  drawTextS(ctx, 'ASHEN EXILE', cx, 50, '#e05a3a', 5, 'center');
  drawTextS(ctx, 'A GRIM TALE OF GEMS AND GRAVES', cx, 86, '#9a8f7a', 1, 'center');
  drawTextS(ctx, 'WASD - MOVE', cx, 120, '#c8b98a', 1, 'center');
  drawTextS(ctx, 'MOUSE - AIM AND ATTACK', cx, 130, '#c8b98a', 1, 'center');
  drawTextS(ctx, 'Q E R F 1 2 3 - SKILL GEMS', cx, 140, '#c8b98a', 1, 'center');
  drawTextS(ctx, 'SPACE - DASH      M - MUTE', cx, 150, '#c8b98a', 1, 'center');
  drawTextS(ctx, 'WALK OVER GEAR TO EQUIP IT', cx, 160, '#c8b98a', 1, 'center');
  drawTextS(ctx, 'G - GEAR TEST MENU', cx, 170, '#c8b98a', 1, 'center');
  drawTextS(ctx, 'SLAY THE DAMNED. TAKE THEIR GEMS AND THEIR ARMS.', cx, 184, '#8a806c', 1, 'center');
  if (Math.floor(G.time * 2) % 2 === 0) {
    drawTextS(ctx, 'CLICK TO BEGIN', cx, 200, '#ffd24a', 2, 'center');
  }
  drawCursor();
}

function drawDeadScreen() {
  ctx.fillStyle = 'rgba(10,4,6,0.6)';
  ctx.fillRect(0, 0, VIEW_W, VIEW_H);
  const cx = VIEW_W / 2;
  drawTextS(ctx, 'YOU HAVE DIED', cx + 2, 92, '#2a0808', 4, 'center');
  drawTextS(ctx, 'YOU HAVE DIED', cx, 90, '#c22a2a', 4, 'center');
  drawTextS(ctx, 'LEVEL ' + G.player.level + '  -  ' + G.kills + ' KILLS', cx, 126, '#c8b98a', 1, 'center');
  if (Math.floor(G.time * 2) % 2 === 0) {
    drawTextS(ctx, 'PRESS ENTER TO RESURRECT', cx, 150, '#ffd24a', 1, 'center');
  }
}

// --- debug helpers (?demo auto-plays for headless QA, ?sheets shows sprites) ---
const DEBUG_DEMO = location.search.indexOf('demo') >= 0;
const DEBUG_SHEETS = location.search.indexOf('sheets') >= 0;

function demoDrive() {
  const p = G.player;
  if (p.hp <= 0) return;
  // aim at nearest monster
  let best = null, bd = 1e9;
  for (const m of G.monsters) {
    if (m.dying >= 0) continue;
    const d = dist(p.x, p.y, m.x, m.y);
    if (d < bd) { bd = d; best = m; }
  }
  if (best) {
    const sx = sxOf(best.x, best.y), sy = syOf(best.x, best.y) - 10;
    INPUT.mx = sx; INPUT.my = sy;
  }
  // wander in a slow circle, cast a rotating skill slot
  INPUT.keys['w'] = Math.sin(G.time * 0.7) > 0;
  INPUT.keys['d'] = Math.cos(G.time * 0.7) > 0;
  INPUT.keys['s'] = Math.sin(G.time * 0.7) <= 0;
  INPUT.keys['a'] = Math.cos(G.time * 0.7) <= 0;
  if (G.time > (G._demoNext || 0)) {
    G._demoNext = G.time + 0.7;
    const filled = [];
    for (let i = 0; i < p.slots.length; i++) if (p.slots[i]) filled.push(i);
    tryCastSlot(pick(filled));
  }
}

function drawSheetDebug() {
  ctx.fillStyle = '#181622';
  ctx.fillRect(0, 0, VIEW_W, VIEW_H);
  const which = [SHEETS.player, SHEETS.zombie, SHEETS.skeleton];
  let x = 2;
  for (const s of which) {
    ctx.drawImage(s.img, x, 2 - Math.floor(G.time * 30) % Math.max(1, s.img.height - VIEW_H));
    x += s.img.width + 4;
  }
  ctx.drawImage(SHEETS.fx.explosion.img, x, 4);
  ctx.drawImage(SHEETS.fx.frostnova.img, x, 60);
  ctx.drawImage(SHEETS.fx.slamdust.img, x, 140);
}

// --- main loop -------------------------------------------------------------------
let lastT = 0;
function loop(t) {
  const dt = Math.min(0.05, (t - lastT) / 1000 || 0.016);
  lastT = t;
  G.shx = 0; G.shy = 0;

  if (DEBUG_SHEETS) {
    G.time += dt;
    drawSheetDebug();
    requestAnimationFrame(loop);
    return;
  }
  if (DEBUG_DEMO && G.state === 'play') demoDrive();

  if (G.state === 'play' || G.state === 'dead') {
    if (G.state === 'play') { if (!GEARMENU.open) update(dt); }   // menu freezes the world
    else G.time += dt;
    render();
  } else {
    // title: slow ambient pan over the world
    G.time += dt;
    G.cam.x = w2sx(G.player.x, G.player.y) + Math.sin(G.time * 0.1) * 40;
    G.cam.y = w2sy(G.player.x, G.player.y) + Math.cos(G.time * 0.13) * 20;
    render();
    drawTitle();
  }
  requestAnimationFrame(loop);
}

// --- boot -------------------------------------------------------------------------
buildSprites();
G.world = genWorld();
G.player = newPlayer();
G.cam.x = w2sx(G.player.x, G.player.y);
G.cam.y = w2sy(G.player.x, G.player.y);
for (let i = 0; i < 10; i++) spawnPack(rand(10, MAP_W - 10), rand(10, MAP_H - 10), false);

if (location.search.indexOf('auto') >= 0 || DEBUG_DEMO) startRun();

// ?warp=N — synchronously simulate N seconds (headless QA)
const warpMatch = location.search.match(/warp=(\d+)/);
if (warpMatch && G.state === 'play') {
  G.shx = 0; G.shy = 0;
  const steps = parseInt(warpMatch[1], 10) * 60;
  for (let i = 0; i < steps && G.state === 'play'; i++) {
    if (DEBUG_DEMO) demoDrive();
    update(1 / 60);
  }
}
requestAnimationFrame(loop);
