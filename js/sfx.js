'use strict';
// ---------------------------------------------------------------------------
// sfx.js — procedural WebAudio sound effects + ambient dungeon drone
// ---------------------------------------------------------------------------

const SFX = (function () {
  let ac = null, master = null, muted = false;

  function init() {
    if (ac) return;
    try { ac = new (window.AudioContext || window.webkitAudioContext)(); } catch (e) { return; }
    master = ac.createGain(); master.gain.value = 0.4; master.connect(ac.destination);
    ambient();
  }
  function on() { return ac && !muted; }

  function tone(type, f0, f1, dur, vol, delay) {
    if (!on()) return;
    const t0 = ac.currentTime + (delay || 0);
    const o = ac.createOscillator(), g = ac.createGain();
    o.type = type;
    o.frequency.setValueAtTime(Math.max(1, f0), t0);
    o.frequency.exponentialRampToValueAtTime(Math.max(1, f1), t0 + dur);
    g.gain.setValueAtTime(0.0001, t0);
    g.gain.exponentialRampToValueAtTime(vol, t0 + 0.008);
    g.gain.exponentialRampToValueAtTime(0.0001, t0 + dur);
    o.connect(g); g.connect(master);
    o.start(t0); o.stop(t0 + dur + 0.05);
  }

  let nbuf = null;
  function noiseBuf() {
    if (nbuf) return nbuf;
    nbuf = ac.createBuffer(1, ac.sampleRate, ac.sampleRate);
    const d = nbuf.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    return nbuf;
  }

  function noise(dur, vol, f0, f1, delay, type) {
    if (!on()) return;
    const t0 = ac.currentTime + (delay || 0);
    const src = ac.createBufferSource(); src.buffer = noiseBuf(); src.loop = true;
    const fl = ac.createBiquadFilter(); fl.type = type || 'lowpass';
    fl.frequency.setValueAtTime(Math.max(10, f0), t0);
    fl.frequency.exponentialRampToValueAtTime(Math.max(10, f1), t0 + dur);
    const g = ac.createGain();
    g.gain.setValueAtTime(0.0001, t0);
    g.gain.exponentialRampToValueAtTime(vol, t0 + 0.01);
    g.gain.exponentialRampToValueAtTime(0.0001, t0 + dur);
    src.connect(fl); fl.connect(g); g.connect(master);
    src.start(t0); src.stop(t0 + dur + 0.05);
  }

  function ambient() {
    // low cavern wind
    const g = ac.createGain(); g.gain.value = 0.055; g.connect(master);
    const src = ac.createBufferSource(); src.buffer = noiseBuf(); src.loop = true;
    const fl = ac.createBiquadFilter(); fl.type = 'lowpass'; fl.frequency.value = 240; fl.Q.value = 0.8;
    src.connect(fl); fl.connect(g); src.start();
    const lfo = ac.createOscillator(); lfo.frequency.value = 0.11;
    const lg = ac.createGain(); lg.gain.value = 110;
    lfo.connect(lg); lg.connect(fl.frequency); lfo.start();
    // deep drone
    const o = ac.createOscillator(); o.type = 'sine'; o.frequency.value = 47;
    const og = ac.createGain(); og.gain.value = 0.035;
    o.connect(og); og.connect(master); o.start();
  }

  return {
    init: init,
    toggleMute: function () { muted = !muted; if (master) master.gain.value = muted ? 0 : 0.4; return muted; },
    swing: function () { noise(0.12, 0.25, 1500, 300); },
    hit: function () { noise(0.09, 0.3, 900, 200); tone('square', 160, 60, 0.08, 0.13); },
    hurt: function () { tone('sawtooth', 220, 70, 0.18, 0.24); noise(0.15, 0.2, 700, 100); },
    fireball: function () { noise(0.28, 0.24, 500, 1900); tone('sine', 300, 120, 0.24, 0.1); },
    explosion: function () { noise(0.5, 0.5, 1200, 55); tone('sine', 130, 26, 0.45, 0.4); },
    arc: function () { noise(0.14, 0.3, 3800, 900, 0, 'highpass'); tone('square', 1500, 220, 0.11, 0.09); },
    frost: function () { tone('sine', 850, 1700, 0.2, 0.1); noise(0.24, 0.18, 2800, 6500, 0, 'highpass'); },
    slam: function () { noise(0.42, 0.5, 320, 40); tone('sine', 85, 24, 0.42, 0.5); },
    knives: function () { noise(0.12, 0.2, 2400, 4200, 0, 'highpass'); },
    meteor: function () { noise(0.32, 0.28, 300, 1500); },
    dash: function () { noise(0.16, 0.2, 1900, 400); },
    pickup: function () { tone('sine', 660, 990, 0.12, 0.14); tone('sine', 990, 1320, 0.14, 0.11, 0.07); },
    gem: function () { tone('triangle', 520, 1040, 0.28, 0.18); tone('triangle', 780, 1560, 0.3, 0.14, 0.12); },
    levelup: function () { [440, 550, 660, 880].forEach(function (f, i) { tone('triangle', f, f, 0.26, 0.18, i * 0.09); }); },
    die: function () { tone('sawtooth', 200, 30, 1.2, 0.38); noise(1.0, 0.3, 800, 45); },
    mdie: function () { noise(0.2, 0.24, 500, 80); tone('sawtooth', 140, 40, 0.2, 0.13); },
    shoot: function () { noise(0.08, 0.15, 1200, 2400, 0, 'highpass'); },
    bowshot: function () { noise(0.09, 0.22, 2600, 700, 0, 'bandpass'); tone('triangle', 420, 180, 0.1, 0.09); },
    xbow: function () { noise(0.07, 0.3, 900, 260); tone('square', 620, 140, 0.07, 0.16); },
    reload: function () {
      noise(0.05, 0.14, 2200, 900, 0, 'bandpass');
      tone('square', 180, 300, 0.05, 0.07, 0.18);
      tone('square', 200, 340, 0.05, 0.07, 0.36);
      tone('square', 300, 520, 0.06, 0.1, 0.56);
    },
    equip: function () { tone('square', 300, 220, 0.07, 0.12); noise(0.12, 0.16, 1800, 500); },
    cast: function () { noise(0.14, 0.12, 900, 2600, 0, 'bandpass'); },
  };
})();
