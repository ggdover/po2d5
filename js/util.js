'use strict';
// ---------------------------------------------------------------------------
// util.js — math helpers, isometric transforms, global game state, pixel font
// ---------------------------------------------------------------------------

const TAU = Math.PI * 2;
const VIEW_W = 480, VIEW_H = 270;

const G = {
  state: 'title',            // title | play | dead
  time: 0,
  monsters: [], projectiles: [], effects: [], decals: [], texts: [],
  drops: [], particles: [], timers: [], fxLights: [],
  cam: { x: 0, y: 0, shake: 0 },
  kills: 0, msgs: [],
  player: null, world: null,
};

function clamp(v, a, b) { return v < a ? a : v > b ? b : v; }
function lerp(a, b, t) { return a + (b - a) * t; }
function rand(a, b) { if (a === undefined) { a = 0; b = 1; } if (b === undefined) { b = a; a = 0; } return a + Math.random() * (b - a); }
function randi(a, b) { return Math.floor(rand(a, b + 1)); }
function pick(arr) { return arr[Math.floor(Math.random() * arr.length)]; }
function chance(p) { return Math.random() < p; }
function dist(x1, y1, x2, y2) { const dx = x2 - x1, dy = y2 - y1; return Math.sqrt(dx * dx + dy * dy); }
function norm(x, y) { const l = Math.sqrt(x * x + y * y); return l > 1e-5 ? [x / l, y / l] : [0, 0]; }
function angDiff(a, b) { let d = (a - b) % TAU; if (d > Math.PI) d -= TAU; if (d < -Math.PI) d += TAU; return d; }

function mulberry32(seed) {
  let a = seed >>> 0;
  return function () {
    a |= 0; a = (a + 0x6D2B79F5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// --- isometric transforms (world units are tiles) -------------------------
function w2sx(wx, wy) { return (wx - wy) * 16; }
function w2sy(wx, wy) { return (wx + wy) * 8; }
function s2wx(sx, sy) { return sx / 32 + sy / 16; }
function s2wy(sx, sy) { return sy / 16 - sx / 32; }

// facing helpers: 8 directions indexed by world angle (0 = world +x)
function dirIndex(worldAngle) { return ((Math.round(worldAngle / (TAU / 8)) % 8) + 8) % 8; }
// screen-space unit facing vector for a direction index
function dirVec(d) {
  const wa = d * TAU / 8;
  let vx = Math.cos(wa) - Math.sin(wa);
  let vy = (Math.cos(wa) + Math.sin(wa)) * 0.5;
  const l = Math.sqrt(vx * vx + vy * vy) || 1;
  return [vx / l, vy / l];
}
// screen-space unit vector of an arbitrary world-space vector
function screenDir(wx, wy) {
  const vx = wx - wy, vy = (wx + wy) * 0.5;
  const l = Math.sqrt(vx * vx + vy * vy) || 1;
  return [vx / l, vy / l];
}

// --- shared combat/UI helpers ----------------------------------------------
function msg(t, col) { G.msgs.push({ t: String(t), col: col || '#c8b98a', ttl: 4.5 }); if (G.msgs.length > 5) G.msgs.shift(); }
function addText(wx, wy, txt, col, big) { G.texts.push({ x: wx, y: wy, txt: String(txt), col: col || '#e8e0c8', t: 0, big: !!big }); }
function addTimer(delay, fn) { G.timers.push({ at: G.time + delay, fn: fn }); }
function shake(amt) { G.cam.shake = Math.max(G.cam.shake, amt); }
function fxLight(wx, wy, r, col, ttl) { G.fxLights.push({ x: wx, y: wy, r: r, col: col, ttl: ttl, max: ttl }); }

function shadeColor(hex, mult) {
  const n = parseInt(hex.slice(1), 16);
  let r = (n >> 16) & 255, g = (n >> 8) & 255, b = n & 255;
  r = clamp(Math.round(r * mult), 0, 255); g = clamp(Math.round(g * mult), 0, 255); b = clamp(Math.round(b * mult), 0, 255);
  return '#' + ((1 << 24) + (r << 16) + (g << 8) + b).toString(16).slice(1);
}

// --- 3x5 pixel font ---------------------------------------------------------
const FONT = {
  'A': [2,5,7,5,5], 'B': [6,5,6,5,6], 'C': [3,4,4,4,3], 'D': [6,5,5,5,6], 'E': [7,4,6,4,7],
  'F': [7,4,6,4,4], 'G': [3,4,5,5,3], 'H': [5,5,7,5,5], 'I': [7,2,2,2,7], 'J': [1,1,1,5,2],
  'K': [5,5,6,5,5], 'L': [4,4,4,4,7], 'M': [5,7,5,5,5], 'N': [7,5,5,5,5], 'O': [7,5,5,5,7],
  'P': [6,5,6,4,4], 'Q': [7,5,5,7,1], 'R': [6,5,6,5,5], 'S': [3,4,2,1,6], 'T': [7,2,2,2,2],
  'U': [5,5,5,5,7], 'V': [5,5,5,5,2], 'W': [5,5,5,7,5], 'X': [5,5,2,5,5], 'Y': [5,5,2,2,2],
  'Z': [7,1,2,4,7],
  '0': [7,5,5,5,7], '1': [2,6,2,2,7], '2': [6,1,2,4,7], '3': [7,1,3,1,7], '4': [5,5,7,1,1],
  '5': [7,4,6,1,6], '6': [3,4,7,5,7], '7': [7,1,2,2,2], '8': [7,5,7,5,7], '9': [7,5,7,1,6],
  ' ': [0,0,0,0,0], '-': [0,0,7,0,0], '.': [0,0,0,0,2], ':': [0,2,0,2,0], '!': [2,2,2,0,2],
  '+': [0,2,7,2,0], '/': [1,1,2,4,4], '%': [5,1,2,4,5], "'": [2,2,0,0,0], ',': [0,0,0,2,4],
  '?': [6,1,2,0,2], '(': [1,2,2,2,1], ')': [4,2,2,2,4],
};

function textW(txt, scale) { scale = scale || 1; return String(txt).length * 4 * scale - scale; }

function drawText(g, txt, x, y, color, scale, align) {
  scale = scale || 1;
  txt = String(txt).toUpperCase();
  const w = textW(txt, scale);
  if (align === 'center') x -= Math.floor(w / 2);
  else if (align === 'right') x -= w;
  x = Math.round(x); y = Math.round(y);
  g.fillStyle = color;
  for (let i = 0; i < txt.length; i++) {
    const gl = FONT[txt[i]];
    if (gl) {
      for (let r = 0; r < 5; r++) {
        const row = gl[r];
        for (let c = 0; c < 3; c++) {
          if (row & (4 >> c)) g.fillRect(x + c * scale, y + r * scale, scale, scale);
        }
      }
    }
    x += 4 * scale;
  }
}

// drop-shadowed text (reads well over the world)
function drawTextS(g, txt, x, y, color, scale, align) {
  drawText(g, txt, x + (scale || 1), y + (scale || 1), '#0a0810', scale, align);
  drawText(g, txt, x, y, color, scale, align);
}
