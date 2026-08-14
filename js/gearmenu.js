'use strict';
// ---------------------------------------------------------------------------
// gearmenu.js — debug/test menu (press G). Lists every modular component in the
// game — helms, body armour, weapons — and drops the one you click at the
// player's feet, then closes. The world is frozen while it is open so you can
// browse without being eaten.
// ---------------------------------------------------------------------------

const GEARMENU = { open: false, cells: null, hover: -1 };

const GM_COL_X = [10, 164, 318];
const GM_COL_W = 148;
const GM_TOP = 42;
const GM_ROW_H = 16;
const GM_HEAD_H = 12;

// one flat cell list, laid out once — the item set never changes at runtime
function gearMenuLayout() {
  if (GEARMENU.cells) return GEARMENU.cells;
  const cells = [], heads = [];
  const bySlot = { helm: [], body: [], weapon: [] };
  for (const id in ITEMS) bySlot[ITEMS[id].slot].push(ITEMS[id]);

  function column(col, y, title, items) {
    if (title) { heads.push({ col: col, y: y, t: title }); y += GM_HEAD_H; }
    for (const it of items) {
      cells.push({ item: it, x: GM_COL_X[col], y: y, w: GM_COL_W, h: GM_ROW_H });
      y += GM_ROW_H;
    }
    return y;
  }

  let y0 = column(0, GM_TOP, 'HELMETS', bySlot.helm);
  column(0, y0 + 6, 'BODY ARMOUR', bySlot.body);
  const half = Math.ceil(bySlot.weapon.length / 2);
  column(1, GM_TOP, 'WEAPONS', bySlot.weapon.slice(0, half));
  column(2, GM_TOP, ' ', bySlot.weapon.slice(half));

  GEARMENU.heads = heads;
  GEARMENU.cells = cells;
  return cells;
}

function gearMenuToggle() {
  if (G.state !== 'play') return;
  GEARMENU.open = !GEARMENU.open;
  if (GEARMENU.open) { gearMenuLayout(); INPUT.mb = {}; INPUT.keys = {}; }
}

function gearMenuCellAt(mx, my) {
  const cells = gearMenuLayout();
  for (let i = 0; i < cells.length; i++) {
    const c = cells[i];
    if (mx >= c.x && mx < c.x + c.w && my >= c.y && my < c.y + c.h) return i;
  }
  return -1;
}

// drop it just in front of the player so it is visible and one step away
function gearMenuDrop(item) {
  const p = G.player;
  let x = p.x + Math.cos(p.aim) * 1.2, y = p.y + Math.sin(p.aim) * 1.2;
  if (blocked(x, y, 0.3)) { x = p.x; y = p.y; }
  const d = dropItem(x, y, item);
  if (d) d.grace = 0.3;
  SFX.pickup();
  msg('DROPPED: ' + item.name, TIER_COL[item.tier]);
}

function gearMenuClick(mx, my) {
  const i = gearMenuCellAt(mx, my);
  if (i < 0) return;
  gearMenuDrop(gearMenuLayout()[i].item);
  GEARMENU.open = false;
}

function drawGearMenu() {
  if (!GEARMENU.open) return;
  const cells = gearMenuLayout(), p = G.player;
  GEARMENU.hover = gearMenuCellAt(INPUT.mx, INPUT.my);

  ctx.fillStyle = 'rgba(5,4,9,0.93)';
  ctx.fillRect(0, 0, VIEW_W, VIEW_H);
  ctx.strokeStyle = '#3a3446'; ctx.lineWidth = 1;
  ctx.strokeRect(4.5, 4.5, VIEW_W - 9, VIEW_H - 9);

  drawTextS(ctx, 'GEAR TEST MENU', VIEW_W / 2, 10, '#ffd24a', 2, 'center');
  drawTextS(ctx, 'CLICK AN ITEM TO DROP IT - G OR ESC TO CLOSE', VIEW_W / 2, 26, '#8a806c', 1, 'center');

  const hv = GEARMENU.hover >= 0 ? cells[GEARMENU.hover].item : null;
  if (hv) drawTextS(ctx, gearMenuStats(hv), VIEW_W / 2, 34, '#9a8f7a', 1, 'center');

  for (const h of GEARMENU.heads) {
    drawTextS(ctx, h.t, GM_COL_X[h.col], h.y, '#c8a05a', 1, 'left');
    ctx.fillStyle = '#3a3446';
    ctx.fillRect(GM_COL_X[h.col], h.y + 7, GM_COL_W, 1);
  }

  for (let i = 0; i < cells.length; i++) {
    const c = cells[i], it = c.item;
    const equipped = p && p.eq[it.slot] === it;
    const hot = i === GEARMENU.hover;

    if (hot) {
      ctx.fillStyle = 'rgba(200,160,90,0.18)';
      ctx.fillRect(c.x, c.y, c.w, c.h);
      ctx.strokeStyle = '#c8a05a'; ctx.lineWidth = 1;
      ctx.strokeRect(c.x + 0.5, c.y + 0.5, c.w - 1, c.h - 1);
    }

    // icon well
    ctx.fillStyle = '#0c0a14';
    ctx.fillRect(c.x + 1, c.y + 1, 14, 14);
    const ic = bakeItemIcon(it);
    ctx.drawImage(ic.img, c.x, c.y);
    if (equipped) {
      ctx.strokeStyle = '#ffd24a'; ctx.lineWidth = 1;
      ctx.strokeRect(c.x + 0.5, c.y + 0.5, 14, 14);
    }

    drawTextS(ctx, it.name, c.x + 19, c.y + 5, hot ? '#f0e8d8' : TIER_COL[it.tier], 1, 'left');
  }
}

// terse one-liner so a click is an informed one
function gearMenuStats(it) {
  const parts = [];
  if (it.slot === 'weapon') {
    parts.push(String(it.class).toUpperCase());
    parts.push(it.dmg + ' DMG');
    if (it.ammo) parts.push(it.ammo + ' AMMO');
  }
  const m = it.mods || {};
  if (m.life) parts.push('+' + m.life + ' LIFE');
  if (m.mana) parts.push('+' + m.mana + ' MANA');
  if (m.dmg) parts.push('DMG X' + m.dmg);
  if (m.spell) parts.push('SPELL X' + m.spell);
  if (m.speed) parts.push('SPEED X' + m.speed);
  return parts.join('  -  ');
}
