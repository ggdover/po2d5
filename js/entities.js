'use strict';
// ---------------------------------------------------------------------------
// entities.js — the exile (player), monsters + AI, rares, XP and loot drops
// ---------------------------------------------------------------------------

const SLOT_KEYS = [
  { label: 'LMB' }, { label: 'RMB' }, { label: 'Q', key: 'q' }, { label: 'E', key: 'e' },
  { label: 'R', key: 'r' }, { label: 'F', key: 'f' }, { label: '1', key: '1' },
  { label: '2', key: '2' }, { label: '3', key: '3' },
];

function xpFor(l) { return Math.round(35 * Math.pow(l, 1.35)); }

function newPlayer() {
  const p = {
    x: MAP_W / 2, y: MAP_H / 2, r: 0.35,
    hpBase: 110, hpMax: 110, hp: 110, manaBase: 70, manaMax: 70, mana: 70,
    level: 1, xp: 0,
    speedBase: 4.3, speed: 4.3,
    aim: 0, dir: 2,
    anim: 'idle', animT: 0, animDur: 1,
    lock: 0, cast: null,
    dash: 0, dashCd: 0, dvx: 0, dvy: 0, iframes: 0, hurtT: 0,
    slots: [{ id: 'strike', lvl: 1 }, null, null, null, null, null, null, null, null],
    gems: { strike: 1 },
    cds: {}, bv: null, trail: [], runT: 0,
    eq: starterEq(), eqMods: null, ammo: 0, reloadT: 0, pickupCd: 0,
  };
  recalcEq(p);
  return p;
}

function addGem(id) {
  const p = G.player, gem = GEMS[id];
  if (p.gems[id]) {
    p.gems[id]++;
    for (const s of p.slots) if (s && s.id === id) s.lvl = p.gems[id];
    msg(gem.name + ' RISES TO LEVEL ' + p.gems[id], gem.color);
  } else {
    p.gems[id] = 1;
    let placed = -1;
    for (let i = 1; i < p.slots.length; i++) {
      if (!p.slots[i]) { p.slots[i] = { id: id, lvl: 1 }; placed = i; break; }
    }
    msg('GEM ACQUIRED: ' + gem.name + (placed >= 0 ? ' (' + SLOT_KEYS[placed].label + ')' : ''), gem.color);
  }
  SFX.gem();
}

function grantXp(n) {
  const p = G.player;
  p.xp += n;
  while (p.xp >= xpFor(p.level)) {
    p.xp -= xpFor(p.level);
    p.level++;
    p.hpBase += 14; p.manaBase += 7;
    recalcEq(p);
    p.hp = p.hpMax; p.mana = p.manaMax;
    SFX.levelup();
    msg('YOU ARE NOW LEVEL ' + p.level, '#ffd24a');
    G.effects.push({ kind: 'levelup', x: p.x, y: p.y, t: 0, ttl: 0.9 });
    fxLight(p.x, p.y, 90, 'rgba(255,215,120,0.8)', 0.8);
  }
}

function damagePlayer(dmg) {
  const p = G.player;
  if (p.iframes > 0 || p.hp <= 0) return;
  p.hp -= dmg;
  p.iframes = 0.45;
  p.hurtT = 0.4;
  SFX.hurt();
  shake(3);
  addFx('blood', p.x, p.y, { z: 12 });
  if (p.hp <= 0) {
    p.hp = 0;
    SFX.die();
    addDecal('blood', p.x, p.y, 60);
    G.state = 'dead';
  }
}

// ---------------------------------------------------------------------------
// monsters
// ---------------------------------------------------------------------------

const MDEFS = {
  zombie:   { sheet: 'zombie',   hp: 34, dmg: 9,  spd: 1.15, aggro: 9,  atkRange: 1.05, atkCd: 1.5, xp: 9,  size: 0.4 },
  skeleton: { sheet: 'skeleton', hp: 24, dmg: 7,  spd: 2.3,  aggro: 10, atkRange: 1.1,  atkCd: 1.1, xp: 8,  size: 0.38 },
  archer:   { sheet: 'archer',   hp: 18, dmg: 6,  spd: 1.9,  aggro: 11, atkRange: 6.5,  atkCd: 1.9, xp: 8,  size: 0.38, ranged: 'arrow', kite: 4.2, pspd: 9 },
  cultist:  { sheet: 'cultist',  hp: 30, dmg: 11, spd: 1.5,  aggro: 11, atkRange: 7,    atkCd: 2.5, xp: 12, size: 0.4,  ranged: 'cultbolt', kite: 3.2, pspd: 5.5, caster: true },
  bloater:  { sheet: 'bloater',  hp: 16, dmg: 26, spd: 2.7,  aggro: 12, atkRange: 0.9,  atkCd: 9,   xp: 7,  size: 0.45, exploder: true },
};

const RARE_PRE = ['GRUK', 'MOR', 'VAAL', 'KOR', 'ASH', 'THUL', 'BREK', 'NUL', 'OROK', 'ZUL'];
const RARE_SUF = ['THE UNDYING', 'FLESHRENDER', 'OF THE ABYSS', 'GRAVEBORN', 'THE HOLLOW',
                  'ASHBRINGER', 'THE MAD', 'SOULTAKER', 'CORPSEMAKER', 'THE WRETCHED'];

function monsterHpScale() { return 1 + 0.16 * (G.player.level - 1); }

function spawnMonster(type, x, y, rare) {
  const def = MDEFS[type];
  const m = {
    type: type, def: def, x: x, y: y, r: def.size,
    hp: Math.round(def.hp * monsterHpScale() * (rare ? 4.5 : 1)),
    dmg: def.dmg * (rare ? 1.6 : 1),
    spd: def.spd * rand(0.9, 1.1),
    size: def.size * (rare ? 1.35 : 1),
    scale: rare ? 1.35 : 1,
    rare: !!rare,
    name: rare ? pick(RARE_PRE) + ' ' + pick(RARE_SUF) : null,
    rareCol: rare ? pick(['#ffd24a', '#7fb8ff', '#c86bff']) : null,
    anim: 'idle', animT: rand(0, 9), atkT: -1, cd: rand(0, 1),
    flash: 0, chill: 0, shock: 0, ignite: 0, igniteDps: 0, stun: 0,
    kx: 0, ky: 0, dying: -1, aggroed: false, dir: randi(0, 7),
    wanderA: rand(0, TAU), wanderT: rand(1, 3), igniteTick: 0,
  };
  m.hpMax = m.hp;
  G.monsters.push(m);
  return m;
}

function spawnPack(cx, cy, deep) {
  const kind = pick(['zombies', 'skeletons', 'archers', 'cultist', 'bloaters']);
  let list = [];
  if (kind === 'zombies') for (let i = 0; i < randi(4, 7); i++) list.push('zombie');
  if (kind === 'skeletons') for (let i = 0; i < randi(3, 5); i++) list.push('skeleton');
  if (kind === 'archers') { for (let i = 0; i < randi(2, 3); i++) list.push('archer'); for (let i = 0; i < 2; i++) list.push('skeleton'); }
  if (kind === 'cultist') { for (let i = 0; i < randi(1, 2); i++) list.push('cultist'); for (let i = 0; i < 3; i++) list.push('zombie'); }
  if (kind === 'bloaters') for (let i = 0; i < randi(3, 6); i++) list.push('bloater');
  const rareIdx = chance(deep ? 0.22 : 0.12) ? randi(0, list.length - 1) : -1;
  list.forEach(function (t, i) {
    let x = cx + rand(-1.8, 1.8), y = cy + rand(-1.8, 1.8);
    let tries = 0;
    while (blocked(x, y, 0.4) && tries++ < 20) { x = cx + rand(-2.5, 2.5); y = cy + rand(-2.5, 2.5); }
    if (tries >= 20) return;
    spawnMonster(t, x, y, i === rareIdx && t !== 'bloater');
  });
}

function killMonster(m) {
  if (m.dying >= 0) return;
  m.dying = 0;
  G.kills++;
  SFX.mdie();
  grantXp(m.def.xp * (m.rare ? 5 : 1));
  addDecal('blood', m.x, m.y, 45);
  for (let i = 0; i < 7; i++) {
    G.particles.push({
      x: m.x, y: m.y, z: 8, vx: rand(-2, 2), vy: rand(-2, 2), vz: rand(2, 7),
      grav: 22, col: pick(['#a02828', '#6e1a1a', '#4a1212']), ttl: rand(0.4, 0.8), size: randi(1, 2),
    });
  }
  if (m.def.exploder) {
    fireballBoom(m.x, m.y, 12, 1.5);
    if (dist(m.x, m.y, G.player.x, G.player.y) < 1.5 + G.player.r) damagePlayer(m.dmg);
    aoeMonsters(m.x, m.y, 1.5, 14, {});
  }
  dropLoot(m);
  if (m.rare) msg(m.name + ' HAS BEEN SLAIN', m.rareCol);
}

function dropLoot(m) {
  if (m.rare || chance(0.045)) dropGem(m.x + rand(-0.4, 0.4), m.y + rand(-0.4, 0.4));
  if (m.rare && chance(0.5)) dropGem(m.x + rand(-0.7, 0.7), m.y + rand(-0.7, 0.7));
  if (m.rare || chance(0.055)) dropItem(m.x + rand(-0.5, 0.5), m.y + rand(-0.5, 0.5), rollItem());
  if (chance(m.rare ? 0.9 : 0.13)) G.drops.push({ kind: 'hporb', x: m.x + rand(-0.5, 0.5), y: m.y + rand(-0.5, 0.5), t: 0 });
  if (chance(m.rare ? 0.9 : 0.11)) G.drops.push({ kind: 'mporb', x: m.x + rand(-0.5, 0.5), y: m.y + rand(-0.5, 0.5), t: 0 });
}

function dropItem(x, y, item) {
  if (!item) return null;
  const d = { kind: 'item', item: item, x: x, y: y, t: 0, grace: 0.6 };
  G.drops.push(d);
  return d;
}

function dropGem(x, y) {
  // weight unowned gems 3x so builds diversify, like finding new tech
  const p = G.player;
  const weighted = [];
  for (const id of GEM_DROP_POOL) {
    const w = p.gems[id] ? 1 : 3;
    for (let i = 0; i < w; i++) weighted.push(id);
  }
  const id = pick(weighted);
  G.drops.push({ kind: 'gem', gem: id, x: x, y: y, t: 0 });
}

// ---------------------------------------------------------------------------
// monster update
// ---------------------------------------------------------------------------

function updateMonster(m, dt) {
  if (m.dying >= 0) { m.dying += dt; return; }
  const p = G.player;
  m.flash = Math.max(0, m.flash - dt);
  m.chill = Math.max(0, m.chill - dt);
  m.shock = Math.max(0, m.shock - dt);
  m.stun = Math.max(0, m.stun - dt);
  m.animT += dt;

  // ignite damage-over-time
  if (m.ignite > 0) {
    m.ignite -= dt;
    m.igniteTick -= dt;
    if (m.igniteTick <= 0) {
      m.igniteTick = 0.5;
      m.hp -= m.igniteDps * 0.5;
      addText(m.x, m.y, Math.round(m.igniteDps * 0.5), '#ff9a3c');
      if (m.hp <= 0) { killMonster(m); return; }
    }
  }

  // knockback decay
  if (Math.abs(m.kx) > 0.05 || Math.abs(m.ky) > 0.05) {
    tryMove(m, m.kx * dt, m.ky * dt);
    m.kx *= Math.pow(0.002, dt); m.ky *= Math.pow(0.002, dt);
  }

  if (m.stun > 0 || p.hp <= 0) { if (m.atkT < 0) m.anim = 'idle'; return; }

  const d = dist(m.x, m.y, p.x, p.y);
  if (!m.aggroed && d < m.def.aggro) m.aggroed = true;

  const speedMul = m.chill > 0 ? 0.45 : 1;
  const wa = Math.atan2(p.y - m.y, p.x - m.x);

  // mid-attack: resolve damage/projectile at strike frame
  if (m.atkT >= 0) {
    m.atkT += dt;
    const sheet = SHEETS[m.def.sheet];
    const aDef = sheet.anims[m.anim] || sheet.anims.attack;
    const dur = aDef.frames / aDef.fps;
    if (!m.struck && m.atkT >= dur * 0.55) {
      m.struck = true;
      if (m.def.ranged) {
        SFX.shoot();
        const aim = Math.atan2(p.y - m.y, p.x - m.x);
        spawnProj({
          x: m.x + Math.cos(aim) * 0.5, y: m.y + Math.sin(aim) * 0.5,
          vx: Math.cos(aim) * m.def.pspd, vy: Math.sin(aim) * m.def.pspd,
          r: 0.25, ttl: 2.2, dmg: Math.round(m.dmg), friendly: false,
          sheet: m.def.ranged, light: m.def.caster ? 'rgba(180,100,255,0.5)' : null,
        });
      } else if (d < m.def.atkRange + 0.5) {
        damagePlayer(Math.round(m.dmg));
      }
    }
    if (m.atkT >= dur) { m.atkT = -1; m.struck = false; m.anim = 'idle'; }
    else return;
  }

  if (m.aggroed) {
    m.dir = dirIndex(wa);
    if (m.def.exploder && d < 0.95) { killMonster(m); return; }

    const wantAttack = m.def.ranged
      ? (d < m.def.atkRange && d > (m.def.kite - 1))
      : (d < m.def.atkRange);
    m.cd -= dt;
    if (wantAttack && m.cd <= 0 && !m.def.exploder) {
      m.cd = m.def.atkCd * rand(0.9, 1.2);
      m.anim = m.def.caster ? 'cast' : 'attack';
      m.atkT = 0; m.struck = false; m.animT = 0;
      return;
    }

    // movement: chase, or kite away if ranged and too close
    let mx = Math.cos(wa), my = Math.sin(wa);
    if (m.def.ranged && d < m.def.kite) { mx = -mx; my = -my; }
    else if (m.def.ranged && d < m.def.atkRange) { mx = 0; my = 0; }

    // separation from other monsters
    let sx = 0, sy = 0;
    for (const o of G.monsters) {
      if (o === m || o.dying >= 0) continue;
      const dd = dist(m.x, m.y, o.x, o.y);
      if (dd < 0.8 && dd > 0.001) { sx += (m.x - o.x) / dd; sy += (m.y - o.y) / dd; }
    }
    mx += sx * 0.5; my += sy * 0.5;
    const nv = norm(mx, my);
    if (nv[0] || nv[1]) {
      tryMove(m, nv[0] * m.spd * speedMul * dt, nv[1] * m.spd * speedMul * dt);
      m.anim = 'run';
    } else m.anim = 'idle';
  } else {
    // aimless wandering
    m.wanderT -= dt;
    if (m.wanderT <= 0) { m.wanderT = rand(1.5, 4); m.wanderA = rand(0, TAU); m.wanderMove = chance(0.5); }
    if (m.wanderMove) {
      tryMove(m, Math.cos(m.wanderA) * m.spd * 0.3 * dt, Math.sin(m.wanderA) * m.spd * 0.3 * dt);
      m.dir = dirIndex(m.wanderA);
      m.anim = 'run';
    } else m.anim = 'idle';
  }
}

function updateMonsters(dt) {
  for (let i = G.monsters.length - 1; i >= 0; i--) {
    const m = G.monsters[i];
    updateMonster(m, dt);
    if (m.dying >= 0.5) G.monsters.splice(i, 1);
  }
}
