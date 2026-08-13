'use strict';
// ---------------------------------------------------------------------------
// sprites.js — all pixel art is baked procedurally into spritesheets at boot.
// Characters are drawn by a parametric pixel-skeleton (head/torso/arms/legs)
// so run, attack, cast, slam and dash cycles animate naturally in 8 directions.
// ---------------------------------------------------------------------------

const SHEETS = { fx: {}, props: {}, tiles: [], icons: {}, gems: {} };
const OUTLINE_COL = '#0b0a13';

function mkc(w, h) {
  const c = document.createElement('canvas'); c.width = w; c.height = h;
  const g = c.getContext('2d'); g.imageSmoothingEnabled = false;
  return [c, g];
}
function P(g, x, y, col, w, h) { g.fillStyle = col; g.fillRect(Math.round(x), Math.round(y), w || 1, h || 1); }
function pline(g, x0, y0, x1, y1, col, th) {
  th = th || 1;
  const n = Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0), 1) | 0;
  for (let i = 0; i <= n; i++) {
    P(g, x0 + (x1 - x0) * i / n - (th - 1) / 2, y0 + (y1 - y0) * i / n - (th - 1) / 2, col, th, th);
  }
}
function fillCircle(g, cx, cy, r, col) {
  for (let y = Math.floor(-r); y <= r; y++) for (let x = Math.floor(-r); x <= r; x++)
    if (x * x + y * y <= r * r + 0.4) P(g, cx + x, cy + y, col);
}
function fillEllipseP(g, cx, cy, rx, ry, col) {
  for (let y = Math.floor(-ry); y <= ry; y++) for (let x = Math.floor(-rx); x <= rx; x++)
    if ((x * x) / (rx * rx) + (y * y) / (ry * ry) <= 1.02) P(g, cx + x, cy + y, col);
}
function outlineCanvas(c, col) {
  col = col || OUTLINE_COL;
  const g = c.getContext('2d');
  const w = c.width, h = c.height;
  const d = g.getImageData(0, 0, w, h).data;
  function solid(x, y) { return x >= 0 && y >= 0 && x < w && y < h && d[(y * w + x) * 4 + 3] > 40; }
  g.fillStyle = col;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    if (d[(y * w + x) * 4 + 3] <= 40 &&
        (solid(x - 1, y) || solid(x + 1, y) || solid(x, y - 1) || solid(x, y + 1))) {
      g.fillRect(x, y, 1, 1);
    }
  }
}

// ============================================================================
// ACTORS — parametric pixel humanoid
// ============================================================================

const ACTOR_DEFS = {
  player: {
    kind: 'player', weapon: 'sword', wlen: 10,
    pal: { cloth: '#39405e', clothD: '#252a44', hood: '#2c3050', hoodD: '#1d2038',
           pants: '#2a2438', boots: '#241f2e', skin: '#c19a6b', sleeve: '#333a56',
           belt: '#6b4f2a', trim: '#a07a40', eyes: '#7ff3ff', scarf: '#a83232',
           steel: '#c8d2dd', glow: '#bfe6ff', face: '#141126', smear: '#cfe8ff' },
  },
  zombie: {
    hunch: true, armsForward: true,
    pal: { cloth: '#4a4238', clothD: '#332e26', hood: '#7d8f5f', hoodD: '#5a6a44',
           pants: '#3a3630', boots: '#2a2620', skin: '#7d8f5f', sleeve: '#7d8f5f',
           trim: '#5a3030', eyes: '#d8e84a', face: '#3d4a2c' },
  },
  skeleton: {
    weapon: 'sword', wlen: 8,
    pal: { cloth: '#5a5f6e', clothD: '#3d4150', hood: '#d6cdb4', hoodD: '#a29a83',
           pants: '#cfc7b2', boots: '#a29a83', skin: '#d6cdb4', sleeve: '#cfc7b2',
           trim: '#6e5a3a', eyes: '#ff6a4a', face: '#242020', steel: '#9aa4b0', smear: '#c8d2dd' },
  },
  archer: {
    weapon: 'bow',
    pal: { cloth: '#454a3a', clothD: '#2f332a', hood: '#3a4032', hoodD: '#282c22',
           pants: '#b8b09a', boots: '#8e8672', skin: '#d6cdb4', sleeve: '#cfc7b2',
           trim: '#6e5a3a', eyes: '#ffb03c', face: '#1c1c16', wood: '#6b4a2a' },
  },
  cultist: {
    robe: true, caster: true,
    pal: { cloth: '#3c2438', clothD: '#2a1828', hood: '#3c2438', hoodD: '#281424',
           pants: '#2a1828', boots: '#2a1828', skin: '#9a8f9a', sleeve: '#332030',
           trim: '#7a3a5a', eyes: '#c86bff', face: '#191022', glow: '#c86bff' },
  },
};

const ANIM_SETS = {
  player: [['idle', 4, 6, true], ['run', 8, 14, true], ['melee', 5, 16, false],
           ['cast', 5, 12, false], ['slam', 6, 12, false], ['dash', 3, 18, false]],
  monster: [['idle', 4, 5, true], ['run', 6, 9, true], ['attack', 5, 9, false], ['cast', 5, 8, false]],
};

function actorPose(def, anim, t, f, nf) {
  const p = { feet: [[0, 0], [0, 0]], hands: [{ fwd: 0, side: 1, up: 3.5 }, { fwd: 0, side: 1, up: 3.5 }],
              bob: 0, crouch: 0, lean: 0, blade: null, smear: 0, glow: 0, yOff: 0,
              scarf: t * TAU, stream: 0 };
  const sword = def.weapon === 'sword';
  // Blade poses are expressed against the guard stance that drawActorFrame builds:
  // the sword carried upright in front of the chest, tip high and tilted forward.
  //   sw   rotation off the guard angle (+ swings forward and down)
  //   fwd  how far ahead of the chest the hilt sits
  //   side offset toward the sword-hand side (0 = on the body's centre line)
  //   rise how high the hilt is carried
  //   two  both fists on the grip
  function blade(sw, fwd, side, rise, two) { return { sw: sw, fwd: fwd, side: side, rise: rise, two: two }; }
  function bothHands(h) { p.hands = [h, h]; }   // whichever hand is free takes this pose

  if (anim === 'idle') {
    const br = Math.sin(t * TAU);
    p.bob = Math.round(br * 0.9);
    // carried two-handed, centred in front of the chest
    if (sword) p.blade = blade(br * 0.06, 3.2, 0, br * 0.4, true);
    if (def.armsForward) p.hands = [{ fwd: 3, side: 0.5, up: 5.5 }, { fwd: 3.5, side: 0.5, up: 5 }];
  } else if (anim === 'run') {
    const ph = t * TAU, spd = def.hunch ? 0.8 : 1;
    p.feet[0] = [Math.sin(ph) * 3 * spd, Math.max(0, Math.cos(ph)) * 2];
    p.feet[1] = [Math.sin(ph + Math.PI) * 3 * spd, Math.max(0, Math.cos(ph + Math.PI)) * 2];
    p.bob = -Math.abs(Math.sin(ph)) * 1.4;
    p.lean = 1.5;
    if (def.armsForward) {
      p.hands = [{ fwd: 3 + Math.sin(ph) * 0.8, side: 0.5, up: 5.5 }, { fwd: 3.5 - Math.sin(ph) * 0.8, side: 0.5, up: 5 }];
    } else {
      p.hands = [{ fwd: Math.sin(ph + Math.PI) * 2.4, side: 1, up: 4 }, { fwd: Math.sin(ph) * 2.4, side: 1, up: 4 }];
    }
    // blade stays up in front, riding the stride
    if (sword) p.blade = blade(Math.sin(ph) * 0.1, 3.0, 0.2, 0.3 - Math.abs(Math.sin(ph)) * 0.6, true);
  } else if (anim === 'melee' || anim === 'attack') {
    if (sword) {
      // guard -> cock back over the shoulder -> chop down through the front -> settle back to guard
      const sw = [-0.55, -1.05, 1.95, 2.75, 0.5];
      const fwd = [1.2, 0.6, 4.2, 4.0, 3.2];
      const sid = [0.8, 1.2, 0.4, 0, 0.2];
      const rise = [1.6, 2.6, 0.8, 0.5, 0.4];
      const lean = [-1, -1.5, 2.5, 1.5, 0.5], smr = [0, 0, 1, 0.4, 0];
      p.blade = blade(sw[f], fwd[f], sid[f], rise[f], true);
      p.lean = lean[f]; p.smear = smr[f];
    } else if (def.weapon === 'bow') {
      p.hands[0] = { fwd: 4, side: 0, up: 5 };                    // bow arm
      const pull = [1, 0.5, 0, 3.5, 3][f];                        // draw then release
      p.hands[1] = { fwd: pull, side: 0.5, up: 5 };
      p.lean = 1;
    } else { // claw / lunge
      const fw = [-1, -2, 4.5, 3.5, 1][f];
      p.hands = [{ fwd: fw, side: 0.6, up: 5.5 }, { fwd: fw + 0.5, side: 0.6, up: 5 }];
      p.lean = [-1, -2, 3, 2, 0.5][f];
    }
  } else if (anim === 'cast') {
    const gl = [0.5, 0.9, 1.3, 1.6, 0][f];
    const fw = [1, 2, 3, 4.5, 3][f];
    p.glow = gl;
    p.hands = [{ fwd: fw - 0.5, side: 0.3, up: 6 }, { fwd: fw, side: 0.3, up: 6.5 }];
    p.lean = f >= 3 ? 1.5 : -0.5;
    // sword arm keeps the guard, the free hand channels the spell
    if (sword) {
      const sw = [-0.12, -0.22, -0.3, -0.1, 0][f];
      p.blade = blade(sw, [3.0, 2.8, 2.6, 3.6, 3.4][f], [1.0, 1.2, 1.4, 0.8, 0.8][f], [0.4, 0.9, 1.2, 0.2, 0][f]);
      bothHands({ fwd: fw, side: 0.3, up: 6.5 });
    }
  } else if (anim === 'slam') {
    const yOff = [-2, -5, -4, 0, 0, 0], cr = [0, 0, 0, 3, 2, 1];
    const smr = [0, 0, 0, 1, 0.4, 0];
    p.yOff = yOff[f]; p.crouch = cr[f]; p.smear = smr[f];
    // guard -> raise overhead -> drive the tip into the ground in front
    if (sword) {
      const sw = [-0.4, -0.7, -0.85, 2.1, 2.5, 0.6];
      p.blade = blade(sw[f], [1.2, 0.6, 0.3, 3.6, 3.2, 3.0][f],
                      [0.4, 0.6, 0.8, 0.2, 0, 0.4][f], [2.5, 4, 5, 1, 0.5, 0.5][f], true);
    }
    p.hands[0] = { fwd: 1.5, side: -0.5, up: f >= 3 ? 2 : 6 };
    p.hands[1] = p.hands[0];
    p.lean = f >= 3 ? 2 : 0;
  } else if (anim === 'dash') {
    p.lean = 4; p.stream = 1;
    p.feet = [[-3, 1], [-2, 0.5]];
    p.hands = [{ fwd: -2, side: 1, up: 5 }, { fwd: -2.5, side: 1, up: 5 }];
    p.bob = -1;
    // blade tucked back along the body, still upright
    if (sword) p.blade = blade([-0.45, -0.55, -0.4][f], [0.8, 0.5, 1.0][f], 0.6, [1, 1.3, 0.9][f], true);
  }
  return p;
}

function drawActorFrame(g, ax0, ay0, fx, fy, p, def) {
  const pal = def.pal;
  const rx = -fy, ry = fx;
  const ay = ay0 + (p.yOff || 0), ax = ax0;
  const crouch = p.crouch || 0, bob = p.bob || 0;
  const hunch = def.hunch ? 2 : 0;
  const hipY = ay - 8 + crouch;
  const shY = ay - 13 + crouch + bob + hunch;
  const cx = ax + fx * (p.lean || 0);
  const towards = fy > 0.15;
  const nearSide = ry >= 0 ? 1 : -1;
  const hx = Math.round(cx + fx * 1.5), hy = Math.round(shY - 4 + hunch * 0.5);   // head centre

  // -- arm solver ------------------------------------------------------------
  function handPos(h, s) {
    const sx = cx + rx * 3 * s, sy = shY + 1 + ry * 3 * s;
    if (h.abs) return [h.abs[0], h.abs[1], sx, sy];
    return [sx + fx * h.fwd + rx * (h.side || 0) * s,
            sy + fy * h.fwd + ry * (h.side || 0) * s + (7 - (h.up === undefined ? 3.5 : h.up)),
            sx, sy];
  }
  const hands = [p.hands[0], p.hands[1]];
  function drawArm(s) {
    const h = hands[s < 0 ? 0 : 1];
    const hp = handPos(h, s);
    pline(g, hp[2], hp[3], hp[0], hp[1], pal.sleeve || pal.cloth, 1);
    P(g, hp[0], hp[1], pal.skin);
    return hp;
  }

  // -- sword ------------------------------------------------------------------
  // The guard is an absolute screen angle (tip up, leaning toward the facing);
  // every animation is a rotation off it, so the pose reads the same in all 8 dirs.
  const bl = def.weapon === 'sword' ? p.blade : null;
  const len = def.wlen || 8;
  const behind = fy < -0.15;              // facing away, so the blade is on the far side
  let wang = 0, hiltX = 0, hiltY = 0, swingSign = 1;
  if (bl) {
    const swordSide = nearSide;
    // Which way this facing works on screen: the blade leans off vertical toward
    // the facing and swings the same way. Due N/S there is no screen-forward to
    // lean into, so use the sword-hand side — dead vertical would run the blade
    // straight down the face. Lean and swing must share a sign, or the wind-up
    // compounds with the lean instead of rotating out of it.
    const leanSgn = Math.abs(fx) > 0.05 ? (fx > 0 ? 1 : -1) : (rx * swordSide >= 0 ? 1 : -1);
    wang = -Math.PI / 2 + (0.45 + bl.sw) * leanSgn;
    swingSign = bl.sw * leanSgn >= 0 ? 1 : -1;    // which way the trail lags
    hiltX = cx + fx * bl.fwd + rx * bl.side * swordSide;
    hiltY = shY + 3 - bl.rise + fy * bl.fwd * 0.5;
    // The lean clears the head on its own in every direction but due S, where the
    // blade rises dead centre. Nudge only that case, and only sideways-on-screen:
    // shoving the hilt along the iso perpendicular would park it behind the body.
    if (!behind && Math.abs(bl.sw) < 0.7 && Math.abs(fx) < 0.3) {
      const headX = cx + fx * 1.5, headY = shY - 4 + hunch * 0.5;
      const along = clamp((hiltY - headY) / Math.max(0.2, -Math.sin(wang)), 0, len);
      const gap = hiltX + Math.cos(wang) * along - headX;   // blade offset at head height
      const want = leanSgn * 4;
      if (want > 0 ? gap < want : gap > want) hiltX += want - gap;
    }
    hands[swordSide > 0 ? 1 : 0] = { abs: [hiltX, hiltY] };
    // both fists stacked on the grip
    if (bl.two) hands[swordSide > 0 ? 0 : 1] =
      { abs: [hiltX - Math.cos(wang) * 1.5, hiltY - Math.sin(wang) * 1.5] };
  }
  function drawSword() {
    const ca = Math.cos(wang), sa = Math.sin(wang);
    const tx = hiltX + ca * len, ty = hiltY + sa * len;
    const trim = pal.trim || '#8a6a3a';
    const gx = hiltX + ca, gy = hiltY + sa;      // crossguard, above the fists on the grip
    pline(g, gx, gy, tx, ty, pal.steel || '#c8d2dd', 1);   // blade starts here, so the grip stays visible
    P(g, Math.round(lerp(hiltX, tx, 0.85)), Math.round(lerp(hiltY, ty, 0.85)), '#f0f6ff');
    P(g, Math.round(gx - sa), Math.round(gy + ca), trim);
    P(g, Math.round(gx + sa), Math.round(gy - ca), trim);
    const grip = bl.two ? 2.6 : 1.4;                              // room for a second fist
    P(g, Math.round(hiltX - ca * grip), Math.round(hiltY - sa * grip), trim);   // pommel
    if (p.smear) {
      g.globalAlpha = 0.45 * p.smear;
      for (let a = 0.11; a <= 1.0; a += 0.11) {
        P(g, Math.round(hiltX + Math.cos(wang - a * swingSign) * (len - 1)),
             Math.round(hiltY + Math.sin(wang - a * swingSign) * (len - 1)), pal.smear || '#cfe8ff', 2, 2);
      }
      g.globalAlpha = 1;
    }
  }
  // -- scarf tail: streams opposite the facing, in depth as well as across --
  function drawScarfTail() {
    if (!pal.scarf) return;
    for (let i = 0; i < 3; i++) {
      const back = 2.5 + i * 2;
      const wob = Math.sin((p.scarf || 0) + i * 1.3) * (p.stream ? 0.5 : 1);
      P(g, Math.round(hx - fx * back),
         Math.round(hy + 2 - fy * back * 0.5 + i * (p.stream ? 0.1 : 0.6) + wob),
         i === 2 ? shadeColor(pal.scarf, 0.7) : pal.scarf, 2, 1);
    }
  }

  // Facing away puts the blade — and the arms reaching for it — on the far side
  // of the body, so they go down before the torso and get occluded by it. Same
  // for a scarf streaming away from the camera.
  const swordBehind = bl && behind;
  if (swordBehind) { drawSword(); drawArm(-nearSide); drawArm(nearSide); }
  if (towards) drawScarfTail();

  // -- legs (hidden under a robe) --
  if (!def.robe) {
    const order = [-nearSide, nearSide];
    for (let k = 0; k < 2; k++) {
      const s = order[k], i = s < 0 ? 0 : 1;
      const hipx = ax + rx * 1.5 * s, hipy = hipY + ry * 1.5 * s;
      const ffwd = p.feet[i][0], lift = p.feet[i][1] || 0;
      const fpx = ax + rx * 2.2 * s + fx * ffwd;
      const fpy = ay + ry * 2.2 * s + fy * ffwd - lift;
      pline(g, hipx, hipy, fpx, fpy - 1, pal.pants, 2);
      P(g, fpx - 1, fpy - 1, pal.boots, 2, 2);
    }
  }

  // -- torso / cloak / robe --
  const bottom = def.robe ? ay - 1 : Math.round(hipY + 2);
  for (let y = Math.round(shY); y <= bottom; y++) {
    const t01 = (y - shY) / Math.max(1, bottom - shY);
    const w = def.robe ? 2.2 + t01 * 2.4 : 2.4 + t01 * 1.4;
    const x0 = Math.round(cx - w), x1 = Math.round(cx + w);
    for (let x = x0; x <= x1; x++) {
      if (def.robe && y === bottom && ((x + y) % 3 === 0)) continue; // ragged hem
      P(g, x, y, x > cx + w * 0.2 ? pal.clothD : pal.cloth);
    }
  }
  // belt / trim
  if (!def.robe) {
    P(g, Math.round(cx - 2), Math.round(hipY + 1), pal.belt || pal.clothD, 5, 1);
    P(g, Math.round(cx), Math.round(hipY + 1), pal.trim || '#8a6a3a', 1, 1);
  } else {
    P(g, Math.round(cx - 2), Math.round(shY + 4), pal.trim, 5, 1);
  }
  // subtle top-left light on shoulders
  P(g, Math.round(cx - 2), Math.round(shY), shadeColor(pal.cloth, 1.35), 2, 1);

  // -- arms --
  if (!swordBehind) drawArm(-nearSide);

  // -- head --
  fillCircle(g, hx, hy, 3, pal.hood);
  // hood shading on the right/back
  P(g, hx + 2, hy - 1, pal.hoodD, 1, 3);
  P(g, hx + 1, hy + 2, pal.hoodD, 2, 1);
  P(g, hx - Math.round(fx * 2), hy - 2, pal.hoodD, 1, 1); // hood peak shadow
  if (towards) {
    const fcx = hx + Math.round(fx * 1.2);
    P(g, fcx - 1, hy, pal.face || '#161226', 3, 2);
    P(g, Math.round(hx + fx * 1.2 + rx * 1), hy, pal.eyes);
    P(g, Math.round(hx + fx * 1.2 - rx * 1), hy, pal.eyes);
  }

  // -- scarf: knot at the collar always shows, the tail only when it is nearer
  // the camera than the body (facing away it drapes down the back)
  if (pal.scarf) P(g, Math.round(cx - 1), Math.round(shY), pal.scarf, 2, 1);
  if (!towards) drawScarfTail();

  if (!swordBehind) drawArm(nearSide);

  // -- weapon --
  if (bl) {
    if (!swordBehind) drawSword();
  } else if (def.weapon === 'bow') {
    const bp = handPos(hands[0], -1);
    const bx = bp[0], by = bp[1];
    pline(g, bx, by - 4, bx + Math.round(fx * 2), by, pal.wood || '#6b4a2a', 1);
    pline(g, bx + Math.round(fx * 2), by, bx, by + 4, pal.wood || '#6b4a2a', 1);
    pline(g, bx, by - 4, bx, by + 4, '#c8c8b8', 1);
  }

  // -- cast glow (channelled by whichever hand is not on the hilt) --
  if (p.glow) {
    const gs = bl ? -nearSide : 1;   // never the hand on the hilt
    const hp2 = handPos(hands[gs < 0 ? 0 : 1], gs);
    g.globalAlpha = clamp(p.glow * 0.7, 0, 1);
    fillCircle(g, hp2[0] + fx, hp2[1] + fy, 1 + p.glow, pal.glow || '#bfe6ff');
    g.globalAlpha = 1;
    P(g, hp2[0], hp2[1], '#ffffff');
  }
}

function bakeActor(def) {
  const fw = 44, fh = 40, axr = 22, ayr = 34;
  const anims = def.kind === 'player' ? ANIM_SETS.player : ANIM_SETS.monster;
  const maxFrames = Math.max.apply(null, anims.map(function (a) { return a[1]; }));
  const [c, g] = mkc(fw * maxFrames, fh * anims.length * 8);
  const meta = { img: c, fw: fw, fh: fh, ax: axr, ay: ayr, dirs: 8, anims: {} };
  let rowBase = 0;
  for (let ai = 0; ai < anims.length; ai++) {
    const name = anims[ai][0], frames = anims[ai][1], fps = anims[ai][2], loop = anims[ai][3];
    meta.anims[name] = { row: rowBase, frames: frames, fps: fps, loop: loop };
    for (let d = 0; d < 8; d++) {
      const fv = dirVec(d);
      for (let f = 0; f < frames; f++) {
        const pose = actorPose(def, name, f / frames, f, frames);
        const [fc, fg] = mkc(fw, fh);
        drawActorFrame(fg, axr, ayr, fv[0], fv[1], pose, def);
        outlineCanvas(fc);
        g.drawImage(fc, f * fw, (rowBase + d) * fh);
      }
    }
    rowBase += 8;
  }
  return meta;
}

// -- bloater: a shambling gas-bloated corpse, custom body --------------------
function bakeBloater() {
  const fw = 44, fh = 40, axr = 22, ayr = 34;
  const anims = [['idle', 4, 5, true], ['run', 6, 10, true]];
  const [c, g] = mkc(fw * 6, fh * anims.length * 8);
  const meta = { img: c, fw: fw, fh: fh, ax: axr, ay: ayr, dirs: 8, anims: {} };
  let rowBase = 0;
  for (let ai = 0; ai < anims.length; ai++) {
    const name = anims[ai][0], frames = anims[ai][1];
    meta.anims[name] = { row: rowBase, frames: frames, fps: anims[ai][2], loop: true };
    for (let d = 0; d < 8; d++) {
      const fv = dirVec(d), fx = fv[0], fy = fv[1];
      for (let f = 0; f < frames; f++) {
        const t = f / frames, ph = t * TAU;
        const [fc, fg] = mkc(fw, fh);
        const wob = name === 'run' ? Math.sin(ph) : Math.sin(ph) * 0.4;
        const cy = ayr - 7 + Math.abs(wob);
        // legs
        for (let s = -1; s <= 1; s += 2) {
          const step = name === 'run' ? Math.sin(ph + (s > 0 ? Math.PI : 0)) * 2 : 0;
          pline(fg, axr + s * 2 - fy * 2 * s, cy + 3, axr + s * 3 + fx * step, ayr - 1, '#5a5040', 2);
        }
        // bloated body
        fillEllipseP(fg, axr, cy, 6 + wob * 0.6, 5 - wob * 0.4, '#a0955a');
        fillEllipseP(fg, axr - 1, cy - 1, 4, 3, '#b8ad6e');
        // gut wound + pustules
        P(fg, axr + Math.round(fx * 3) - 1, cy + 1, '#7a3a2a', 3, 2);
        P(fg, axr - 3, cy - 2, '#d8c86b', 2, 1); P(fg, axr + 3, cy, '#d8c86b', 1, 2);
        P(fg, axr - 1, cy + 3, '#d8c86b', 1, 1);
        // tiny head
        fillCircle(fg, axr + Math.round(fx * 4), cy - 4 + Math.round(fy * 2), 2, '#8f855a');
        if (fy > 0.15) {
          P(fg, axr + Math.round(fx * 4), cy - 4 + Math.round(fy * 2), '#e8f04a');
        }
        outlineCanvas(fc);
        g.drawImage(fc, f * fw, (rowBase + d) * fh);
      }
    }
    rowBase += 8;
  }
  return meta;
}

// ============================================================================
// EFFECT SHEETS
// ============================================================================

function bakeExplosion(cols, size, nf) {
  cols = cols || ['#fff7d0', '#ffd27a', '#ff9a3c', '#e0561f', '#7a2a1a', '#3a2027'];
  size = size || 48; nf = nf || 9;
  const half = size / 2;
  const [c, g] = mkc(size * nf, size);
  for (let f = 0; f < nf; f++) {
    const t = f / (nf - 1), cx = f * size + half, cy = half;
    const R = lerp(4, half - 4, Math.pow(t, 0.7));
    const rnd = mulberry32(f * 7 + 13);
    if (t < 0.55) {
      fillCircle(g, cx, cy, R, cols[3]);
      fillCircle(g, cx, cy, R * 0.75, cols[2]);
      fillCircle(g, cx - R * 0.15, cy - R * 0.15, R * 0.45, cols[1]);
      if (t < 0.3) fillCircle(g, cx, cy, R * 0.3, cols[0]);
    }
    const nring = 12 + f * 3;
    for (let i = 0; i < nring; i++) {
      const a = rnd() * TAU, rr = R * (0.8 + rnd() * 0.4);
      const col = t < 0.5 ? cols[1 + Math.floor(rnd() * 3)] : (rnd() < 0.5 ? cols[4] : cols[5]);
      P(g, cx + Math.cos(a) * rr, cy + Math.sin(a) * rr * 0.75, col, rnd() < 0.3 ? 2 : 1, 1);
    }
    if (t >= 0.4) {
      for (let i = 0; i < 8; i++) {
        const a = rnd() * TAU, rr = R * 0.6 * rnd();
        fillCircle(g, cx + Math.cos(a) * rr, cy + Math.sin(a) * rr * 0.7 - t * 5,
                   1 + rnd() * 3 * t, rnd() < 0.5 ? cols[5] : '#2a2430');
      }
    }
  }
  return { img: c, fw: size, fh: size, ax: half, ay: half, dirs: 1,
           anims: { a: { row: 0, frames: nf, fps: 22, loop: false } } };
}

function bakeFrostNova() {
  const fw = 128, fh = 72, nf = 9;
  const [c, g] = mkc(fw * nf, fh);
  const cols = ['#eafcff', '#9be8ff', '#5ac8f0', '#2a7ea8'];
  for (let f = 0; f < nf; f++) {
    const t = f / (nf - 1), cx = f * fw + fw / 2, cy = fh / 2;
    const rx = lerp(7, 58, t), ry = rx * 0.5;
    const rnd = mulberry32(f * 31 + 5);
    const alpha = 1 - t * 0.55;
    g.globalAlpha = alpha;
    for (let a = 0; a < TAU; a += 0.045) {
      const jitter = 0.9 + rnd() * 0.25;
      P(g, cx + Math.cos(a) * rx * jitter, cy + Math.sin(a) * ry * jitter,
        cols[Math.floor(rnd() * 3)], rnd() < 0.4 ? 2 : 1, 1);
    }
    // ice shards standing on the ring
    for (let i = 0; i < 14; i++) {
      const a = rnd() * TAU, h2 = 2 + rnd() * 4;
      const sxp = cx + Math.cos(a) * rx, syp = cy + Math.sin(a) * ry;
      pline(g, sxp, syp, sxp, syp - h2, cols[1], 1);
      P(g, sxp, syp - h2, cols[0]);
    }
    // interior glitter
    g.globalAlpha = alpha * 0.5;
    for (let i = 0; i < 16; i++) {
      const a = rnd() * TAU, rr = rnd();
      P(g, cx + Math.cos(a) * rx * 0.85 * rr, cy + Math.sin(a) * ry * 0.85 * rr, cols[2]);
    }
    g.globalAlpha = 1;
  }
  return { img: c, fw: fw, fh: fh, ax: fw / 2, ay: fh / 2, dirs: 1,
           anims: { a: { row: 0, frames: nf, fps: 18, loop: false } } };
}

function bakeSlamDust() {
  const fw = 112, fh = 64, nf = 7;
  const [c, g] = mkc(fw * nf, fh);
  const cols = ['#6b6355', '#5a5248', '#3d3830', '#8a806c'];
  for (let f = 0; f < nf; f++) {
    const t = f / (nf - 1), cx = f * fw + fw / 2, cy = fh / 2;
    const rx = lerp(6, 50, Math.pow(t, 0.8)), ry = rx * 0.5;
    const rnd = mulberry32(f * 17 + 3);
    g.globalAlpha = 1 - t * 0.7;
    for (let a = 0; a < TAU; a += 0.07) {
      const j = 0.85 + rnd() * 0.35;
      P(g, cx + Math.cos(a) * rx * j, cy + Math.sin(a) * ry * j,
        cols[Math.floor(rnd() * cols.length)], 1 + (rnd() < 0.5 ? 1 : 0), 1);
    }
    for (let i = 0; i < 12; i++) {
      const a = rnd() * TAU, rr = 0.75 + rnd() * 0.3;
      fillCircle(g, cx + Math.cos(a) * rx * rr, cy + Math.sin(a) * ry * rr - rnd() * 5 * t,
                 1 + rnd() * 2, cols[Math.floor(rnd() * 3)]);
    }
    g.globalAlpha = 1;
  }
  return { img: c, fw: fw, fh: fh, ax: fw / 2, ay: fh / 2, dirs: 1,
           anims: { a: { row: 0, frames: nf, fps: 20, loop: false } } };
}

function bakeSpark(cols) {
  const fw = 18, fh = 18, nf = 4;
  const [c, g] = mkc(fw * nf, fh);
  for (let f = 0; f < nf; f++) {
    const t = f / (nf - 1), cx = f * fw + 9, cy = 9;
    const rnd = mulberry32(f * 11 + 7);
    const r = lerp(2, 7, t);
    for (let i = 0; i < 8; i++) {
      const a = (i / 8) * TAU + rnd() * 0.5;
      const col = cols[Math.floor(rnd() * cols.length)];
      P(g, cx + Math.cos(a) * r, cy + Math.sin(a) * r * 0.8, col);
      if (t < 0.5) P(g, cx + Math.cos(a) * r * 0.5, cy + Math.sin(a) * r * 0.4, cols[0]);
    }
    if (f === 0) fillCircle(g, cx, cy, 2, cols[0]);
  }
  return { img: c, fw: fw, fh: fh, ax: 9, ay: 9, dirs: 1,
           anims: { a: { row: 0, frames: nf, fps: 24, loop: false } } };
}

function bakeBlood() {
  const fw = 20, fh = 20, nf = 5;
  const [c, g] = mkc(fw * nf, fh);
  const cols = ['#a02828', '#6e1a1a', '#4a1212'];
  for (let f = 0; f < nf; f++) {
    const t = f / (nf - 1), cx = f * fw + 10, cy = 8;
    const rnd = mulberry32(f * 23 + 1);
    for (let i = 0; i < 10; i++) {
      const a = rnd() * TAU, spd = 2 + rnd() * 5;
      const px2 = cx + Math.cos(a) * spd * t * 1.6;
      const py2 = cy + Math.sin(a) * spd * t * 0.8 + 8 * t * t; // gravity
      P(g, px2, py2, cols[Math.floor(rnd() * cols.length)], rnd() < 0.4 ? 2 : 1, 1);
    }
  }
  return { img: c, fw: fw, fh: fh, ax: 10, ay: 10, dirs: 1,
           anims: { a: { row: 0, frames: nf, fps: 20, loop: false } } };
}

function bakeCrackDecal() {
  const out = [];
  for (let v = 0; v < 3; v++) {
    const [c, g] = mkc(48, 26);
    const rnd = mulberry32(v * 97 + 11);
    const cx = 24, cy = 13;
    const arms = 5 + Math.floor(rnd() * 3);
    for (let i = 0; i < arms; i++) {
      let a = (i / arms) * TAU + rnd() * 0.8;
      let x = cx, y = cy, r = 0;
      const maxr = 8 + rnd() * 12;
      while (r < maxr) {
        const step = 2 + rnd() * 2;
        r += step; a += (rnd() - 0.5) * 0.8;
        const nx = cx + Math.cos(a) * r, ny = cy + Math.sin(a) * r * 0.5;
        pline(g, x, y, nx, ny, '#14121f', 1);
        if (rnd() < 0.5) P(g, nx + 1, ny, '#3a3648');
        x = nx; y = ny;
      }
    }
    fillEllipseP(g, cx, cy, 4, 2, '#14121f');
    out.push({ img: c, ax: 24, ay: 13 });
  }
  return out;
}

function bakeScorchDecal() {
  const [c, g] = mkc(36, 20);
  const rnd = mulberry32(321);
  for (let i = 0; i < 130; i++) {
    const a = rnd() * TAU, r = Math.pow(rnd(), 0.6);
    P(g, 18 + Math.cos(a) * r * 16, 10 + Math.sin(a) * r * 8,
      rnd() < 0.6 ? '#171420' : '#241c22');
  }
  return { img: c, ax: 18, ay: 10 };
}

function bakeBloodDecal() {
  const out = [];
  for (let v = 0; v < 3; v++) {
    const [c, g] = mkc(24, 14);
    const rnd = mulberry32(v * 53 + 7);
    for (let i = 0; i < 40; i++) {
      const a = rnd() * TAU, r = Math.pow(rnd(), 0.7);
      P(g, 12 + Math.cos(a) * r * 10, 7 + Math.sin(a) * r * 5,
        rnd() < 0.6 ? '#4a1114' : '#611a1a', rnd() < 0.3 ? 2 : 1, 1);
    }
    out.push({ img: c, ax: 12, ay: 7 });
  }
  return out;
}

// -- projectile sprites (baked pointing East, rotated at draw) ---------------
function bakeProjectile(kind) {
  const nf = 4, fw = 20, fh = 12;
  const [c, g] = mkc(fw * nf, fh);
  for (let f = 0; f < nf; f++) {
    const ox = f * fw, rnd = mulberry32(f * 41 + 9);
    if (kind === 'fireball') {
      for (let i = 0; i < 8; i++) {
        const tx = ox + 12 - i * 1.4 - rnd() * 2;
        P(g, tx, 5 + (rnd() - 0.5) * 3, i < 3 ? '#ff9a3c' : (i < 6 ? '#e0561f' : '#7a2a1a'), 2, 1);
      }
      fillCircle(g, ox + 14, 6, 3, '#ff9a3c');
      fillCircle(g, ox + 14, 6, 2, '#ffd27a');
      P(g, ox + 14, 5, '#fff7d0', 2, 2);
    } else if (kind === 'frostbolt') {
      pline(g, ox + 4, 6, ox + 17, 6, '#5ac8f0', 2);
      P(g, ox + 15, 5, '#eafcff', 3, 2);
      P(g, ox + 10, 4, '#9be8ff', 3, 1); P(g, ox + 10, 7, '#9be8ff', 3, 1);
      for (let i = 0; i < 3; i++) P(g, ox + 2 + rnd() * 6, 3 + rnd() * 6, '#9be8ff');
    } else if (kind === 'knife') {
      pline(g, ox + 4, 6, ox + 16, 6, '#b8e8c8', 1);
      P(g, ox + 14, 5, '#e8fff0', 2, 1);
      P(g, ox + 5, 5, '#5a9a6a', 2, 3);
      g.globalAlpha = 0.5; pline(g, ox + 1, 6, ox + 5, 6, '#7ddb5a', 1); g.globalAlpha = 1;
    } else if (kind === 'arrow') {
      pline(g, ox + 4, 6, ox + 16, 6, '#8a7a5a', 1);
      P(g, ox + 15, 5, '#c8c8c8', 2, 2);
      P(g, ox + 4, 5, '#a0a0a0', 1, 3);
    } else if (kind === 'cultbolt') {
      fillCircle(g, ox + 13, 6, 3, '#8a3aa8');
      fillCircle(g, ox + 13, 6, 2, '#c86bff');
      P(g, ox + 13, 5, '#f0d8ff', 2, 2);
      for (let i = 0; i < 4; i++) P(g, ox + 4 + rnd() * 6, 4 + rnd() * 5, '#8a3aa8');
    }
  }
  return { img: c, fw: fw, fh: fh, ax: 12, ay: 6, dirs: 1,
           anims: { a: { row: 0, frames: nf, fps: 14, loop: true } } };
}

// -- pickups ------------------------------------------------------------------
function bakeGemSprite(color) {
  const nf = 4, fw = 12, fh = 14;
  const [c, g] = mkc(fw * nf, fh);
  const lite = shadeColor(color, 1.5), dark = shadeColor(color, 0.55);
  for (let f = 0; f < nf; f++) {
    const ox = f * fw, cx = ox + 6, cy = 7;
    // faceted crystal
    for (let y = -4; y <= 4; y++) {
      const w = 3 - Math.abs(y) * 0.7;
      for (let x = Math.round(-w); x <= Math.round(w); x++) {
        P(g, cx + x, cy + y, x < 0 ? color : dark);
      }
    }
    P(g, cx - 1, cy - 2, lite, 1, 3);
    // travelling sparkle
    const sp = [[-2, -3], [2, -1], [0, 3], [-2, 1]][f];
    P(g, cx + sp[0], cy + sp[1], '#ffffff');
  }
  return { img: c, fw: fw, fh: fh, ax: 6, ay: 12, dirs: 1,
           anims: { a: { row: 0, frames: nf, fps: 6, loop: true } } };
}

function bakeOrbPickup(color) {
  const [c, g] = mkc(8, 8);
  fillCircle(g, 4, 4, 3, shadeColor(color, 0.7));
  fillCircle(g, 3, 3, 2, color);
  P(g, 3, 2, shadeColor(color, 1.7));
  outlineCanvas(c);
  return { img: c, ax: 4, ay: 7 };
}

// ============================================================================
// TILES & PROPS
// ============================================================================

function diamondRow(y) { return y < 8 ? (y + 0.5) * 2 : (15.5 - y) * 2; } // half-width at row y

function bakeTile(seed, base, opts) {
  opts = opts || {};
  const [c, g] = mkc(32, 16);
  const rnd = mulberry32(seed);
  for (let y = 0; y < 16; y++) {
    const hw = diamondRow(y);
    for (let x = Math.ceil(16 - hw); x <= Math.floor(16 + hw) - 1; x++) {
      let col = base;
      const r = rnd();
      if (r < 0.06) col = shadeColor(base, 0.75);
      else if (r < 0.11) col = shadeColor(base, 1.18);
      else if (r < 0.13) col = shadeColor(base, 0.6);
      P(g, x, y, col);
    }
  }
  // top-left edge light, bottom-right edge dark
  for (let y = 0; y < 8; y++) {
    const hw = diamondRow(y);
    P(g, Math.ceil(16 - hw), y, shadeColor(base, 1.3));
  }
  for (let y = 8; y < 16; y++) {
    const hw = diamondRow(y);
    P(g, Math.floor(16 + hw) - 1, y, shadeColor(base, 0.62));
  }
  if (opts.crack) {
    let x = 8 + rnd() * 14, y = 3 + rnd() * 8;
    for (let i = 0; i < 5; i++) {
      const nx = x + rnd() * 4 - 1, ny = y + rnd() * 3 - 1;
      pline(g, x, y, nx, ny, shadeColor(base, 0.45), 1);
      x = nx; y = ny;
    }
  }
  if (opts.moss) {
    for (let i = 0; i < 26; i++) {
      const y = randiR(rnd, 2, 13), hw = diamondRow(y);
      const x = 16 - hw + rnd() * hw * 2;
      P(g, x, y, rnd() < 0.6 ? '#2c3a24' : '#39492c', rnd() < 0.4 ? 2 : 1, 1);
    }
  }
  if (opts.blood) {
    const bx = 10 + rnd() * 12, by = 4 + rnd() * 7;
    for (let i = 0; i < 14; i++) {
      const a = rnd() * TAU, r = Math.pow(rnd(), 0.6) * 5;
      P(g, bx + Math.cos(a) * r, by + Math.sin(a) * r * 0.5, rnd() < 0.6 ? '#43121a' : '#571a1e');
    }
  }
  return c;
}
function randiR(rnd, a, b) { return a + Math.floor(rnd() * (b - a + 1)); }

function bakeTiles() {
  const bases = ['#242230', '#262433', '#22202d', '#282536', '#232132', '#252334'];
  const tiles = [];
  for (let i = 0; i < 6; i++) tiles.push(bakeTile(i * 101 + 7, bases[i], { crack: i % 2 === 0 }));
  tiles.push(bakeTile(701, '#232430', { moss: true }));
  tiles.push(bakeTile(809, '#212430', { moss: true }));
  tiles.push(bakeTile(907, '#262230', { blood: true }));
  tiles.push(bakeTile(1013, '#252132', { blood: true }));
  return tiles;
}

function bakeProp(name) {
  let c, g;
  if (name === 'pillar') {
    [c, g] = mkc(20, 44);
    for (let y = 8; y < 40; y++) {
      P(g, 6, y, '#4a4658', 8, 1);
      P(g, 6, y, '#5a5668', 2, 1);
      P(g, 12, y, '#37344a', 2, 1);
    }
    P(g, 4, 4, '#514d60', 12, 4); P(g, 4, 4, '#5f5b6e', 12, 1);
    P(g, 4, 38, '#3d3a4e', 12, 4);
    const rnd = mulberry32(55);
    for (let i = 0; i < 10; i++) P(g, 6 + rnd() * 8, 10 + rnd() * 26, '#2c2a3c');
    for (let i = 0; i < 8; i++) P(g, 6 + rnd() * 6, 26 + rnd() * 12, '#2c3a24');
    outlineCanvas(c);
    return { img: c, ax: 10, ay: 42, r: 0.42 };
  }
  if (name === 'pillarBroken') {
    [c, g] = mkc(20, 26);
    for (let y = 6; y < 22; y++) { P(g, 6, y, '#4a4658', 8, 1); P(g, 6, y, '#5a5668', 2, 1); P(g, 12, y, '#37344a', 2, 1); }
    // jagged top
    P(g, 6, 4, '#514d60', 3, 2); P(g, 10, 2, '#514d60', 2, 4); P(g, 13, 5, '#514d60', 1, 1);
    P(g, 4, 20, '#3d3a4e', 12, 4);
    outlineCanvas(c);
    return { img: c, ax: 10, ay: 24, r: 0.42 };
  }
  if (name === 'rock') {
    [c, g] = mkc(18, 12);
    fillEllipseP(g, 9, 7, 7, 4, '#3d3a4e');
    fillEllipseP(g, 8, 6, 5, 3, '#4a4658');
    P(g, 5, 4, '#5a5668', 4, 2);
    P(g, 11, 8, '#2c2a3c', 4, 2);
    outlineCanvas(c);
    return { img: c, ax: 9, ay: 10, r: 0.4 };
  }
  if (name === 'bones') {
    [c, g] = mkc(20, 10);
    const rnd = mulberry32(77);
    for (let i = 0; i < 9; i++) {
      const x = 2 + rnd() * 14, y = 3 + rnd() * 5;
      pline(g, x, y, x + 2 + rnd() * 3, y + rnd() * 2 - 1, rnd() < 0.6 ? '#b7ae97' : '#8e8672', 1);
    }
    fillCircle(g, 14, 4, 2, '#b7ae97'); P(g, 13, 4, '#211d28'); P(g, 15, 4, '#211d28');
    outlineCanvas(c);
    return { img: c, ax: 10, ay: 8, r: 0 };
  }
  if (name === 'grave') {
    [c, g] = mkc(14, 18);
    for (let y = 4; y < 15; y++) P(g, 3, y, '#413e52', 8, 1);
    P(g, 4, 2, '#413e52', 6, 2); P(g, 5, 1, '#413e52', 4, 1);
    P(g, 4, 2, '#514d60', 6, 1); P(g, 3, 4, '#514d60', 2, 8);
    P(g, 6, 6, '#2c2a3c', 2, 1); P(g, 5, 8, '#2c2a3c', 4, 1);
    P(g, 2, 14, '#33303f', 10, 3);
    outlineCanvas(c);
    return { img: c, ax: 7, ay: 16, r: 0.35 };
  }
  if (name === 'tree') {
    [c, g] = mkc(30, 42);
    pline(g, 15, 40, 14, 22, '#2e2430', 3);
    pline(g, 14, 24, 8, 12, '#2e2430', 2);
    pline(g, 14, 24, 22, 10, '#2e2430', 2);
    pline(g, 8, 12, 4, 6, '#241c26', 1);
    pline(g, 8, 12, 12, 4, '#241c26', 1);
    pline(g, 22, 10, 26, 4, '#241c26', 1);
    pline(g, 22, 10, 19, 3, '#241c26', 1);
    pline(g, 15, 32, 21, 26, '#241c26', 1);
    P(g, 13, 36, '#3a2e3c', 2, 4);
    outlineCanvas(c);
    return { img: c, ax: 15, ay: 40, r: 0.38 };
  }
  if (name === 'shroom') {
    [c, g] = mkc(10, 9);
    P(g, 2, 5, '#4a5a6a', 2, 3); P(g, 6, 6, '#4a5a6a', 1, 2);
    fillCircle(g, 3, 4, 2, '#4ac8d8'); P(g, 2, 3, '#9af0f8', 2, 1);
    fillCircle(g, 6, 5, 1, '#4ac8d8');
    outlineCanvas(c);
    return { img: c, ax: 5, ay: 8, r: 0, light: { r: 26, col: 'rgba(70,190,210,0.5)' } };
  }
  if (name === 'torch') {
    [c, g] = mkc(12, 28);
    P(g, 5, 8, '#3a2e26', 2, 18);
    P(g, 4, 25, '#2c241e', 4, 2);
    P(g, 4, 7, '#5a5040', 4, 2);
    outlineCanvas(c);
    return { img: c, ax: 6, ay: 26, r: 0.22, torch: true,
             light: { r: 72, col: 'rgba(255,168,72,0.75)' } };
  }
  return null;
}

function bakeFlame() {
  const nf = 4, fw = 10, fh = 12;
  const [c, g] = mkc(fw * nf, fh);
  for (let f = 0; f < nf; f++) {
    const ox = f * fw, rnd = mulberry32(f * 19 + 2);
    const lean = Math.round(Math.sin(f / nf * TAU));
    fillEllipseP(g, ox + 5 + lean, 7, 2, 3, '#e0561f');
    fillEllipseP(g, ox + 5 + lean, 8, 1.5, 2, '#ff9a3c');
    P(g, ox + 4 + lean, 8, '#ffd27a', 2, 2);
    P(g, ox + 4 + lean - Math.round(rnd() * 2 - 1), 3 + Math.round(rnd()), '#ff9a3c');
    P(g, ox + 5 + lean, 2, '#e0561f');
  }
  return { img: c, fw: fw, fh: fh, ax: 5, ay: 10, dirs: 1,
           anims: { a: { row: 0, frames: nf, fps: 9, loop: true } } };
}

// ============================================================================
// SKILL ICONS (12x12)
// ============================================================================

function bakeIcon(id) {
  const [c, g] = mkc(12, 12);
  if (id === 'strike') {
    pline(g, 2, 9, 9, 2, '#c8d2dd', 1); P(g, 8, 1, '#f0f6ff', 2, 2);
    pline(g, 2, 6, 4, 8, '#a07a40', 2);
  } else if (id === 'fireball') {
    fillCircle(g, 7, 5, 3, '#e0561f'); fillCircle(g, 7, 5, 2, '#ff9a3c'); P(g, 6, 4, '#ffd27a', 2, 1);
    P(g, 2, 8, '#e0561f', 2, 1); P(g, 3, 9, '#7a2a1a', 2, 1);
  } else if (id === 'frostbolt') {
    pline(g, 2, 9, 9, 3, '#5ac8f0', 2); P(g, 8, 2, '#eafcff', 3, 2);
    P(g, 4, 5, '#9be8ff'); P(g, 6, 8, '#9be8ff');
  } else if (id === 'icenova') {
    for (let a = 0; a < TAU; a += 0.35) P(g, 6 + Math.cos(a) * 4, 6 + Math.sin(a) * 2.6, '#9be8ff');
    P(g, 5, 5, '#eafcff', 2, 2); P(g, 6, 2, '#5ac8f0', 1, 2); P(g, 6, 8, '#5ac8f0', 1, 2);
  } else if (id === 'arc') {
    pline(g, 3, 1, 6, 5, '#ffe66a', 1); pline(g, 6, 5, 4, 7, '#ffe66a', 1);
    pline(g, 4, 7, 9, 11, '#ffe66a', 1); P(g, 5, 4, '#fff7d0', 2, 2);
  } else if (id === 'groundslam') {
    P(g, 4, 1, '#8a806c', 4, 4); P(g, 5, 5, '#5a5248', 2, 3);
    pline(g, 2, 9, 4, 8, '#e0561f', 1); pline(g, 7, 8, 10, 10, '#e0561f', 1);
    P(g, 5, 9, '#ffd27a', 2, 1);
  } else if (id === 'knives') {
    pline(g, 2, 10, 5, 2, '#b8e8c8', 1); pline(g, 6, 10, 6, 2, '#b8e8c8', 1);
    pline(g, 10, 10, 7, 2, '#b8e8c8', 1); P(g, 5, 1, '#e8fff0', 3, 1);
  } else if (id === 'firestorm') {
    P(g, 2, 2, '#ff9a3c', 2, 3); P(g, 6, 1, '#ff9a3c', 2, 4); P(g, 9, 3, '#ff9a3c', 2, 3);
    P(g, 2, 9, '#e0561f', 8, 2); P(g, 3, 8, '#ffd27a', 2, 1);
  } else if (id === 'bladevortex') {
    for (let a = 0; a < TAU; a += TAU / 3) {
      pline(g, 6 + Math.cos(a) * 2, 6 + Math.sin(a) * 2, 6 + Math.cos(a + 0.9) * 4.5, 6 + Math.sin(a + 0.9) * 4.5, '#b8e8c8', 1);
    }
    P(g, 5, 5, '#7ddb5a', 2, 2);
  }
  return c;
}

// ============================================================================
// build everything
// ============================================================================

function buildSprites() {
  SHEETS.player = bakeActor(ACTOR_DEFS.player);
  SHEETS.zombie = bakeActor(ACTOR_DEFS.zombie);
  SHEETS.skeleton = bakeActor(ACTOR_DEFS.skeleton);
  SHEETS.archer = bakeActor(ACTOR_DEFS.archer);
  SHEETS.cultist = bakeActor(ACTOR_DEFS.cultist);
  SHEETS.bloater = bakeBloater();

  SHEETS.fx.explosion = bakeExplosion();
  SHEETS.fx.explosionBig = bakeExplosion(undefined, 72, 10);
  SHEETS.fx.frostnova = bakeFrostNova();
  SHEETS.fx.slamdust = bakeSlamDust();
  SHEETS.fx.spark = bakeSpark(['#fff7d0', '#ffe66a', '#e8a03c']);
  SHEETS.fx.frostspark = bakeSpark(['#eafcff', '#9be8ff', '#5ac8f0']);
  SHEETS.fx.shockspark = bakeSpark(['#ffffff', '#ffe66a', '#c8b03c']);
  SHEETS.fx.blood = bakeBlood();
  SHEETS.fx.flame = bakeFlame();

  SHEETS.proj = {
    fireball: bakeProjectile('fireball'),
    frostbolt: bakeProjectile('frostbolt'),
    knife: bakeProjectile('knife'),
    arrow: bakeProjectile('arrow'),
    cultbolt: bakeProjectile('cultbolt'),
  };

  SHEETS.decals = {
    crack: bakeCrackDecal(),
    scorch: bakeScorchDecal(),
    blood: bakeBloodDecal(),
  };

  SHEETS.tiles = bakeTiles();

  SHEETS.props = {};
  ['pillar', 'pillarBroken', 'rock', 'bones', 'grave', 'tree', 'shroom', 'torch'].forEach(function (n) {
    SHEETS.props[n] = bakeProp(n);
  });

  ['strike', 'fireball', 'frostbolt', 'icenova', 'arc', 'groundslam', 'knives', 'firestorm', 'bladevortex']
    .forEach(function (id) { SHEETS.icons[id] = bakeIcon(id); });

  SHEETS.orbHp = bakeOrbPickup('#c83a3a');
  SHEETS.orbMp = bakeOrbPickup('#3a6ac8');
}

// gem drop sprites are baked lazily per color (skills.js defines the colors)
function gemSheet(color) {
  if (!SHEETS.gems[color]) SHEETS.gems[color] = bakeGemSprite(color);
  return SHEETS.gems[color];
}

// ============================================================================
// runtime blitting helpers
// ============================================================================

// pick frame index: loop anims take running seconds, one-shots take 0..1 progress
function frameOf(sheet, anim, tv) {
  const a = sheet.anims[anim];
  if (a.loop) return Math.floor(tv * a.fps) % a.frames;
  return Math.min(a.frames - 1, Math.floor(tv * a.frames));
}

function blit(g, sheet, anim, dir, fi, x, y, opts) {
  opts = opts || {};
  const a = sheet.anims[anim];
  const row = a.row + (sheet.dirs > 1 ? dir : 0);
  const sx2 = fi * sheet.fw, sy2 = row * sheet.fh;
  const sc = opts.scale || 1;
  if (opts.alpha !== undefined) g.globalAlpha = opts.alpha;
  if (opts.rot) {
    g.save();
    g.translate(Math.round(x), Math.round(y));
    g.rotate(opts.rot);
    g.drawImage(sheet.img, sx2, sy2, sheet.fw, sheet.fh,
                -sheet.ax * sc, -sheet.ay * sc, sheet.fw * sc, sheet.fh * sc);
    g.restore();
  } else {
    g.drawImage(sheet.img, sx2, sy2, sheet.fw, sheet.fh,
                Math.round(x - sheet.ax * sc), Math.round(y - sheet.ay * sc),
                sheet.fw * sc, sheet.fh * sc);
  }
  if (opts.alpha !== undefined) g.globalAlpha = 1;
}

// tint helper (hit flash / chill / shock) using a shared scratch canvas
const _tintC = document.createElement('canvas');
_tintC.width = 96; _tintC.height = 96;
const _tintG = _tintC.getContext('2d');
_tintG.imageSmoothingEnabled = false;

function blitTinted(g, sheet, anim, dir, fi, x, y, tint, alpha, scale) {
  const sc = scale || 1;
  const a = sheet.anims[anim];
  const row = a.row + (sheet.dirs > 1 ? dir : 0);
  _tintG.clearRect(0, 0, 96, 96);
  _tintG.drawImage(sheet.img, fi * sheet.fw, row * sheet.fh, sheet.fw, sheet.fh, 0, 0, sheet.fw, sheet.fh);
  _tintG.globalCompositeOperation = 'source-atop';
  _tintG.fillStyle = tint;
  _tintG.fillRect(0, 0, sheet.fw, sheet.fh);
  _tintG.globalCompositeOperation = 'source-over';
  g.globalAlpha = alpha;
  g.drawImage(_tintC, 0, 0, sheet.fw, sheet.fh,
              Math.round(x - sheet.ax * sc), Math.round(y - sheet.ay * sc),
              sheet.fw * sc, sheet.fh * sc);
  g.globalAlpha = 1;
}
