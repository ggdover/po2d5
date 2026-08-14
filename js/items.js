'use strict';
// ---------------------------------------------------------------------------
// items.js — modular gear. Every item carries its stats AND the pixel-art
// parameters the sprite baker draws it with, so equipping an item re-bakes the
// player sheet and the character visibly changes.
// ---------------------------------------------------------------------------

const ITEMS = {};
const ITEM_POOL = { helm: [], body: [], weapon: [] };
const TIER_COL = ['#a8a08c', '#7fb8ff', '#ffd24a'];

function defItem(id, o) {
  o.id = id;
  ITEMS[id] = o;
  if (!o.starter) ITEM_POOL[o.slot].push(o);
  return o;
}

// ---------------------------------------------------------------------------
// weapons — `class` drives both the silhouette and the attack animation:
//   sword | axe | mace | staff : two-handed swing (melee cone)
//   bow                        : draw, hold, release
//   crossbow                   : snap shot with recoil, reload after `ammo` shots
// `len` is the haft; `head` is the mass on the end of it (how far an axe bit or
// mace ball reaches past the haft, in pixels), so the rarer, harder-hitting
// versions of a class are visibly heavier to swing rather than just recoloured.
// ---------------------------------------------------------------------------

function defWeapon(id, o) {
  o.slot = 'weapon';
  if (o.hitFrac === undefined) o.hitFrac = o.proj ? 0.5 : 0.52;
  if (o.range === undefined) o.range = 1.9;
  if (o.arc === undefined) o.arc = 1.2;
  return defItem(id, o);
}

// two-handed swords — quick, wide arc
defWeapon('sword_worn', {
  class: 'sword', name: 'WORN GREATSWORD', tier: 0, starter: true,
  len: 10, steel: '#b8c2cd', edge: '#f0f6ff', wood: '#4a4038', trim: '#a07a40',
  dmg: 13, ct: 0.34, knock: 1.2,
});
defWeapon('sword_ash', {
  class: 'sword', name: 'ASHSTEEL GREATSWORD', tier: 1,
  len: 12, steel: '#c8d2dd', edge: '#ffffff', wood: '#3a3038', trim: '#c8a05a',
  dmg: 18, ct: 0.34, knock: 1.4, mods: { dmg: 1.05 },
});
defWeapon('sword_vaal', {
  class: 'sword', name: 'VAAL BLADE', tier: 2,
  len: 13, steel: '#d8c2e8', edge: '#ffe0ff', wood: '#2a1828', trim: '#c86bff', glow: '#c86bff',
  dmg: 24, ct: 0.32, knock: 1.5, mods: { dmg: 1.12, spell: 1.1 },
});

// axes — slower, hit harder, narrower arc
defWeapon('axe_rusted', {
  class: 'axe', name: 'RUSTED WOODAXE', tier: 0,
  len: 10, head: 4, steel: '#8a7a6a', edge: '#c8bca8', wood: '#6b4a2a', trim: '#4a3a24',
  dmg: 19, ct: 0.44, arc: 1.0, knock: 1.8,
});
defWeapon('axe_reaver', {
  class: 'axe', name: 'REAVER GREATAXE', tier: 1,
  len: 12, head: 5, steel: '#b0bac6', edge: '#eef4ff', wood: '#4a3524', trim: '#8a6a3a',
  dmg: 26, ct: 0.46, arc: 1.05, knock: 2.2, mods: { dmg: 1.08 },
});
defWeapon('axe_carnage', {
  class: 'axe', name: 'CARNAGE CLEAVER', tier: 2,
  len: 13, head: 6, steel: '#c8b0a8', edge: '#ffd8d0', wood: '#3a2018', trim: '#a83232', glow: '#e05a3a',
  dmg: 34, ct: 0.46, arc: 1.1, knock: 2.6, mods: { dmg: 1.15 },
});

// maces — heavy, stunning
defWeapon('mace_bone', {
  class: 'mace', name: 'BONE MAUL', tier: 0,
  len: 10, head: 4, steel: '#cfc7b2', edge: '#efe8d4', wood: '#5a5040', trim: '#8e8672',
  dmg: 21, ct: 0.48, range: 1.7, arc: 1.1, knock: 2.2, stun: 0.25,
});
defWeapon('mace_star', {
  class: 'mace', name: 'MORNING STAR', tier: 1,
  len: 11, head: 5, steel: '#a8b2be', edge: '#e8f0f8', wood: '#4a3a2a', trim: '#8a6a3a',
  dmg: 28, ct: 0.5, range: 1.8, arc: 1.1, knock: 2.6, stun: 0.35, mods: { dmg: 1.06 },
});
defWeapon('mace_doom', {
  class: 'mace', name: 'DOOMBRINGER MAUL', tier: 2,
  len: 12, head: 6, steel: '#b8a8c8', edge: '#f0e0ff', wood: '#2c2438', trim: '#ffd24a', glow: '#ffd24a',
  dmg: 38, ct: 0.52, range: 1.8, arc: 1.15, knock: 3.2, stun: 0.5, mods: { dmg: 1.1 },
});

// staves — weak swing, strong spells
defWeapon('staff_oak', {
  class: 'staff', name: 'OAKEN STAFF', tier: 0,
  len: 13, steel: '#8a7a5a', edge: '#c8b88a', wood: '#6b4a2a', trim: '#8a6a3a', glow: '#bfe6ff',
  dmg: 10, ct: 0.36, range: 1.9, arc: 1.3, mods: { spell: 1.18, mana: 20 },
});
defWeapon('staff_soul', {
  class: 'staff', name: 'SOULFIRE STAFF', tier: 1,
  len: 14, steel: '#9a8fa8', edge: '#d8c8f0', wood: '#463250', trim: '#c86bff', glow: '#c86bff',
  dmg: 13, ct: 0.36, range: 2.0, arc: 1.3, mods: { spell: 1.32, mana: 34 },
});
defWeapon('staff_void', {
  class: 'staff', name: 'VOIDCALLER STAFF', tier: 2,
  len: 15, steel: '#8fa8c8', edge: '#d0eaff', wood: '#20304a', trim: '#6ad8ff', glow: '#6ad8ff',
  dmg: 16, ct: 0.34, range: 2.0, arc: 1.35, mods: { spell: 1.5, mana: 50 },
});

// bows — draw and release, piercing arrows
defWeapon('bow_hunting', {
  class: 'bow', name: 'HUNTING BOW', tier: 0,
  len: 12, wood: '#6b4a2a', steel: '#c8c8b8', edge: '#e8e8d8', trim: '#8a6a3a',
  dmg: 16, ct: 0.46, hitFrac: 0.5, proj: 'arrow', pspd: 13, pierce: 1,
});
defWeapon('bow_yew', {
  class: 'bow', name: 'YEW LONGBOW', tier: 1,
  len: 14, wood: '#4a6b2a', steel: '#d8d8c8', edge: '#f0f0e0', trim: '#8a6a3a',
  dmg: 23, ct: 0.44, hitFrac: 0.5, proj: 'arrow', pspd: 15, pierce: 2, mods: { dmg: 1.06 },
});
defWeapon('bow_storm', {
  class: 'bow', name: 'STORMRIDER BOW', tier: 2,
  len: 15, wood: '#2a4a6b', steel: '#9be8ff', edge: '#eafcff', trim: '#6ad8ff', glow: '#6ad8ff',
  dmg: 30, ct: 0.4, hitFrac: 0.5, proj: 'arrow', pspd: 18, pierce: 3, mods: { dmg: 1.12, speed: 1.06 },
});

// crossbows — hard-hitting snap shots, then a reload
defWeapon('xbow_light', {
  class: 'crossbow', name: 'LIGHT CROSSBOW', tier: 0,
  len: 11, wood: '#6b4a2a', steel: '#a8b2be', edge: '#e8f0f8', trim: '#8a6a3a',
  dmg: 26, ct: 0.3, hitFrac: 0.3, proj: 'bolt', pspd: 19, pierce: 1,
  ammo: 3, reload: 0.85,
});
defWeapon('xbow_siege', {
  class: 'crossbow', name: 'SIEGE CROSSBOW', tier: 1,
  len: 13, wood: '#4a3524', steel: '#b8c2cd', edge: '#f0f6ff', trim: '#c8a05a',
  dmg: 38, ct: 0.32, hitFrac: 0.3, proj: 'bolt', pspd: 21, pierce: 2,
  ammo: 3, reload: 1.0, mods: { dmg: 1.08 },
});
defWeapon('xbow_widow', {
  class: 'crossbow', name: 'WIDOWMAKER', tier: 2,
  len: 14, wood: '#2a1c2a', steel: '#c8b0d8', edge: '#f8e8ff', trim: '#c86bff', glow: '#c86bff',
  dmg: 52, ct: 0.3, hitFrac: 0.28, proj: 'bolt', pspd: 24, pierce: 3,
  ammo: 4, reload: 1.0, mods: { dmg: 1.15 },
});

// ---------------------------------------------------------------------------
// helms — `shape` picks the silhouette, `pal` recolours the head
// ---------------------------------------------------------------------------

defItem('helm_hood', {
  slot: 'helm', shape: 'hood', name: 'TATTERED HOOD', tier: 0, starter: true,
  pal: { hood: '#2c3050', hoodD: '#1d2038' },
});
defItem('helm_cap', {
  slot: 'helm', shape: 'cap', name: 'LEATHER CAP', tier: 0,
  pal: { hood: '#5a4632', hoodD: '#3a2c1e' }, mods: { life: 8 },
});
defItem('helm_iron', {
  slot: 'helm', shape: 'helm', name: 'IRON SALLET', tier: 0,
  pal: { hood: '#8a929e', hoodD: '#5a626e' }, mods: { life: 16 },
});
defItem('helm_horned', {
  slot: 'helm', shape: 'horned', name: 'HORNED WARHELM', tier: 1,
  pal: { hood: '#7a828e', hoodD: '#4a525e' }, mods: { life: 26, dmg: 1.04 },
});
defItem('helm_great', {
  slot: 'helm', shape: 'great', name: 'GREAT HELM', tier: 1,
  pal: { hood: '#9aa4b0', hoodD: '#646c78' }, mods: { life: 34 },
});
defItem('helm_crown', {
  slot: 'helm', shape: 'crown', name: 'CROWN OF THE FALLEN', tier: 2,
  pal: { hood: '#3a2c50', hoodD: '#241a34', eyes: '#ffd24a' },
  mods: { life: 30, spell: 1.15, mana: 20 },
});

// ---------------------------------------------------------------------------
// body armour — `style` adds pauldrons/plating, `pal` recolours the torso
// ---------------------------------------------------------------------------

defItem('body_rags', {
  slot: 'body', style: 'rags', name: 'EXILE RAGS', tier: 0, starter: true,
  pal: { cloth: '#39405e', clothD: '#252a44', sleeve: '#333a56', belt: '#6b4f2a', trim: '#a07a40' },
});
defItem('body_leather', {
  slot: 'body', style: 'leather', name: 'BOILED LEATHERS', tier: 0,
  pal: { cloth: '#5a4632', clothD: '#3d2f22', sleeve: '#4a3a2a', belt: '#2a2018', trim: '#8a6a3a' },
  mods: { life: 18, speed: 1.03 },
});
defItem('body_mail', {
  slot: 'body', style: 'mail', name: 'RINGMAIL HAUBERK', tier: 0,
  pal: { cloth: '#4a5060', clothD: '#33384a', sleeve: '#3f4454', belt: '#3a2e20', trim: '#9aa4b0' },
  mods: { life: 30 },
});
defItem('body_plate', {
  slot: 'body', style: 'plate', name: 'CRUSADER PLATE', tier: 1,
  pal: { cloth: '#6a7383', clothD: '#464e5e', sleeve: '#565f6f', belt: '#3a2e20', trim: '#c8a05a' },
  mods: { life: 55, speed: 0.94 },
});
defItem('body_robe', {
  slot: 'body', style: 'robe', robe: true, name: 'OCCULTIST ROBE', tier: 1,
  pal: { cloth: '#3c2438', clothD: '#2a1828', sleeve: '#332030', belt: '#2a1828', trim: '#7a3a5a' },
  mods: { life: 10, spell: 1.22, mana: 28 },
});
defItem('body_vaal', {
  slot: 'body', style: 'plate', name: 'VAAL REGALIA', tier: 2,
  pal: { cloth: '#5a2a3a', clothD: '#3a1826', sleeve: '#4a2230', belt: '#2a1018', trim: '#ffd24a' },
  mods: { life: 70, dmg: 1.08, spell: 1.12 },
});

// ---------------------------------------------------------------------------
// equipping
// ---------------------------------------------------------------------------

function starterEq() {
  return { helm: ITEMS.helm_hood, body: ITEMS.body_rags, weapon: ITEMS.sword_worn };
}

function weaponOf(p) { return p.eq.weapon; }

// gear bonuses fold into one multiplier set the rest of the game reads
function recalcEq(p) {
  const m = { dmg: 1, spell: 1, speed: 1, life: 0, mana: 0 };
  for (const slot in p.eq) {
    const it = p.eq[slot];
    if (!it || !it.mods) continue;
    for (const k in it.mods) {
      if (k === 'life' || k === 'mana') m[k] += it.mods[k];
      else m[k] *= it.mods[k];
    }
  }
  p.eqMods = m;
  const ratio = p.hpMax ? clamp(p.hp / p.hpMax, 0, 1) : 1;
  p.hpMax = Math.round(p.hpBase + m.life);
  p.manaMax = Math.round(p.manaBase + m.mana);
  p.hp = Math.max(1, Math.round(p.hpMax * ratio));
  p.mana = Math.min(p.mana, p.manaMax);
  p.speed = p.speedBase * m.speed;
  const w = weaponOf(p);
  p.ammo = w.ammo || 0;
  p.reloadT = 0;
}

// returns the item that came off, so the caller can drop it back on the ground
function equipItem(p, item) {
  const prev = p.eq[item.slot];
  if (prev === item) return null;
  p.eq[item.slot] = item;
  recalcEq(p);
  return prev;
}

function rollItem() {
  const lv = G.player ? G.player.level : 1;
  const r = Math.random();
  const tier = r < 0.08 + lv * 0.015 ? 2 : (r < 0.42 + lv * 0.02 ? 1 : 0);
  const slot = pick(['weapon', 'weapon', 'helm', 'body']);
  let pool = ITEM_POOL[slot].filter(function (it) { return it.tier === tier; });
  if (!pool.length) pool = ITEM_POOL[slot];
  return pick(pool);
}
