// ---------------------------------------------------------------------------
// sfx.rs — procedural sound effects + ambient dungeon drone.
// The JS version patched WebAudio nodes live; here each named effect is
// rendered once at boot into a PCM buffer (oscillators with exponential pitch
// ramps and gain envelopes + biquad-filtered noise, exactly the graph the JS
// built) and handed to Bevy's audio mixer as an in-memory WAV.
// ---------------------------------------------------------------------------

const SR: u32 = 44100;
pub const MASTER: f32 = 0.4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SfxId {
    Swing,
    Hit,
    Hurt,
    Fireball,
    Explosion,
    Arc,
    Frost,
    Slam,
    Knives,
    Meteor,
    Dash,
    Pickup,
    Gem,
    LevelUp,
    Die,
    MDie,
    Shoot,
    BowShot,
    XBow,
    Reload,
    Equip,
    Cast,
}

pub const SFX_IDS: [SfxId; 22] = [
    SfxId::Swing,
    SfxId::Hit,
    SfxId::Hurt,
    SfxId::Fireball,
    SfxId::Explosion,
    SfxId::Arc,
    SfxId::Frost,
    SfxId::Slam,
    SfxId::Knives,
    SfxId::Meteor,
    SfxId::Dash,
    SfxId::Pickup,
    SfxId::Gem,
    SfxId::LevelUp,
    SfxId::Die,
    SfxId::MDie,
    SfxId::Shoot,
    SfxId::BowShot,
    SfxId::XBow,
    SfxId::Reload,
    SfxId::Equip,
    SfxId::Cast,
];

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Square,
    Sawtooth,
    Triangle,
}

#[derive(Clone, Copy)]
enum Filt {
    Lowpass,
    Highpass,
    Bandpass,
}

enum Part {
    Tone {
        wave: Wave,
        f0: f32,
        f1: f32,
        dur: f32,
        vol: f32,
        delay: f32,
    },
    Noise {
        dur: f32,
        vol: f32,
        f0: f32,
        f1: f32,
        delay: f32,
        filt: Filt,
    },
}

fn tone(wave: Wave, f0: f32, f1: f32, dur: f32, vol: f32, delay: f32) -> Part {
    Part::Tone {
        wave,
        f0,
        f1,
        dur,
        vol,
        delay,
    }
}

fn noise(dur: f32, vol: f32, f0: f32, f1: f32, delay: f32, filt: Filt) -> Part {
    Part::Noise {
        dur,
        vol,
        f0,
        f1,
        delay,
        filt,
    }
}

/// gain envelope matching the JS: 0.0001 -> vol over `attack`, then back down
/// to 0.0001 at `dur`, both as exponential ramps
fn env(t: f32, dur: f32, vol: f32, attack: f32) -> f32 {
    const FLOOR: f32 = 0.0001;
    if t < 0.0 || t > dur {
        return 0.0;
    }
    if t < attack {
        FLOOR * (vol / FLOOR).powf(t / attack)
    } else {
        vol * (FLOOR / vol).powf((t - attack) / (dur - attack).max(1e-4))
    }
}

/// RBJ biquad, coefficients refreshed as the cutoff sweeps
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    fn new() -> Self {
        Biquad {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }
    fn set(&mut self, filt: Filt, freq: f32, q: f32) {
        let f = freq.clamp(10.0, SR as f32 * 0.45);
        let w0 = std::f32::consts::TAU * f / SR as f32;
        let alpha = w0.sin() / (2.0 * q);
        let cw = w0.cos();
        let (b0, b1, b2, a0, a1, a2) = match filt {
            Filt::Lowpass => {
                let b = 1.0 - cw;
                (b / 2.0, b, b / 2.0, 1.0 + alpha, -2.0 * cw, 1.0 - alpha)
            }
            Filt::Highpass => {
                let b = 1.0 + cw;
                (b / 2.0, -b, b / 2.0, 1.0 + alpha, -2.0 * cw, 1.0 - alpha)
            }
            Filt::Bandpass => (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cw, 1.0 - alpha),
        };
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

struct NoiseGen(u32);
impl NoiseGen {
    fn next(&mut self) -> f32 {
        // xorshift white noise
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

fn render(parts: &[Part]) -> Vec<f32> {
    let total = parts
        .iter()
        .map(|p| match p {
            Part::Tone { dur, delay, .. } => dur + delay,
            Part::Noise { dur, delay, .. } => dur + delay,
        })
        .fold(0.0f32, f32::max)
        + 0.05;
    let n = (total * SR as f32) as usize;
    let mut buf = vec![0.0f32; n];
    for part in parts {
        match *part {
            Part::Tone {
                wave,
                f0,
                f1,
                dur,
                vol,
                delay,
            } => {
                let f0 = f0.max(1.0);
                let f1 = f1.max(1.0);
                let start = (delay * SR as f32) as usize;
                let mut phase = 0.0f32;
                for i in 0..((dur * SR as f32) as usize) {
                    let idx = start + i;
                    if idx >= n {
                        break;
                    }
                    let t = i as f32 / SR as f32;
                    let f = f0 * (f1 / f0).powf(t / dur);
                    phase += std::f32::consts::TAU * f / SR as f32;
                    let s = match wave {
                        Wave::Sine => phase.sin(),
                        Wave::Square => {
                            if phase.sin() >= 0.0 {
                                1.0
                            } else {
                                -1.0
                            }
                        }
                        Wave::Sawtooth => {
                            2.0 * (phase / std::f32::consts::TAU
                                - (phase / std::f32::consts::TAU + 0.5).floor())
                        }
                        Wave::Triangle => 2.0 / std::f32::consts::PI * phase.sin().asin(),
                    };
                    buf[idx] += s * env(t, dur, vol, 0.008);
                }
            }
            Part::Noise {
                dur,
                vol,
                f0,
                f1,
                delay,
                filt,
            } => {
                let f0 = f0.max(10.0);
                let f1 = f1.max(10.0);
                let start = (delay * SR as f32) as usize;
                let mut gen = NoiseGen((0x1234_5678 ^ start as u32) | 1);
                let mut bq = Biquad::new();
                let steps = (dur * SR as f32) as usize;
                for i in 0..steps {
                    let idx = start + i;
                    if idx >= n {
                        break;
                    }
                    let t = i as f32 / SR as f32;
                    if i % 32 == 0 {
                        bq.set(filt, f0 * (f1 / f0).powf(t / dur), 1.0);
                    }
                    let s = bq.run(gen.next());
                    buf[idx] += s * env(t, dur, vol, 0.01);
                }
            }
        }
    }
    buf
}

fn wav_bytes(samples: &[f32], gain: f32) -> Vec<u8> {
    let n = samples.len();
    let data_len = n * 2;
    let mut out = Vec::with_capacity(44 + data_len);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SR.to_le_bytes());
    out.extend_from_slice(&(SR * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_len as u32).to_le_bytes());
    for &s in samples {
        let v = (s * gain).clamp(-1.0, 1.0);
        out.extend_from_slice(&((v * 32767.0) as i16).to_le_bytes());
    }
    out
}

fn parts_for(id: SfxId) -> Vec<Part> {
    use Filt::*;
    use Wave::*;
    match id {
        SfxId::Swing => vec![noise(0.12, 0.25, 1500.0, 300.0, 0.0, Lowpass)],
        SfxId::Hit => vec![
            noise(0.09, 0.3, 900.0, 200.0, 0.0, Lowpass),
            tone(Square, 160.0, 60.0, 0.08, 0.13, 0.0),
        ],
        SfxId::Hurt => vec![
            tone(Sawtooth, 220.0, 70.0, 0.18, 0.24, 0.0),
            noise(0.15, 0.2, 700.0, 100.0, 0.0, Lowpass),
        ],
        SfxId::Fireball => vec![
            noise(0.28, 0.24, 500.0, 1900.0, 0.0, Lowpass),
            tone(Sine, 300.0, 120.0, 0.24, 0.1, 0.0),
        ],
        SfxId::Explosion => vec![
            noise(0.5, 0.5, 1200.0, 55.0, 0.0, Lowpass),
            tone(Sine, 130.0, 26.0, 0.45, 0.4, 0.0),
        ],
        SfxId::Arc => vec![
            noise(0.14, 0.3, 3800.0, 900.0, 0.0, Highpass),
            tone(Square, 1500.0, 220.0, 0.11, 0.09, 0.0),
        ],
        SfxId::Frost => vec![
            tone(Sine, 850.0, 1700.0, 0.2, 0.1, 0.0),
            noise(0.24, 0.18, 2800.0, 6500.0, 0.0, Highpass),
        ],
        SfxId::Slam => vec![
            noise(0.42, 0.5, 320.0, 40.0, 0.0, Lowpass),
            tone(Sine, 85.0, 24.0, 0.42, 0.5, 0.0),
        ],
        SfxId::Knives => vec![noise(0.12, 0.2, 2400.0, 4200.0, 0.0, Highpass)],
        SfxId::Meteor => vec![noise(0.32, 0.28, 300.0, 1500.0, 0.0, Lowpass)],
        SfxId::Dash => vec![noise(0.16, 0.2, 1900.0, 400.0, 0.0, Lowpass)],
        SfxId::Pickup => vec![
            tone(Sine, 660.0, 990.0, 0.12, 0.14, 0.0),
            tone(Sine, 990.0, 1320.0, 0.14, 0.11, 0.07),
        ],
        SfxId::Gem => vec![
            tone(Triangle, 520.0, 1040.0, 0.28, 0.18, 0.0),
            tone(Triangle, 780.0, 1560.0, 0.3, 0.14, 0.12),
        ],
        SfxId::LevelUp => vec![
            tone(Triangle, 440.0, 440.0, 0.26, 0.18, 0.0),
            tone(Triangle, 550.0, 550.0, 0.26, 0.18, 0.09),
            tone(Triangle, 660.0, 660.0, 0.26, 0.18, 0.18),
            tone(Triangle, 880.0, 880.0, 0.26, 0.18, 0.27),
        ],
        SfxId::Die => vec![
            tone(Sawtooth, 200.0, 30.0, 1.2, 0.38, 0.0),
            noise(1.0, 0.3, 800.0, 45.0, 0.0, Lowpass),
        ],
        SfxId::MDie => vec![
            noise(0.2, 0.24, 500.0, 80.0, 0.0, Lowpass),
            tone(Sawtooth, 140.0, 40.0, 0.2, 0.13, 0.0),
        ],
        SfxId::Shoot => vec![noise(0.08, 0.15, 1200.0, 2400.0, 0.0, Highpass)],
        SfxId::BowShot => vec![
            noise(0.09, 0.22, 2600.0, 700.0, 0.0, Bandpass),
            tone(Triangle, 420.0, 180.0, 0.1, 0.09, 0.0),
        ],
        SfxId::XBow => vec![
            noise(0.07, 0.3, 900.0, 260.0, 0.0, Lowpass),
            tone(Square, 620.0, 140.0, 0.07, 0.16, 0.0),
        ],
        SfxId::Reload => vec![
            noise(0.05, 0.14, 2200.0, 900.0, 0.0, Bandpass),
            tone(Square, 180.0, 300.0, 0.05, 0.07, 0.18),
            tone(Square, 200.0, 340.0, 0.05, 0.07, 0.36),
            tone(Square, 300.0, 520.0, 0.06, 0.1, 0.56),
        ],
        SfxId::Equip => vec![
            tone(Square, 300.0, 220.0, 0.07, 0.12, 0.0),
            noise(0.12, 0.16, 1800.0, 500.0, 0.0, Lowpass),
        ],
        SfxId::Cast => vec![noise(0.14, 0.12, 900.0, 2600.0, 0.0, Bandpass)],
    }
}

pub fn bake(id: SfxId) -> Vec<u8> {
    wav_bytes(&render(&parts_for(id)), 1.0)
}

/// low cavern wind + deep drone, looped seamlessly over one LFO period
pub fn bake_ambient() -> Vec<u8> {
    let period = 1.0 / 0.11; // LFO period from the JS patch
    let n = (period * SR as f32) as usize;
    let mut buf = vec![0.0f32; n];
    let mut gen = NoiseGen(0xBEEF_CAFE);
    let mut bq = Biquad::new();
    for i in 0..n {
        let t = i as f32 / SR as f32;
        if i % 32 == 0 {
            let lfo = (std::f32::consts::TAU * 0.11 * t).sin();
            bq.set(Filt::Lowpass, 240.0 + lfo * 110.0, 0.8);
        }
        let wind = bq.run(gen.next()) * 0.055;
        let drone = (std::f32::consts::TAU * 47.0 * t).sin() * 0.035;
        buf[i] = wind + drone;
    }
    // short crossfade at the seam so the noise loop doesn't click
    let fade = (0.2 * SR as f32) as usize;
    for i in 0..fade {
        let k = i as f32 / fade as f32;
        buf[i] = buf[i] * k + buf[n - fade + i] * (1.0 - k);
    }
    wav_bytes(&buf, 1.0)
}
