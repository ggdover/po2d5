'use strict';
// ---------------------------------------------------------------------------
// skills.js — skill gems (Path of Exile inspired), projectiles, damage,
// status ailments (ignite / chill / shock) and the loot drop pool.
// ---------------------------------------------------------------------------

function gemDmg(base, lvl) {
  const spell = G.player.eqMods ? G.player.eqMods.spell : 1;
  return base * (1 + 0.18 * (lvl - 1)) * (1 + 0.07 * (G.player.level - 1)) * spell;
}

// weapon attacks scale off the weapon, not the spell modifier
function wpnDmg(w, lvl) {
  const m = G.player.eqMods ? G.player.eqMods.dmg : 1;
  return w.dmg * (1 + 0.18 * (lvl - 1)) * (1 + 0.07 * (G.player.level - 1)) * m;
}

const GEMS = {
  strike: {
    name: 'DEFAULT ATTACK', color: '#c8cdd6', mana: 0, ct: 0.34, cd: 0.05,
    anim: 'melee', hitFrac: 0.5, noDrop: true,
    desc: 'A RELIABLE SWING OF STEEL',
    // the equipped weapon decides what this actually does
    fire: function (p, c) {
      const w = weaponOf(p);
      if (w.proj) {
        SFX[w.class === 'crossbow' ? 'xbow' : 'bowshot']();
        const a = Math.atan2(c.ay - p.y, c.ax - p.x);
        spawnProj({
          x: p.x + Math.cos(a) * 0.5, y: p.y + Math.sin(a) * 0.5,
          vx: Math.cos(a) * w.pspd, vy: Math.sin(a) * w.pspd,
          r: 0.26, ttl: 1.5, dmg: wpnDmg(w, c.lvl), pierce: w.pierce || 0, friendly: true,
          sheet: w.proj, hitFx: 'spark', light: w.glow ? 'rgba(180,140,255,0.4)' : null,
        });
        if (w.ammo) p.ammo = Math.max(0, p.ammo - 1);
        if (w.class === 'crossbow') shake(1.2);
      } else {
        SFX.swing();
        meleeCone(p, c, w.range, w.arc, wpnDmg(w, c.lvl), { knock: w.knock || 1.2, stun: w.stun });
      }
    },
  },
  fireball: {
    name: 'FIREBALL', color: '#ff6a3c', mana: 12, ct: 0.42, cd: 0.1,
    anim: 'cast', hitFrac: 0.6,
    desc: 'HURLS AN EXPLODING ORB OF FLAME',
    fire: function (p, c) {
      SFX.fireball();
      const a = Math.atan2(c.ay - p.y, c.ax - p.x);
      spawnProj({
        x: p.x + Math.cos(a) * 0.5, y: p.y + Math.sin(a) * 0.5,
        vx: Math.cos(a) * 8.5, vy: Math.sin(a) * 8.5,
        r: 0.3, ttl: 1.6, dmg: gemDmg(20, c.lvl), pierce: 0, friendly: true,
        sheet: 'fireball', light: 'rgba(255,150,60,0.6)',
        onEnd: function (pr) { fireballBoom(pr.x, pr.y, gemDmg(16, c.lvl), 1.4); },
        onHit: function (pr) { fireballBoom(pr.x, pr.y, gemDmg(16, c.lvl), 1.4); },
      });
    },
  },
  frostbolt: {
    name: 'FROSTBOLT', color: '#6ad8ff', mana: 9, ct: 0.38, cd: 0.12,
    anim: 'cast', hitFrac: 0.6,
    desc: 'A SLOW SHARD OF ICE THAT PIERCES AND CHILLS',
    fire: function (p, c) {
      SFX.frost();
      const a = Math.atan2(c.ay - p.y, c.ax - p.x);
      spawnProj({
        x: p.x + Math.cos(a) * 0.5, y: p.y + Math.sin(a) * 0.5,
        vx: Math.cos(a) * 5.2, vy: Math.sin(a) * 5.2,
        r: 0.32, ttl: 2.2, dmg: gemDmg(15, c.lvl), pierce: 99, friendly: true,
        sheet: 'frostbolt', light: 'rgba(100,200,255,0.5)', chill: 2.2,
        hitFx: 'frostspark',
      });
    },
  },
  icenova: {
    name: 'ICE NOVA', color: '#8ae8ff', mana: 15, ct: 0.5, cd: 1.1,
    anim: 'cast', hitFrac: 0.55,
    desc: 'A RING OF FROST ERUPTS AROUND YOU',
    fire: function (p, c) {
      SFX.frost(); SFX.explosion();
      addFx('frostnova', p.x, p.y, { z: 0 });
      fxLight(p.x, p.y, 80, 'rgba(120,210,255,0.7)', 0.4);
      aoeMonsters(p.x, p.y, 3.4, gemDmg(19, c.lvl), { chill: 2.6, hitFx: 'frostspark' });
      shake(3);
    },
  },
  arc: {
    name: 'ARC', color: '#ffe66a', mana: 11, ct: 0.4, cd: 0.15,
    anim: 'cast', hitFrac: 0.55,
    desc: 'LIGHTNING CHAINS BETWEEN YOUR FOES',
    fire: function (p, c) {
      SFX.arc();
      let target = null, best = 1e9;
      for (const m of G.monsters) {
        if (m.dying >= 0) continue;
        if (dist(p.x, p.y, m.x, m.y) > 9) continue;
        const d = dist(c.ax, c.ay, m.x, m.y);
        if (d < best) { best = d; target = m; }
      }
      const pts = [[p.x, p.y]];
      if (target) {
        const hitset = new Set();
        let cur = target;
        for (let j = 0; j < 5 && cur; j++) {
          pts.push([cur.x, cur.y]);
          hitset.add(cur);
          hitMonster(cur, gemDmg(13, c.lvl), { shock: 3, hitFx: 'shockspark' });
          let nxt = null, nb = 1e9;
          for (const m of G.monsters) {
            if (m.dying >= 0 || hitset.has(m)) continue;
            const d = dist(cur.x, cur.y, m.x, m.y);
            if (d < 3.6 && d < nb) { nb = d; nxt = m; }
          }
          cur = nxt;
        }
      } else {
        pts.push([c.ax, c.ay]);
        addFx('shockspark', c.ax, c.ay, { z: 6 });
      }
      G.effects.push({ kind: 'arc', pts: pts, t: 0, ttl: 0.22, seed: (Math.random() * 1e9) | 0 });
      fxLight(p.x, p.y, 60, 'rgba(255,235,130,0.6)', 0.2);
    },
  },
  groundslam: {
    name: 'GROUND SLAM', color: '#e0784a', mana: 10, ct: 0.55, cd: 0.55,
    anim: 'slam', hitFrac: 0.58,
    desc: 'SHATTER THE EARTH AROUND YOU',
    fire: function (p, c) {
      SFX.slam();
      addFx('slamdust', p.x, p.y, { z: 0 });
      addDecal('crack', p.x, p.y, 25);
      aoeMonsters(p.x, p.y, 2.9, gemDmg(30, c.lvl), { knock: 2.6, stun: 0.55 });
      shake(6);
      fxLight(p.x, p.y, 50, 'rgba(230,170,90,0.4)', 0.25);
    },
  },
  knives: {
    name: 'ETHEREAL KNIVES', color: '#8ae06a', mana: 11, ct: 0.36, cd: 0.3,
    anim: 'cast', hitFrac: 0.55,
    desc: 'FIRES A FAN OF SPECTRAL BLADES',
    fire: function (p, c) {
      SFX.knives();
      const a0 = Math.atan2(c.ay - p.y, c.ax - p.x);
      for (let i = -3; i <= 3; i++) {
        const a = a0 + i * 0.155;
        spawnProj({
          x: p.x + Math.cos(a) * 0.5, y: p.y + Math.sin(a) * 0.5,
          vx: Math.cos(a) * 11, vy: Math.sin(a) * 11,
          r: 0.22, ttl: 0.62, dmg: gemDmg(9, c.lvl), pierce: 2, friendly: true,
          sheet: 'knife', hitFx: 'spark',
        });
      }
    },
  },
  firestorm: {
    name: 'FIRESTORM', color: '#ff8a2a', mana: 22, ct: 0.6, cd: 3.6,
    anim: 'cast', hitFrac: 0.6,
    desc: 'CALLS A RAIN OF METEORS FROM THE SKY',
    fire: function (p, c) {
      SFX.cast();
      const tx = c.ax, ty = c.ay, lvl = c.lvl;
      for (let i = 0; i < 12; i++) {
        addTimer(i * 0.18 + rand(0, 0.08), function () {
          const mx = tx + rand(-1.8, 1.8), my = ty + rand(-1.8, 1.8);
          G.effects.push({ kind: 'meteor', x: mx, y: my, t: 0, ttl: 0.38 });
          addTimer(0.38, function () {
            SFX.meteor();
            addFx('explosion', mx, my, { z: 0 });
            addDecal('scorch', mx, my, 18);
            aoeMonsters(mx, my, 1.1, gemDmg(13, lvl), { ignite: gemDmg(4, lvl) });
            fxLight(mx, my, 46, 'rgba(255,150,60,0.7)', 0.3);
            shake(1.5);
          });
        });
      }
    },
  },
  bladevortex: {
    name: 'BLADE VORTEX', color: '#b0e07a', mana: 16, ct: 0.4, cd: 0.7,
    anim: 'cast', hitFrac: 0.5,
    desc: 'BLADES ORBIT YOU, SHREDDING ALL NEARBY',
    fire: function (p, c) {
      SFX.knives();
      p.bv = { until: G.time + 6, lvl: c.lvl, tickAt: G.time, ang: p.bv ? p.bv.ang : 0 };
      msg('BLADE VORTEX SURROUNDS YOU', '#b0e07a');
    },
  },
};

const GEM_DROP_POOL = Object.keys(GEMS).filter(function (id) { return !GEMS[id].noDrop; });

// ---------------------------------------------------------------------------
// combat helpers
// ---------------------------------------------------------------------------

function meleeCone(p, c, range, halfArc, dmg, opts) {
  const a0 = Math.atan2(c.ay - p.y, c.ax - p.x);
  let hitAny = false;
  for (const m of G.monsters) {
    if (m.dying >= 0) continue;
    const d = dist(p.x, p.y, m.x, m.y);
    if (d > range + (m.size || 0.4)) continue;
    const am = Math.atan2(m.y - p.y, m.x - p.x);
    if (Math.abs(angDiff(am, a0)) > halfArc) continue;
    hitMonster(m, dmg, opts);
    hitAny = true;
  }
  if (hitAny) SFX.hit();
}

function aoeMonsters(x, y, r, dmg, opts) {
  for (const m of G.monsters) {
    if (m.dying >= 0) continue;
    if (dist(x, y, m.x, m.y) <= r + (m.size || 0.4)) {
      const o = Object.assign({}, opts);
      if (opts && opts.knock) {
        const nv = norm(m.x - x, m.y - y);
        o.knockVec = [nv[0] * opts.knock, nv[1] * opts.knock];
      }
      hitMonster(m, dmg, o);
    }
  }
}

function fireballBoom(x, y, dmg, r) {
  SFX.explosion();
  addFx('explosion', x, y, { z: 4 });
  addDecal('scorch', x, y, 20);
  aoeMonsters(x, y, r, dmg, { ignite: dmg * 0.25 });
  fxLight(x, y, 60, 'rgba(255,150,60,0.8)', 0.35);
  shake(2.5);
}

function hitMonster(m, dmg, opts) {
  opts = opts || {};
  if (m.dying >= 0) return;
  let crit = chance(0.1);
  if (m.shock > 0) dmg *= 1.35;
  if (crit) dmg *= 1.8;
  dmg = Math.max(1, Math.round(dmg));
  m.hp -= dmg;
  m.flash = 0.13;
  m.aggroed = true;
  addText(m.x, m.y, dmg, crit ? '#ffd24a' : '#e8e0c8', crit);
  addFx(opts.hitFx || 'blood', m.x + rand(-0.15, 0.15), m.y + rand(-0.15, 0.15), { z: 12 });
  if (opts.chill) { m.chill = Math.max(m.chill, opts.chill); }
  if (opts.shock) { m.shock = Math.max(m.shock, opts.shock); }
  if (opts.ignite) { m.ignite = 2.5; m.igniteDps = opts.ignite; }
  if (opts.stun) { m.stun = Math.max(m.stun, opts.stun); }
  if (opts.knockVec) { m.kx += opts.knockVec[0] * 3; m.ky += opts.knockVec[1] * 3; }
  else if (opts.knock) {
    const nv = norm(m.x - G.player.x, m.y - G.player.y);
    m.kx += nv[0] * opts.knock * 3; m.ky += nv[1] * opts.knock * 3;
  }
  if (m.hp <= 0) killMonster(m);
}

// ---------------------------------------------------------------------------
// projectiles
// ---------------------------------------------------------------------------

function spawnProj(o) {
  o.t = 0;
  o.hitSet = new Set();
  G.projectiles.push(o);
}

function updateProjectiles(dt) {
  for (let i = G.projectiles.length - 1; i >= 0; i--) {
    const p = G.projectiles[i];
    p.t += dt;
    p.x += p.vx * dt; p.y += p.vy * dt;
    let dead = false;
    if (p.t >= p.ttl) {
      if (p.onEnd) p.onEnd(p);
      dead = true;
    } else if (blocked(p.x, p.y, 0.05)) {
      if (p.onEnd) p.onEnd(p);
      dead = true;
    } else if (p.friendly) {
      for (const m of G.monsters) {
        if (m.dying >= 0 || p.hitSet.has(m)) continue;
        if (dist(p.x, p.y, m.x, m.y) < p.r + (m.size || 0.4)) {
          p.hitSet.add(m);
          hitMonster(m, p.dmg, { chill: p.chill, hitFx: p.hitFx });
          if (p.onHit) { p.onHit(p, m); dead = true; break; }
          if (p.pierce > 0) { p.pierce--; }
          else { dead = true; break; }
        }
      }
    } else {
      const pl = G.player;
      if (pl.hp > 0 && dist(p.x, p.y, pl.x, pl.y) < p.r + pl.r) {
        damagePlayer(p.dmg);
        dead = true;
      }
    }
    if (dead) G.projectiles.splice(i, 1);
  }
}

// ---------------------------------------------------------------------------
// effects list helpers
// ---------------------------------------------------------------------------

function addFx(sheetName, wx, wy, opts) {
  opts = opts || {};
  G.effects.push({
    kind: 'sheet', sheet: SHEETS.fx[sheetName], x: wx, y: wy,
    z: opts.z || 0, t: 0, scale: opts.scale || 1, rot: opts.rot || 0,
  });
}

function updateEffects(dt) {
  for (let i = G.effects.length - 1; i >= 0; i--) {
    const e = G.effects[i];
    e.t += dt;
    if (e.kind === 'sheet') {
      const a = e.sheet.anims.a;
      if (e.t * a.fps >= a.frames) G.effects.splice(i, 1);
    } else if (e.t >= e.ttl) {
      if (e.kind === 'meteor') { /* impact handled by timer */ }
      G.effects.splice(i, 1);
    }
  }
}
