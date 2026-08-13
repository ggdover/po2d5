'use strict';
// ---------------------------------------------------------------------------
// world.js — map generation: a ruined graveyard-plateau in perpetual dusk.
// Tiles, props (with collision + torch lights), and blocking queries.
// ---------------------------------------------------------------------------

const MAP_W = 72, MAP_H = 72;

function genWorld() {
  const W = MAP_W, H = MAP_H;
  const tiles = new Uint8Array(W * H);
  const rnd = mulberry32((Math.random() * 1e9) | 0);
  const props = [];

  // base variation (variants 0..5)
  for (let i = 0; i < W * H; i++) {
    const r = rnd();
    tiles[i] = r < 0.55 ? 0 : 1 + Math.floor(rnd() * 5);
  }
  // moss blobs (variants 6..7)
  for (let b = 0; b < 34; b++) {
    const cx = rnd() * W, cy = rnd() * H, r = 2 + rnd() * 4;
    for (let y = Math.max(0, cy - r) | 0; y < Math.min(H, cy + r); y++) {
      for (let x = Math.max(0, cx - r) | 0; x < Math.min(W, cx + r); x++) {
        if ((x - cx) * (x - cx) + (y - cy) * (y - cy) < r * r && rnd() < 0.7) {
          tiles[y * W + x] = 6 + Math.floor(rnd() * 2);
        }
      }
    }
  }

  const cx0 = W / 2, cy0 = H / 2;
  function clearOfSpawn(x, y, d) { return dist(x, y, cx0, cy0) > d; }
  function addProp(type, x, y) {
    const def = SHEETS.props[type];
    if (!def) return;
    props.push({ type: type, x: x, y: y, r: def.r, def: def, flick: rnd() * 10 });
  }

  // ruin sites
  const sites = [];
  for (let s = 0; s < 9; s++) {
    let px2 = 0, py2 = 0, ok = false, tries = 0;
    while (!ok && tries++ < 60) {
      px2 = 8 + rnd() * (W - 16); py2 = 8 + rnd() * (H - 16);
      ok = clearOfSpawn(px2, py2, 9);
      for (const st of sites) if (dist(px2, py2, st[0], st[1]) < 13) ok = false;
    }
    if (!ok) continue;
    sites.push([px2, py2]);
    const kind = pick(['circle', 'graveyard', 'grove', 'circle', 'graveyard']);
    if (kind === 'circle') {
      const n = 4 + Math.floor(rnd() * 3), rr = 2.5 + rnd() * 1.5;
      for (let i = 0; i < n; i++) {
        const a = (i / n) * TAU + rnd() * 0.4;
        addProp(rnd() < 0.55 ? 'pillar' : 'pillarBroken',
                px2 + Math.cos(a) * rr, py2 + Math.sin(a) * rr);
      }
      addProp('torch', px2 + rnd() * 2 - 1, py2 + rnd() * 2 - 1);
      if (rnd() < 0.6) addProp('bones', px2 + rnd() * 3 - 1.5, py2 + rnd() * 3 - 1.5);
    } else if (kind === 'graveyard') {
      const n = 5 + Math.floor(rnd() * 5);
      for (let i = 0; i < n; i++) {
        addProp('grave', px2 + (i % 3) * 1.6 + rnd() * 0.6 - 3, py2 + Math.floor(i / 3) * 1.7 + rnd() * 0.6 - 2);
      }
      addProp('bones', px2 + rnd() * 4 - 2, py2 + 2 + rnd());
      if (rnd() < 0.7) addProp('torch', px2 - 2.2, py2 - 2.2);
      // blood-stained ground near graves
      for (let i = 0; i < 4; i++) {
        const tx = Math.floor(px2 + rnd() * 6 - 3), ty = Math.floor(py2 + rnd() * 6 - 3);
        if (tx >= 0 && ty >= 0 && tx < W && ty < H) tiles[ty * W + tx] = 8 + Math.floor(rnd() * 2);
      }
    } else {
      const n = 3 + Math.floor(rnd() * 3);
      for (let i = 0; i < n; i++) addProp('tree', px2 + rnd() * 6 - 3, py2 + rnd() * 6 - 3);
      if (rnd() < 0.5) addProp('shroom', px2 + rnd() * 4 - 2, py2 + rnd() * 4 - 2);
    }
  }

  // scattered clutter
  for (let i = 0; i < 46; i++) {
    const x = 3 + rnd() * (W - 6), y = 3 + rnd() * (H - 6);
    if (!clearOfSpawn(x, y, 5)) continue;
    addProp(pick(['rock', 'bones', 'rock', 'shroom', 'bones', 'grave']), x, y);
  }
  // lone torches to navigate by
  for (let i = 0; i < 22; i++) {
    const x = 4 + rnd() * (W - 8), y = 4 + rnd() * (H - 8);
    if (!clearOfSpawn(x, y, 5)) continue;
    addProp('torch', x, y);
  }
  // random blood stains
  for (let i = 0; i < 30; i++) {
    tiles[(Math.floor(rnd() * H)) * W + Math.floor(rnd() * W)] = 8 + Math.floor(rnd() * 2);
  }

  const solids = props.filter(function (p) { return p.r > 0; });
  const lights = props.filter(function (p) { return p.def.light; });

  return { W: W, H: H, tiles: tiles, props: props, solids: solids, lights: lights };
}

function blocked(x, y, r) {
  const w = G.world;
  if (x < 1.4 + r || y < 1.4 + r || x > w.W - 1.4 - r || y > w.H - 1.4 - r) return true;
  for (let i = 0; i < w.solids.length; i++) {
    const p = w.solids[i];
    const dx = x - p.x, dy = y - p.y, rr = r + p.r;
    if (dx * dx + dy * dy < rr * rr) return true;
  }
  return false;
}

// slide movement: try full move, then each axis
function tryMove(e, dx, dy) {
  if (!blocked(e.x + dx, e.y + dy, e.r)) { e.x += dx; e.y += dy; return true; }
  let moved = false;
  if (!blocked(e.x + dx, e.y, e.r)) { e.x += dx; moved = true; }
  if (!blocked(e.x, e.y + dy, e.r)) { e.y += dy; moved = true; }
  return moved;
}

function addDecal(kind, x, y, ttl) {
  const set = SHEETS.decals[kind];
  const d = Array.isArray(set) ? pick(set) : set;
  G.decals.push({ img: d.img, ax: d.ax, ay: d.ay, x: x, y: y, ttl: ttl || 30, max: ttl || 30 });
  if (G.decals.length > 90) G.decals.shift();
}
