// ---------------------------------------------------------------------------
// sprites.rs — all pixel art is baked procedurally into spritesheets at boot.
// Characters are drawn by a parametric pixel-skeleton (head/torso/arms/legs)
// so run, attack, cast, slam and dash cycles animate naturally in 8 directions.
// ---------------------------------------------------------------------------

use crate::canvas::Canvas;
use crate::util::*;
use macroquad::prelude::*;

pub const OUTLINE_COL: &str = "#0b0a13";

// ============================================================================
// sheet metadata + runtime blitting
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum AnimId {
    Idle,
    Run,
    Melee,
    Cast,
    Slam,
    Dash,
    Attack,
    A, // single-anim effect sheets
}

#[derive(Clone, Copy)]
pub struct Anim {
    pub row: u16,
    pub frames: u16,
    pub fps: f32,
    pub looped: bool,
}

pub struct Sheet {
    pub tex: Texture2D,
    pub white: Option<Texture2D>, // silhouette for tinting
    pub fw: f32,
    pub fh: f32,
    pub ax: f32,
    pub ay: f32,
    pub dirs: u16,
    pub anims: Vec<(AnimId, Anim)>,
}

impl Sheet {
    pub fn anim(&self, id: AnimId) -> Option<&Anim> {
        self.anims.iter().find(|(k, _)| *k == id).map(|(_, a)| a)
    }
    pub fn anim_or_idle(&self, id: AnimId) -> (AnimId, &Anim) {
        match self.anim(id) {
            Some(a) => (id, a),
            None => (AnimId::Idle, self.anim(AnimId::Idle).unwrap()),
        }
    }
}

// pick frame index: loop anims take running seconds, one-shots take 0..1 progress
pub fn frame_of(sheet: &Sheet, id: AnimId, tv: f32) -> u16 {
    let a = sheet.anim(id).unwrap();
    if a.looped {
        ((tv * a.fps) as i64).rem_euclid(a.frames as i64) as u16
    } else {
        ((tv * a.frames as f32) as i64).clamp(0, a.frames as i64 - 1) as u16
    }
}

pub struct BlitOpts {
    pub scale: f32,
    pub alpha: f32,
    pub rot: Option<f32>,
}

impl Default for BlitOpts {
    fn default() -> Self {
        BlitOpts {
            scale: 1.0,
            alpha: 1.0,
            rot: None,
        }
    }
}

pub fn blit(sheet: &Sheet, id: AnimId, dir: usize, fi: u16, x: f32, y: f32, opts: BlitOpts) {
    blit_tex(&sheet.tex, sheet, id, dir, fi, x, y, opts, WHITE);
}

pub fn blit_tinted(
    sheet: &Sheet,
    id: AnimId,
    dir: usize,
    fi: u16,
    x: f32,
    y: f32,
    tint: Color,
    alpha: f32,
    scale: f32,
) {
    if let Some(white) = &sheet.white {
        blit_tex(
            white,
            sheet,
            id,
            dir,
            fi,
            x,
            y,
            BlitOpts {
                scale,
                alpha,
                rot: None,
            },
            tint,
        );
    }
}

fn blit_tex(
    tex: &Texture2D,
    sheet: &Sheet,
    id: AnimId,
    dir: usize,
    fi: u16,
    x: f32,
    y: f32,
    opts: BlitOpts,
    tint: Color,
) {
    let a = sheet.anim(id).unwrap();
    let row = a.row as usize + if sheet.dirs > 1 { dir } else { 0 };
    let src = Rect::new(
        fi as f32 * sheet.fw,
        row as f32 * sheet.fh,
        sheet.fw,
        sheet.fh,
    );
    let sc = opts.scale;
    let color = Color::new(tint.r, tint.g, tint.b, tint.a * opts.alpha);
    if let Some(rot) = opts.rot {
        let px = x.round();
        let py = y.round();
        draw_texture_ex(
            tex,
            px - sheet.ax * sc,
            py - sheet.ay * sc,
            color,
            DrawTextureParams {
                source: Some(src),
                dest_size: Some(vec2(sheet.fw * sc, sheet.fh * sc)),
                rotation: rot,
                pivot: Some(vec2(px, py)),
                ..Default::default()
            },
        );
    } else {
        draw_texture_ex(
            tex,
            (x - sheet.ax * sc).round(),
            (y - sheet.ay * sc).round(),
            color,
            DrawTextureParams {
                source: Some(src),
                dest_size: Some(vec2(sheet.fw * sc, sheet.fh * sc)),
                ..Default::default()
            },
        );
    }
}

// ============================================================================
// ACTORS — parametric pixel humanoid
// ============================================================================

#[derive(Clone, Copy, PartialEq)]
pub enum Weapon {
    None,
    Sword,
    Bow,
}

pub struct Pal {
    cloth: Rgba,
    cloth_d: Rgba,
    hood: Rgba,
    hood_d: Rgba,
    pants: Rgba,
    boots: Rgba,
    skin: Rgba,
    sleeve: Rgba,
    belt: Option<Rgba>,
    trim: Option<Rgba>,
    eyes: Rgba,
    scarf: Option<Rgba>,
    steel: Option<Rgba>,
    glow: Option<Rgba>,
    face: Option<Rgba>,
    smear: Option<Rgba>,
    wood: Option<Rgba>,
}

pub struct ActorDef {
    is_player: bool,
    weapon: Weapon,
    wlen: f32,
    hunch: bool,
    arms_forward: bool,
    robe: bool,
    pal: Pal,
}

fn pal_base() -> Pal {
    Pal {
        cloth: [0; 4],
        cloth_d: [0; 4],
        hood: [0; 4],
        hood_d: [0; 4],
        pants: [0; 4],
        boots: [0; 4],
        skin: [0; 4],
        sleeve: [0; 4],
        belt: None,
        trim: None,
        eyes: [0; 4],
        scarf: None,
        steel: None,
        glow: None,
        face: None,
        smear: None,
        wood: None,
    }
}

fn actor_defs(kind: &str) -> ActorDef {
    match kind {
        "player" => ActorDef {
            is_player: true,
            weapon: Weapon::Sword,
            wlen: 9.0,
            hunch: false,
            arms_forward: false,
            robe: false,
            pal: Pal {
                cloth: hex("#39405e"),
                cloth_d: hex("#252a44"),
                hood: hex("#2c3050"),
                hood_d: hex("#1d2038"),
                pants: hex("#2a2438"),
                boots: hex("#241f2e"),
                skin: hex("#c19a6b"),
                sleeve: hex("#333a56"),
                belt: Some(hex("#6b4f2a")),
                trim: Some(hex("#a07a40")),
                eyes: hex("#7ff3ff"),
                scarf: Some(hex("#a83232")),
                steel: Some(hex("#c8d2dd")),
                glow: Some(hex("#bfe6ff")),
                face: Some(hex("#141126")),
                smear: Some(hex("#cfe8ff")),
                wood: None,
            },
        },
        "zombie" => ActorDef {
            is_player: false,
            weapon: Weapon::None,
            wlen: 0.0,
            hunch: true,
            arms_forward: true,
            robe: false,
            pal: Pal {
                cloth: hex("#4a4238"),
                cloth_d: hex("#332e26"),
                hood: hex("#7d8f5f"),
                hood_d: hex("#5a6a44"),
                pants: hex("#3a3630"),
                boots: hex("#2a2620"),
                skin: hex("#7d8f5f"),
                sleeve: hex("#7d8f5f"),
                trim: Some(hex("#5a3030")),
                eyes: hex("#d8e84a"),
                face: Some(hex("#3d4a2c")),
                ..pal_base()
            },
        },
        "skeleton" => ActorDef {
            is_player: false,
            weapon: Weapon::Sword,
            wlen: 8.0,
            hunch: false,
            arms_forward: false,
            robe: false,
            pal: Pal {
                cloth: hex("#5a5f6e"),
                cloth_d: hex("#3d4150"),
                hood: hex("#d6cdb4"),
                hood_d: hex("#a29a83"),
                pants: hex("#cfc7b2"),
                boots: hex("#a29a83"),
                skin: hex("#d6cdb4"),
                sleeve: hex("#cfc7b2"),
                trim: Some(hex("#6e5a3a")),
                eyes: hex("#ff6a4a"),
                face: Some(hex("#242020")),
                steel: Some(hex("#9aa4b0")),
                smear: Some(hex("#c8d2dd")),
                ..pal_base()
            },
        },
        "archer" => ActorDef {
            is_player: false,
            weapon: Weapon::Bow,
            wlen: 0.0,
            hunch: false,
            arms_forward: false,
            robe: false,
            pal: Pal {
                cloth: hex("#454a3a"),
                cloth_d: hex("#2f332a"),
                hood: hex("#3a4032"),
                hood_d: hex("#282c22"),
                pants: hex("#b8b09a"),
                boots: hex("#8e8672"),
                skin: hex("#d6cdb4"),
                sleeve: hex("#cfc7b2"),
                trim: Some(hex("#6e5a3a")),
                eyes: hex("#ffb03c"),
                face: Some(hex("#1c1c16")),
                wood: Some(hex("#6b4a2a")),
                ..pal_base()
            },
        },
        "cultist" => ActorDef {
            is_player: false,
            weapon: Weapon::None,
            wlen: 0.0,
            hunch: false,
            arms_forward: false,
            robe: true,
            pal: Pal {
                cloth: hex("#3c2438"),
                cloth_d: hex("#2a1828"),
                hood: hex("#3c2438"),
                hood_d: hex("#281424"),
                pants: hex("#2a1828"),
                boots: hex("#2a1828"),
                skin: hex("#9a8f9a"),
                sleeve: hex("#332030"),
                trim: Some(hex("#7a3a5a")),
                eyes: hex("#c86bff"),
                face: Some(hex("#191022")),
                glow: Some(hex("#c86bff")),
                ..pal_base()
            },
        },
        _ => unreachable!(),
    }
}

const PLAYER_ANIMS: [(AnimId, u16, f32, bool); 6] = [
    (AnimId::Idle, 4, 6.0, true),
    (AnimId::Run, 8, 14.0, true),
    (AnimId::Melee, 5, 16.0, false),
    (AnimId::Cast, 5, 12.0, false),
    (AnimId::Slam, 6, 12.0, false),
    (AnimId::Dash, 3, 18.0, false),
];
const MONSTER_ANIMS: [(AnimId, u16, f32, bool); 4] = [
    (AnimId::Idle, 4, 5.0, true),
    (AnimId::Run, 6, 9.0, true),
    (AnimId::Attack, 5, 9.0, false),
    (AnimId::Cast, 5, 8.0, false),
];

#[derive(Clone, Copy)]
enum Hand {
    Off { fwd: f32, side: f32, up: f32 },
    Ang { ang: f32, ext: f32 },
}

struct Pose {
    feet: [[f32; 2]; 2],
    hands: [Hand; 2],
    bob: f32,
    crouch: f32,
    lean: f32,
    weapon_ang: Option<f32>,
    smear: f32,
    glow: f32,
    y_off: f32,
    scarf: f32,
    stream: bool,
}

fn actor_pose(def: &ActorDef, anim: AnimId, t: f32, f: usize) -> Pose {
    let mut p = Pose {
        feet: [[0.0, 0.0], [0.0, 0.0]],
        hands: [
            Hand::Off {
                fwd: 0.0,
                side: 1.0,
                up: 3.5,
            },
            Hand::Off {
                fwd: 0.0,
                side: 1.0,
                up: 3.5,
            },
        ],
        bob: 0.0,
        crouch: 0.0,
        lean: 0.0,
        weapon_ang: None,
        smear: 0.0,
        glow: 0.0,
        y_off: 0.0,
        scarf: t * TAU32,
        stream: false,
    };
    let rest_ang = 2.5; // sword held low behind when not attacking
    match anim {
        AnimId::Idle => {
            p.bob = ((t * TAU32).sin() * 0.9).round();
            if def.weapon == Weapon::Sword {
                p.weapon_ang = Some(rest_ang);
            }
            if def.arms_forward {
                p.hands = [
                    Hand::Off {
                        fwd: 3.0,
                        side: 0.5,
                        up: 5.5,
                    },
                    Hand::Off {
                        fwd: 3.5,
                        side: 0.5,
                        up: 5.0,
                    },
                ];
            }
        }
        AnimId::Run => {
            let ph = t * TAU32;
            let spd = if def.hunch { 0.8 } else { 1.0 };
            p.feet[0] = [ph.sin() * 3.0 * spd, ph.cos().max(0.0) * 2.0];
            p.feet[1] = [
                (ph + std::f32::consts::PI).sin() * 3.0 * spd,
                (ph + std::f32::consts::PI).cos().max(0.0) * 2.0,
            ];
            p.bob = -ph.sin().abs() * 1.4;
            p.lean = 1.5;
            if def.arms_forward {
                p.hands = [
                    Hand::Off {
                        fwd: 3.0 + ph.sin() * 0.8,
                        side: 0.5,
                        up: 5.5,
                    },
                    Hand::Off {
                        fwd: 3.5 - ph.sin() * 0.8,
                        side: 0.5,
                        up: 5.0,
                    },
                ];
            } else {
                p.hands = [
                    Hand::Off {
                        fwd: (ph + std::f32::consts::PI).sin() * 2.4,
                        side: 1.0,
                        up: 4.0,
                    },
                    Hand::Off {
                        fwd: ph.sin() * 2.4,
                        side: 1.0,
                        up: 4.0,
                    },
                ];
            }
            if def.weapon == Weapon::Sword {
                p.weapon_ang = Some(rest_ang);
            }
        }
        AnimId::Melee | AnimId::Attack => {
            if def.weapon == Weapon::Sword {
                let ang = [-2.4, -2.9, 0.5, 1.3, 1.0];
                let lean = [-1.0, -1.5, 2.5, 1.5, 0.5];
                let smr = [0.0, 0.0, 1.0, 0.4, 0.0];
                p.weapon_ang = Some(ang[f]);
                p.lean = lean[f];
                p.smear = smr[f];
                p.hands[0] = Hand::Off {
                    fwd: 1.0,
                    side: -1.0,
                    up: 4.0,
                };
            } else if def.weapon == Weapon::Bow {
                p.hands[0] = Hand::Off {
                    fwd: 4.0,
                    side: 0.0,
                    up: 5.0,
                }; // bow arm
                let pull = [1.0, 0.5, 0.0, 3.5, 3.0][f]; // draw then release
                p.hands[1] = Hand::Off {
                    fwd: pull,
                    side: 0.5,
                    up: 5.0,
                };
                p.lean = 1.0;
            } else {
                // claw / lunge
                let fw = [-1.0, -2.0, 4.5, 3.5, 1.0][f];
                p.hands = [
                    Hand::Off {
                        fwd: fw,
                        side: 0.6,
                        up: 5.5,
                    },
                    Hand::Off {
                        fwd: fw + 0.5,
                        side: 0.6,
                        up: 5.0,
                    },
                ];
                p.lean = [-1.0, -2.0, 3.0, 2.0, 0.5][f];
            }
        }
        AnimId::Cast => {
            let gl = [0.5, 0.9, 1.3, 1.6, 0.0][f];
            let fw = [1.0, 2.0, 3.0, 4.5, 3.0][f];
            p.glow = gl;
            p.hands = [
                Hand::Off {
                    fwd: fw - 0.5,
                    side: 0.3,
                    up: 6.0,
                },
                Hand::Off {
                    fwd: fw,
                    side: 0.3,
                    up: 6.5,
                },
            ];
            p.lean = if f >= 3 { 1.5 } else { -0.5 };
            if def.weapon == Weapon::Sword {
                p.weapon_ang = Some(rest_ang);
            }
        }
        AnimId::Slam => {
            let y_off = [-2.0, -5.0, -4.0, 0.0, 0.0, 0.0];
            let cr = [0.0, 0.0, 0.0, 3.0, 2.0, 1.0];
            let ang = [-2.6, -3.0, -2.0, 0.9, 1.0, 0.8];
            let smr = [0.0, 0.0, 0.0, 1.0, 0.4, 0.0];
            p.y_off = y_off[f];
            p.crouch = cr[f];
            p.weapon_ang = Some(ang[f]);
            p.smear = smr[f];
            p.hands[0] = Hand::Off {
                fwd: 1.5,
                side: -0.5,
                up: if f >= 3 { 2.0 } else { 6.0 },
            };
            p.lean = if f >= 3 { 2.0 } else { 0.0 };
        }
        AnimId::Dash => {
            p.lean = 4.0;
            p.stream = true;
            p.feet = [[-3.0, 1.0], [-2.0, 0.5]];
            p.hands = [
                Hand::Off {
                    fwd: -2.0,
                    side: 1.0,
                    up: 5.0,
                },
                Hand::Off {
                    fwd: -2.5,
                    side: 1.0,
                    up: 5.0,
                },
            ];
            p.bob = -1.0;
            if def.weapon == Weapon::Sword {
                p.weapon_ang = Some(2.8);
            }
        }
        AnimId::A => {}
    }
    p
}

fn draw_actor_frame(g: &mut Canvas, ax0: f32, ay0: f32, fx: f32, fy: f32, p: &Pose, def: &ActorDef) {
    let pal = &def.pal;
    let rx = -fy;
    let ry = fx;
    let ay = ay0 + p.y_off;
    let ax = ax0;
    let crouch = p.crouch;
    let bob = p.bob;
    let hunch = if def.hunch { 2.0 } else { 0.0 };
    let hip_y = ay - 8.0 + crouch;
    let sh_y = ay - 13.0 + crouch + bob + hunch;
    let cx = ax + fx * p.lean;
    let towards = fy > 0.15;
    let near_side: f32 = if ry >= 0.0 { 1.0 } else { -1.0 };
    let base_ang = fy.atan2(fx);

    // -- legs (hidden under a robe) --
    if !def.robe {
        let order = [-near_side, near_side];
        for &s in order.iter() {
            let i = if s < 0.0 { 0 } else { 1 };
            let hx = ax + rx * 1.5 * s;
            let hy = hip_y + ry * 1.5 * s;
            let ffwd = p.feet[i][0];
            let lift = p.feet[i][1];
            let fpx = ax + rx * 2.2 * s + fx * ffwd;
            let fpy = ay + ry * 2.2 * s + fy * ffwd - lift;
            g.pline(hx, hy, fpx, fpy - 1.0, pal.pants, 2);
            g.p(fpx - 1.0, fpy - 1.0, pal.boots, 2, 2);
        }
    }

    // -- torso / cloak / robe --
    let bottom = if def.robe {
        ay - 1.0
    } else {
        (hip_y + 2.0).round()
    };
    let mut y = sh_y.round() as i32;
    while y as f32 <= bottom {
        let t01 = (y as f32 - sh_y) / (bottom - sh_y).max(1.0);
        let w = if def.robe {
            2.2 + t01 * 2.4
        } else {
            2.4 + t01 * 1.4
        };
        let x0 = (cx - w).round() as i32;
        let x1 = (cx + w).round() as i32;
        for x in x0..=x1 {
            if def.robe && y as f32 == bottom && (x + y).rem_euclid(3) == 0 {
                continue; // ragged hem
            }
            g.px1(
                x as f32,
                y as f32,
                if x as f32 > cx + w * 0.2 {
                    pal.cloth_d
                } else {
                    pal.cloth
                },
            );
        }
        y += 1;
    }
    // belt / trim
    if !def.robe {
        g.p(
            (cx - 2.0).round(),
            (hip_y + 1.0).round(),
            pal.belt.unwrap_or(pal.cloth_d),
            5,
            1,
        );
        g.p(
            cx.round(),
            (hip_y + 1.0).round(),
            pal.trim.unwrap_or(hex("#8a6a3a")),
            1,
            1,
        );
    } else {
        g.p(
            (cx - 2.0).round(),
            (sh_y + 4.0).round(),
            pal.trim.unwrap_or(hex("#8a6a3a")),
            5,
            1,
        );
    }
    // subtle top-left light on shoulders
    g.p(
        (cx - 2.0).round(),
        sh_y.round(),
        shade(pal.cloth, 1.35),
        2,
        1,
    );

    // -- arms --
    let hand_pos = |h: &Hand, s: f32| -> [f32; 4] {
        let sx = cx + rx * 3.0 * s;
        let sy = sh_y + 1.0 + ry * 3.0 * s;
        match h {
            Hand::Ang { ang, ext } => [sx + ang.cos() * ext, sy + ang.sin() * ext, sx, sy],
            Hand::Off { fwd, side, up } => [
                sx + fx * fwd + rx * side * s,
                sy + fy * fwd + ry * side * s + (7.0 - up),
                sx,
                sy,
            ],
        }
    };
    let mut hands = [p.hands[0], p.hands[1]];
    let mut wang: Option<f32> = None;
    if def.weapon == Weapon::Sword {
        if let Some(wa) = p.weapon_ang {
            let w = base_ang + wa;
            wang = Some(w);
            hands[1] = Hand::Ang { ang: w, ext: 4.0 };
        }
    }
    let draw_arm = |g: &mut Canvas, s: f32| -> [f32; 4] {
        let h = hands[if s < 0.0 { 0 } else { 1 }];
        let hp = hand_pos(&h, s);
        g.pline(hp[2], hp[3], hp[0], hp[1], pal.sleeve, 1);
        g.px1(hp[0], hp[1], pal.skin);
        hp
    };
    draw_arm(g, -near_side);

    // -- head --
    let hx = (cx + fx * 1.5).round();
    let hy = (sh_y - 4.0 + hunch * 0.5).round();
    g.fill_circle(hx, hy, 3.0, pal.hood);
    // hood shading on the right/back
    g.p(hx + 2.0, hy - 1.0, pal.hood_d, 1, 3);
    g.p(hx + 1.0, hy + 2.0, pal.hood_d, 2, 1);
    g.p(hx - (fx * 2.0).round(), hy - 2.0, pal.hood_d, 1, 1); // hood peak shadow
    if towards {
        let fcx = hx + (fx * 1.2).round();
        g.p(fcx - 1.0, hy, pal.face.unwrap_or(hex("#161226")), 3, 2);
        g.px1((hx + fx * 1.2 + rx).round(), hy, pal.eyes);
        g.px1((hx + fx * 1.2 - rx).round(), hy, pal.eyes);
    }

    // -- scarf (accent, trails opposite facing) --
    if let Some(scarf) = pal.scarf {
        for i in 0..3 {
            let wob = (p.scarf + i as f32 * 1.3).sin() * if p.stream { 0.5 } else { 1.0 };
            g.p(
                (hx - fx * (2.5 + i as f32 * 2.0)).round(),
                (hy + 2.0 + i as f32 * if p.stream { 0.1 } else { 0.6 } + wob).round(),
                if i == 2 { shade(scarf, 0.7) } else { scarf },
                2,
                1,
            );
        }
    }

    let _near_hp = draw_arm(g, near_side);

    // -- weapon --
    if def.weapon == Weapon::Sword {
        if let Some(wang) = wang {
            // weapon base is where the weapon hand (hands[1], s = 1) sits
            let b = hand_pos(&hands[1], 1.0);
            let (wx, wy) = (b[0], b[1]);
            let len = if def.wlen > 0.0 { def.wlen } else { 8.0 };
            let tx = wx + wang.cos() * len;
            let ty = wy + wang.sin() * len;
            g.pline(wx, wy, tx, ty, pal.steel.unwrap_or(hex("#c8d2dd")), 1);
            g.px1(
                lerp(wx, tx, 0.85).round(),
                lerp(wy, ty, 0.85).round(),
                hex("#f0f6ff"),
            );
            g.px1(
                (wx - wang.sin()).round(),
                (wy + wang.cos()).round(),
                pal.trim.unwrap_or(hex("#8a6a3a")),
            );
            g.px1(
                (wx + wang.sin()).round(),
                (wy - wang.cos()).round(),
                pal.trim.unwrap_or(hex("#8a6a3a")),
            );
            if p.smear > 0.0 {
                g.alpha = 0.45 * p.smear;
                let mut a = -1.0f32;
                while a < 0.0 {
                    g.p(
                        (wx + (wang + a).cos() * (len - 1.0)).round(),
                        (wy + (wang + a).sin() * (len - 1.0)).round(),
                        pal.smear.unwrap_or(hex("#cfe8ff")),
                        2,
                        2,
                    );
                    a += 0.11;
                }
                g.alpha = 1.0;
            }
        }
    } else if def.weapon == Weapon::Bow {
        let bp = hand_pos(&hands[0], -1.0);
        let (bx, by) = (bp[0], bp[1]);
        let wood = pal.wood.unwrap_or(hex("#6b4a2a"));
        g.pline(bx, by - 4.0, bx + (fx * 2.0).round(), by, wood, 1);
        g.pline(bx + (fx * 2.0).round(), by, bx, by + 4.0, wood, 1);
        g.pline(bx, by - 4.0, bx, by + 4.0, hex("#c8c8b8"), 1);
    }

    // -- cast glow --
    if p.glow > 0.0 {
        let hp2 = hand_pos(&hands[1], 1.0);
        g.alpha = clamp01(p.glow * 0.7);
        g.fill_circle(
            hp2[0] + fx,
            hp2[1] + fy,
            1.0 + p.glow,
            pal.glow.unwrap_or(hex("#bfe6ff")),
        );
        g.alpha = 1.0;
        g.px1(hp2[0], hp2[1], hex("#ffffff"));
    }
}

fn bake_actor(def: &ActorDef) -> Sheet {
    let (fw, fh, axr, ayr) = (44, 40, 22.0, 34.0);
    let anims: &[(AnimId, u16, f32, bool)] = if def.is_player {
        &PLAYER_ANIMS
    } else {
        &MONSTER_ANIMS
    };
    let max_frames = anims.iter().map(|a| a.1).max().unwrap() as i32;
    let mut c = Canvas::new(fw * max_frames, fh * anims.len() as i32 * 8);
    let mut meta_anims = Vec::new();
    let mut row_base: u16 = 0;
    for &(name, frames, fps, looped) in anims {
        meta_anims.push((
            name,
            Anim {
                row: row_base,
                frames,
                fps,
                looped,
            },
        ));
        for d in 0..8usize {
            let (fvx, fvy) = dir_vec(d);
            for f in 0..frames {
                let pose = actor_pose(def, name, f as f32 / frames as f32, f as usize);
                let mut fc = Canvas::new(fw, fh);
                draw_actor_frame(&mut fc, axr, ayr, fvx, fvy, &pose, def);
                fc.outline(hex(OUTLINE_COL));
                c.blit(&fc, f as i32 * fw, (row_base as i32 + d as i32) * fh);
            }
        }
        row_base += 8;
    }
    Sheet {
        white: Some(c.silhouette().to_texture()),
        tex: c.to_texture(),
        fw: fw as f32,
        fh: fh as f32,
        ax: axr,
        ay: ayr,
        dirs: 8,
        anims: meta_anims,
    }
}

// -- bloater: a shambling gas-bloated corpse, custom body --------------------
fn bake_bloater() -> Sheet {
    let (fw, fh, axr, ayr) = (44, 40, 22.0f32, 34.0f32);
    let anims = [(AnimId::Idle, 4u16, 5.0f32), (AnimId::Run, 6, 10.0)];
    let mut c = Canvas::new(fw * 6, fh * 2 * 8);
    let mut meta_anims = Vec::new();
    let mut row_base: u16 = 0;
    for &(name, frames, fps) in anims.iter() {
        meta_anims.push((
            name,
            Anim {
                row: row_base,
                frames,
                fps,
                looped: true,
            },
        ));
        for d in 0..8usize {
            let (fx, fy) = dir_vec(d);
            for f in 0..frames {
                let t = f as f32 / frames as f32;
                let ph = t * TAU32;
                let mut fc = Canvas::new(fw, fh);
                let wob = if name == AnimId::Run {
                    ph.sin()
                } else {
                    ph.sin() * 0.4
                };
                let cy = ayr - 7.0 + wob.abs();
                // legs
                let mut s = -1.0f32;
                while s <= 1.0 {
                    let step = if name == AnimId::Run {
                        (ph + if s > 0.0 { std::f32::consts::PI } else { 0.0 }).sin() * 2.0
                    } else {
                        0.0
                    };
                    fc.pline(
                        axr + s * 2.0 - fy * 2.0 * s,
                        cy + 3.0,
                        axr + s * 3.0 + fx * step,
                        ayr - 1.0,
                        hex("#5a5040"),
                        2,
                    );
                    s += 2.0;
                }
                // bloated body
                fc.fill_ellipse(axr, cy, 6.0 + wob * 0.6, 5.0 - wob * 0.4, hex("#a0955a"));
                fc.fill_ellipse(axr - 1.0, cy - 1.0, 4.0, 3.0, hex("#b8ad6e"));
                // gut wound + pustules
                fc.p(axr + (fx * 3.0).round() - 1.0, cy + 1.0, hex("#7a3a2a"), 3, 2);
                fc.p(axr - 3.0, cy - 2.0, hex("#d8c86b"), 2, 1);
                fc.p(axr + 3.0, cy, hex("#d8c86b"), 1, 2);
                fc.p(axr - 1.0, cy + 3.0, hex("#d8c86b"), 1, 1);
                // tiny head
                fc.fill_circle(
                    axr + (fx * 4.0).round(),
                    cy - 4.0 + (fy * 2.0).round(),
                    2.0,
                    hex("#8f855a"),
                );
                if fy > 0.15 {
                    fc.px1(
                        axr + (fx * 4.0).round(),
                        cy - 4.0 + (fy * 2.0).round(),
                        hex("#e8f04a"),
                    );
                }
                fc.outline(hex(OUTLINE_COL));
                c.blit(&fc, f as i32 * fw, (row_base as i32 + d as i32) * fh);
            }
        }
        row_base += 8;
    }
    Sheet {
        white: Some(c.silhouette().to_texture()),
        tex: c.to_texture(),
        fw: fw as f32,
        fh: fh as f32,
        ax: axr,
        ay: ayr,
        dirs: 8,
        anims: meta_anims,
    }
}

// ============================================================================
// EFFECT SHEETS
// ============================================================================

fn one_anim_sheet(c: Canvas, fw: i32, fh: i32, ax: f32, ay: f32, frames: u16, fps: f32, looped: bool) -> Sheet {
    Sheet {
        tex: c.to_texture(),
        white: None,
        fw: fw as f32,
        fh: fh as f32,
        ax,
        ay,
        dirs: 1,
        anims: vec![(
            AnimId::A,
            Anim {
                row: 0,
                frames,
                fps,
                looped,
            },
        )],
    }
}

fn bake_explosion(size: i32, nf: u16) -> Sheet {
    let cols = [
        hex("#fff7d0"),
        hex("#ffd27a"),
        hex("#ff9a3c"),
        hex("#e0561f"),
        hex("#7a2a1a"),
        hex("#3a2027"),
    ];
    let half = size as f32 / 2.0;
    let mut c = Canvas::new(size * nf as i32, size);
    for f in 0..nf {
        let t = f as f32 / (nf - 1) as f32;
        let cx = f as f32 * size as f32 + half;
        let cy = half;
        let r = lerp(4.0, half - 4.0, t.powf(0.7));
        let mut rnd = Mulberry32::new(f as u32 * 7 + 13);
        if t < 0.55 {
            c.fill_circle(cx, cy, r, cols[3]);
            c.fill_circle(cx, cy, r * 0.75, cols[2]);
            c.fill_circle(cx - r * 0.15, cy - r * 0.15, r * 0.45, cols[1]);
            if t < 0.3 {
                c.fill_circle(cx, cy, r * 0.3, cols[0]);
            }
        }
        let nring = 12 + f as i32 * 3;
        for _ in 0..nring {
            let a = rnd.next() * TAU32;
            let rr = r * (0.8 + rnd.next() * 0.4);
            let col = if t < 0.5 {
                cols[1 + (rnd.next() * 3.0) as usize]
            } else if rnd.next() < 0.5 {
                cols[4]
            } else {
                cols[5]
            };
            let w = if rnd.next() < 0.3 { 2 } else { 1 };
            c.p(cx + a.cos() * rr, cy + a.sin() * rr * 0.75, col, w, 1);
        }
        if t >= 0.4 {
            for _ in 0..8 {
                let a = rnd.next() * TAU32;
                let rr = r * 0.6 * rnd.next();
                let col = if rnd.next() < 0.5 {
                    cols[5]
                } else {
                    hex("#2a2430")
                };
                c.fill_circle(
                    cx + a.cos() * rr,
                    cy + a.sin() * rr * 0.7 - t * 5.0,
                    1.0 + rnd.next() * 3.0 * t,
                    col,
                );
            }
        }
    }
    one_anim_sheet(c, size, size, half, half, nf, 22.0, false)
}

fn bake_frost_nova() -> Sheet {
    let (fw, fh, nf) = (128, 72, 9u16);
    let mut c = Canvas::new(fw * nf as i32, fh);
    let cols = [hex("#eafcff"), hex("#9be8ff"), hex("#5ac8f0"), hex("#2a7ea8")];
    for f in 0..nf {
        let t = f as f32 / (nf - 1) as f32;
        let cx = f as f32 * fw as f32 + fw as f32 / 2.0;
        let cy = fh as f32 / 2.0;
        let rx = lerp(7.0, 58.0, t);
        let ry = rx * 0.5;
        let mut rnd = Mulberry32::new(f as u32 * 31 + 5);
        let alpha = 1.0 - t * 0.55;
        c.alpha = alpha;
        let mut a = 0.0f32;
        while a < TAU32 {
            let jitter = 0.9 + rnd.next() * 0.25;
            let w = if rnd.next() < 0.4 { 2 } else { 1 };
            c.p(
                cx + a.cos() * rx * jitter,
                cy + a.sin() * ry * jitter,
                cols[(rnd.next() * 3.0) as usize],
                w,
                1,
            );
            a += 0.045;
        }
        // ice shards standing on the ring
        for _ in 0..14 {
            let a = rnd.next() * TAU32;
            let h2 = 2.0 + rnd.next() * 4.0;
            let sxp = cx + a.cos() * rx;
            let syp = cy + a.sin() * ry;
            c.pline(sxp, syp, sxp, syp - h2, cols[1], 1);
            c.px1(sxp, syp - h2, cols[0]);
        }
        // interior glitter
        c.alpha = alpha * 0.5;
        for _ in 0..16 {
            let a = rnd.next() * TAU32;
            let rr = rnd.next();
            c.px1(
                cx + a.cos() * rx * 0.85 * rr,
                cy + a.sin() * ry * 0.85 * rr,
                cols[2],
            );
        }
        c.alpha = 1.0;
    }
    one_anim_sheet(c, fw, fh, fw as f32 / 2.0, fh as f32 / 2.0, nf, 18.0, false)
}

fn bake_slam_dust() -> Sheet {
    let (fw, fh, nf) = (112, 64, 7u16);
    let mut c = Canvas::new(fw * nf as i32, fh);
    let cols = [hex("#6b6355"), hex("#5a5248"), hex("#3d3830"), hex("#8a806c")];
    for f in 0..nf {
        let t = f as f32 / (nf - 1) as f32;
        let cx = f as f32 * fw as f32 + fw as f32 / 2.0;
        let cy = fh as f32 / 2.0;
        let rx = lerp(6.0, 50.0, t.powf(0.8));
        let ry = rx * 0.5;
        let mut rnd = Mulberry32::new(f as u32 * 17 + 3);
        c.alpha = 1.0 - t * 0.7;
        let mut a = 0.0f32;
        while a < TAU32 {
            let j = 0.85 + rnd.next() * 0.35;
            let w = 1 + if rnd.next() < 0.5 { 1 } else { 0 };
            c.p(
                cx + a.cos() * rx * j,
                cy + a.sin() * ry * j,
                cols[(rnd.next() * cols.len() as f32) as usize],
                w,
                1,
            );
            a += 0.07;
        }
        for _ in 0..12 {
            let a = rnd.next() * TAU32;
            let rr = 0.75 + rnd.next() * 0.3;
            c.fill_circle(
                cx + a.cos() * rx * rr,
                cy + a.sin() * ry * rr - rnd.next() * 5.0 * t,
                1.0 + rnd.next() * 2.0,
                cols[(rnd.next() * 3.0) as usize],
            );
        }
        c.alpha = 1.0;
    }
    one_anim_sheet(c, fw, fh, fw as f32 / 2.0, fh as f32 / 2.0, nf, 20.0, false)
}

fn bake_spark(cols: [Rgba; 3]) -> Sheet {
    let (fw, fh, nf) = (18, 18, 4u16);
    let mut c = Canvas::new(fw * nf as i32, fh);
    for f in 0..nf {
        let t = f as f32 / (nf - 1) as f32;
        let cx = f as f32 * fw as f32 + 9.0;
        let cy = 9.0;
        let mut rnd = Mulberry32::new(f as u32 * 11 + 7);
        let r = lerp(2.0, 7.0, t);
        for i in 0..8 {
            let a = (i as f32 / 8.0) * TAU32 + rnd.next() * 0.5;
            let col = cols[(rnd.next() * cols.len() as f32) as usize];
            c.px1(cx + a.cos() * r, cy + a.sin() * r * 0.8, col);
            if t < 0.5 {
                c.px1(cx + a.cos() * r * 0.5, cy + a.sin() * r * 0.4, cols[0]);
            }
        }
        if f == 0 {
            c.fill_circle(cx, cy, 2.0, cols[0]);
        }
    }
    one_anim_sheet(c, fw, fh, 9.0, 9.0, nf, 24.0, false)
}

fn bake_blood() -> Sheet {
    let (fw, fh, nf) = (20, 20, 5u16);
    let mut c = Canvas::new(fw * nf as i32, fh);
    let cols = [hex("#a02828"), hex("#6e1a1a"), hex("#4a1212")];
    for f in 0..nf {
        let t = f as f32 / (nf - 1) as f32;
        let cx = f as f32 * fw as f32 + 10.0;
        let cy = 8.0;
        let mut rnd = Mulberry32::new(f as u32 * 23 + 1);
        for _ in 0..10 {
            let a = rnd.next() * TAU32;
            let spd = 2.0 + rnd.next() * 5.0;
            let px2 = cx + a.cos() * spd * t * 1.6;
            let py2 = cy + a.sin() * spd * t * 0.8 + 8.0 * t * t; // gravity
            let col = cols[(rnd.next() * cols.len() as f32) as usize];
            let w = if rnd.next() < 0.4 { 2 } else { 1 };
            c.p(px2, py2, col, w, 1);
        }
    }
    one_anim_sheet(c, fw, fh, 10.0, 10.0, nf, 20.0, false)
}

pub struct DecalSprite {
    pub tex: Texture2D,
    pub ax: f32,
    pub ay: f32,
}

fn bake_crack_decal() -> Vec<DecalSprite> {
    let mut out = Vec::new();
    for v in 0..3u32 {
        let mut c = Canvas::new(48, 26);
        let mut rnd = Mulberry32::new(v * 97 + 11);
        let (cx, cy) = (24.0, 13.0);
        let arms = 5 + (rnd.next() * 3.0) as i32;
        for i in 0..arms {
            let mut a = (i as f32 / arms as f32) * TAU32 + rnd.next() * 0.8;
            let (mut x, mut y) = (cx, cy);
            let mut r = 0.0;
            let maxr = 8.0 + rnd.next() * 12.0;
            while r < maxr {
                let step = 2.0 + rnd.next() * 2.0;
                r += step;
                a += (rnd.next() - 0.5) * 0.8;
                let nx = cx + a.cos() * r;
                let ny = cy + a.sin() * r * 0.5;
                c.pline(x, y, nx, ny, hex("#14121f"), 1);
                if rnd.next() < 0.5 {
                    c.px1(nx + 1.0, ny, hex("#3a3648"));
                }
                x = nx;
                y = ny;
            }
        }
        c.fill_ellipse(cx, cy, 4.0, 2.0, hex("#14121f"));
        out.push(DecalSprite {
            tex: c.to_texture(),
            ax: 24.0,
            ay: 13.0,
        });
    }
    out
}

fn bake_scorch_decal() -> DecalSprite {
    let mut c = Canvas::new(36, 20);
    let mut rnd = Mulberry32::new(321);
    for _ in 0..130 {
        let a = rnd.next() * TAU32;
        let r = rnd.next().powf(0.6);
        let col = if rnd.next() < 0.6 {
            hex("#171420")
        } else {
            hex("#241c22")
        };
        c.px1(18.0 + a.cos() * r * 16.0, 10.0 + a.sin() * r * 8.0, col);
    }
    DecalSprite {
        tex: c.to_texture(),
        ax: 18.0,
        ay: 10.0,
    }
}

fn bake_blood_decal() -> Vec<DecalSprite> {
    let mut out = Vec::new();
    for v in 0..3u32 {
        let mut c = Canvas::new(24, 14);
        let mut rnd = Mulberry32::new(v * 53 + 7);
        for _ in 0..40 {
            let a = rnd.next() * TAU32;
            let r = rnd.next().powf(0.7);
            let col = if rnd.next() < 0.6 {
                hex("#4a1114")
            } else {
                hex("#611a1a")
            };
            let w = if rnd.next() < 0.3 { 2 } else { 1 };
            c.p(12.0 + a.cos() * r * 10.0, 7.0 + a.sin() * r * 5.0, col, w, 1);
        }
        out.push(DecalSprite {
            tex: c.to_texture(),
            ax: 12.0,
            ay: 7.0,
        });
    }
    out
}

// -- projectile sprites (baked pointing East, rotated at draw) ---------------
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ProjKind {
    Fireball,
    Frostbolt,
    Knife,
    Arrow,
    Cultbolt,
}

fn bake_projectile(kind: ProjKind) -> Sheet {
    let (nf, fw, fh) = (4u16, 20, 12);
    let mut c = Canvas::new(fw * nf as i32, fh);
    for f in 0..nf {
        let ox = f as f32 * fw as f32;
        let mut rnd = Mulberry32::new(f as u32 * 41 + 9);
        match kind {
            ProjKind::Fireball => {
                for i in 0..8 {
                    let tx = ox + 12.0 - i as f32 * 1.4 - rnd.next() * 2.0;
                    let col = if i < 3 {
                        hex("#ff9a3c")
                    } else if i < 6 {
                        hex("#e0561f")
                    } else {
                        hex("#7a2a1a")
                    };
                    c.p(tx, 5.0 + (rnd.next() - 0.5) * 3.0, col, 2, 1);
                }
                c.fill_circle(ox + 14.0, 6.0, 3.0, hex("#ff9a3c"));
                c.fill_circle(ox + 14.0, 6.0, 2.0, hex("#ffd27a"));
                c.p(ox + 14.0, 5.0, hex("#fff7d0"), 2, 2);
            }
            ProjKind::Frostbolt => {
                c.pline(ox + 4.0, 6.0, ox + 17.0, 6.0, hex("#5ac8f0"), 2);
                c.p(ox + 15.0, 5.0, hex("#eafcff"), 3, 2);
                c.p(ox + 10.0, 4.0, hex("#9be8ff"), 3, 1);
                c.p(ox + 10.0, 7.0, hex("#9be8ff"), 3, 1);
                for _ in 0..3 {
                    c.px1(ox + 2.0 + rnd.next() * 6.0, 3.0 + rnd.next() * 6.0, hex("#9be8ff"));
                }
            }
            ProjKind::Knife => {
                c.pline(ox + 4.0, 6.0, ox + 16.0, 6.0, hex("#b8e8c8"), 1);
                c.p(ox + 14.0, 5.0, hex("#e8fff0"), 2, 1);
                c.p(ox + 5.0, 5.0, hex("#5a9a6a"), 2, 3);
                c.alpha = 0.5;
                c.pline(ox + 1.0, 6.0, ox + 5.0, 6.0, hex("#7ddb5a"), 1);
                c.alpha = 1.0;
            }
            ProjKind::Arrow => {
                c.pline(ox + 4.0, 6.0, ox + 16.0, 6.0, hex("#8a7a5a"), 1);
                c.p(ox + 15.0, 5.0, hex("#c8c8c8"), 2, 2);
                c.p(ox + 4.0, 5.0, hex("#a0a0a0"), 1, 3);
            }
            ProjKind::Cultbolt => {
                c.fill_circle(ox + 13.0, 6.0, 3.0, hex("#8a3aa8"));
                c.fill_circle(ox + 13.0, 6.0, 2.0, hex("#c86bff"));
                c.p(ox + 13.0, 5.0, hex("#f0d8ff"), 2, 2);
                for _ in 0..4 {
                    c.px1(ox + 4.0 + rnd.next() * 6.0, 4.0 + rnd.next() * 5.0, hex("#8a3aa8"));
                }
            }
        }
    }
    one_anim_sheet(c, fw, fh, 12.0, 6.0, nf, 14.0, true)
}

// -- pickups ------------------------------------------------------------------
fn bake_gem_sprite(color: Rgba) -> Sheet {
    let (nf, fw, fh) = (4u16, 12, 14);
    let mut c = Canvas::new(fw * nf as i32, fh);
    let lite = shade(color, 1.5);
    let dark = shade(color, 0.55);
    for f in 0..nf {
        let ox = f as f32 * fw as f32;
        let cx = ox + 6.0;
        let cy = 7.0;
        // faceted crystal
        for y in -4i32..=4 {
            let w = 3.0 - y.abs() as f32 * 0.7;
            let mut x = (-w).round() as i32;
            while x as f32 <= w.round() {
                c.px1(
                    cx + x as f32,
                    cy + y as f32,
                    if x < 0 { color } else { dark },
                );
                x += 1;
            }
        }
        c.p(cx - 1.0, cy - 2.0, lite, 1, 3);
        // travelling sparkle
        let sp = [[-2.0, -3.0], [2.0, -1.0], [0.0, 3.0], [-2.0, 1.0]][f as usize];
        c.px1(cx + sp[0], cy + sp[1], hex("#ffffff"));
    }
    one_anim_sheet(c, fw, fh, 6.0, 12.0, nf, 6.0, true)
}

fn bake_orb_pickup(color: Rgba) -> DecalSprite {
    let mut c = Canvas::new(8, 8);
    c.fill_circle(4.0, 4.0, 3.0, shade(color, 0.7));
    c.fill_circle(3.0, 3.0, 2.0, color);
    c.px1(3.0, 2.0, shade(color, 1.7));
    c.outline(hex(OUTLINE_COL));
    DecalSprite {
        tex: c.to_texture(),
        ax: 4.0,
        ay: 7.0,
    }
}

// ============================================================================
// TILES & PROPS
// ============================================================================

fn diamond_row(y: i32) -> f32 {
    if y < 8 {
        (y as f32 + 0.5) * 2.0
    } else {
        (15.5 - y as f32) * 2.0
    }
}

struct TileOpts {
    crack: bool,
    moss: bool,
    blood: bool,
}

fn bake_tile(c: &mut Canvas, ox: i32, seed: u32, base: Rgba, opts: TileOpts) {
    let mut rnd = Mulberry32::new(seed);
    for y in 0..16 {
        let hw = diamond_row(y);
        let x0 = (16.0 - hw).ceil() as i32;
        let x1 = (16.0 + hw).floor() as i32 - 1;
        for x in x0..=x1 {
            let mut col = base;
            let r = rnd.next();
            if r < 0.06 {
                col = shade(base, 0.75);
            } else if r < 0.11 {
                col = shade(base, 1.18);
            } else if r < 0.13 {
                col = shade(base, 0.6);
            }
            c.px1((ox + x) as f32, y as f32, col);
        }
    }
    // top-left edge light, bottom-right edge dark
    for y in 0..8 {
        let hw = diamond_row(y);
        c.px1((ox as f32 + (16.0 - hw).ceil()) as f32, y as f32, shade(base, 1.3));
    }
    for y in 8..16 {
        let hw = diamond_row(y);
        c.px1(
            ox as f32 + (16.0 + hw).floor() - 1.0,
            y as f32,
            shade(base, 0.62),
        );
    }
    if opts.crack {
        let mut x = 8.0 + rnd.next() * 14.0;
        let mut y = 3.0 + rnd.next() * 8.0;
        for _ in 0..5 {
            let nx = x + rnd.next() * 4.0 - 1.0;
            let ny = y + rnd.next() * 3.0 - 1.0;
            c.pline(ox as f32 + x, y, ox as f32 + nx, ny, shade(base, 0.45), 1);
            x = nx;
            y = ny;
        }
    }
    if opts.moss {
        for _ in 0..26 {
            let y = 2 + (rnd.next() * 12.0) as i32;
            let hw = diamond_row(y);
            let x = 16.0 - hw + rnd.next() * hw * 2.0;
            let col = if rnd.next() < 0.6 {
                hex("#2c3a24")
            } else {
                hex("#39492c")
            };
            let w = if rnd.next() < 0.4 { 2 } else { 1 };
            c.p(ox as f32 + x, y as f32, col, w, 1);
        }
    }
    if opts.blood {
        let bx = 10.0 + rnd.next() * 12.0;
        let by = 4.0 + rnd.next() * 7.0;
        for _ in 0..14 {
            let a = rnd.next() * TAU32;
            let r = rnd.next().powf(0.6) * 5.0;
            let col = if rnd.next() < 0.6 {
                hex("#43121a")
            } else {
                hex("#571a1e")
            };
            c.px1(ox as f32 + bx + a.cos() * r, by + a.sin() * r * 0.5, col);
        }
    }
}

pub const NTILES: usize = 10;

// all 10 tile variants packed side by side in one 320x16 atlas
fn bake_tiles() -> Texture2D {
    let bases = ["#242230", "#262433", "#22202d", "#282536", "#232132", "#252334"];
    let mut c = Canvas::new(32 * NTILES as i32, 16);
    for i in 0..6 {
        bake_tile(
            &mut c,
            i as i32 * 32,
            i as u32 * 101 + 7,
            hex(bases[i]),
            TileOpts {
                crack: i % 2 == 0,
                moss: false,
                blood: false,
            },
        );
    }
    for (i, (seed, base)) in [(701u32, "#232430"), (809, "#212430")].iter().enumerate() {
        bake_tile(
            &mut c,
            (6 + i as i32) * 32,
            *seed,
            hex(base),
            TileOpts {
                crack: false,
                moss: true,
                blood: false,
            },
        );
    }
    for (i, (seed, base)) in [(907u32, "#262230"), (1013, "#252132")].iter().enumerate() {
        bake_tile(
            &mut c,
            (8 + i as i32) * 32,
            *seed,
            hex(base),
            TileOpts {
                crack: false,
                moss: false,
                blood: true,
            },
        );
    }
    c.to_texture()
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PropKind {
    Pillar,
    PillarBroken,
    Rock,
    Bones,
    Grave,
    Tree,
    Shroom,
    Torch,
}

pub struct PropSprite {
    pub tex: Texture2D,
    pub ax: f32,
    pub ay: f32,
    pub r: f32,
    pub torch: bool,
    pub light: Option<(f32, Color)>,
}

fn bake_prop(name: PropKind) -> PropSprite {
    match name {
        PropKind::Pillar => {
            let mut c = Canvas::new(20, 44);
            for y in 8..40 {
                c.p(6.0, y as f32, hex("#4a4658"), 8, 1);
                c.p(6.0, y as f32, hex("#5a5668"), 2, 1);
                c.p(12.0, y as f32, hex("#37344a"), 2, 1);
            }
            c.p(4.0, 4.0, hex("#514d60"), 12, 4);
            c.p(4.0, 4.0, hex("#5f5b6e"), 12, 1);
            c.p(4.0, 38.0, hex("#3d3a4e"), 12, 4);
            let mut rnd = Mulberry32::new(55);
            for _ in 0..10 {
                c.px1(6.0 + rnd.next() * 8.0, 10.0 + rnd.next() * 26.0, hex("#2c2a3c"));
            }
            for _ in 0..8 {
                c.px1(6.0 + rnd.next() * 6.0, 26.0 + rnd.next() * 12.0, hex("#2c3a24"));
            }
            c.outline(hex(OUTLINE_COL));
            PropSprite {
                tex: c.to_texture(),
                ax: 10.0,
                ay: 42.0,
                r: 0.42,
                torch: false,
                light: None,
            }
        }
        PropKind::PillarBroken => {
            let mut c = Canvas::new(20, 26);
            for y in 6..22 {
                c.p(6.0, y as f32, hex("#4a4658"), 8, 1);
                c.p(6.0, y as f32, hex("#5a5668"), 2, 1);
                c.p(12.0, y as f32, hex("#37344a"), 2, 1);
            }
            // jagged top
            c.p(6.0, 4.0, hex("#514d60"), 3, 2);
            c.p(10.0, 2.0, hex("#514d60"), 2, 4);
            c.p(13.0, 5.0, hex("#514d60"), 1, 1);
            c.p(4.0, 20.0, hex("#3d3a4e"), 12, 4);
            c.outline(hex(OUTLINE_COL));
            PropSprite {
                tex: c.to_texture(),
                ax: 10.0,
                ay: 24.0,
                r: 0.42,
                torch: false,
                light: None,
            }
        }
        PropKind::Rock => {
            let mut c = Canvas::new(18, 12);
            c.fill_ellipse(9.0, 7.0, 7.0, 4.0, hex("#3d3a4e"));
            c.fill_ellipse(8.0, 6.0, 5.0, 3.0, hex("#4a4658"));
            c.p(5.0, 4.0, hex("#5a5668"), 4, 2);
            c.p(11.0, 8.0, hex("#2c2a3c"), 4, 2);
            c.outline(hex(OUTLINE_COL));
            PropSprite {
                tex: c.to_texture(),
                ax: 9.0,
                ay: 10.0,
                r: 0.4,
                torch: false,
                light: None,
            }
        }
        PropKind::Bones => {
            let mut c = Canvas::new(20, 10);
            let mut rnd = Mulberry32::new(77);
            for _ in 0..9 {
                let x = 2.0 + rnd.next() * 14.0;
                let y = 3.0 + rnd.next() * 5.0;
                let col = if rnd.next() < 0.6 {
                    hex("#b7ae97")
                } else {
                    hex("#8e8672")
                };
                c.pline(x, y, x + 2.0 + rnd.next() * 3.0, y + rnd.next() * 2.0 - 1.0, col, 1);
            }
            c.fill_circle(14.0, 4.0, 2.0, hex("#b7ae97"));
            c.px1(13.0, 4.0, hex("#211d28"));
            c.px1(15.0, 4.0, hex("#211d28"));
            c.outline(hex(OUTLINE_COL));
            PropSprite {
                tex: c.to_texture(),
                ax: 10.0,
                ay: 8.0,
                r: 0.0,
                torch: false,
                light: None,
            }
        }
        PropKind::Grave => {
            let mut c = Canvas::new(14, 18);
            for y in 4..15 {
                c.p(3.0, y as f32, hex("#413e52"), 8, 1);
            }
            c.p(4.0, 2.0, hex("#413e52"), 6, 2);
            c.p(5.0, 1.0, hex("#413e52"), 4, 1);
            c.p(4.0, 2.0, hex("#514d60"), 6, 1);
            c.p(3.0, 4.0, hex("#514d60"), 2, 8);
            c.p(6.0, 6.0, hex("#2c2a3c"), 2, 1);
            c.p(5.0, 8.0, hex("#2c2a3c"), 4, 1);
            c.p(2.0, 14.0, hex("#33303f"), 10, 3);
            c.outline(hex(OUTLINE_COL));
            PropSprite {
                tex: c.to_texture(),
                ax: 7.0,
                ay: 16.0,
                r: 0.35,
                torch: false,
                light: None,
            }
        }
        PropKind::Tree => {
            let mut c = Canvas::new(30, 42);
            c.pline(15.0, 40.0, 14.0, 22.0, hex("#2e2430"), 3);
            c.pline(14.0, 24.0, 8.0, 12.0, hex("#2e2430"), 2);
            c.pline(14.0, 24.0, 22.0, 10.0, hex("#2e2430"), 2);
            c.pline(8.0, 12.0, 4.0, 6.0, hex("#241c26"), 1);
            c.pline(8.0, 12.0, 12.0, 4.0, hex("#241c26"), 1);
            c.pline(22.0, 10.0, 26.0, 4.0, hex("#241c26"), 1);
            c.pline(22.0, 10.0, 19.0, 3.0, hex("#241c26"), 1);
            c.pline(15.0, 32.0, 21.0, 26.0, hex("#241c26"), 1);
            c.p(13.0, 36.0, hex("#3a2e3c"), 2, 4);
            c.outline(hex(OUTLINE_COL));
            PropSprite {
                tex: c.to_texture(),
                ax: 15.0,
                ay: 40.0,
                r: 0.38,
                torch: false,
                light: None,
            }
        }
        PropKind::Shroom => {
            let mut c = Canvas::new(10, 9);
            c.p(2.0, 5.0, hex("#4a5a6a"), 2, 3);
            c.p(6.0, 6.0, hex("#4a5a6a"), 1, 2);
            c.fill_circle(3.0, 4.0, 2.0, hex("#4ac8d8"));
            c.p(2.0, 3.0, hex("#9af0f8"), 2, 1);
            c.fill_circle(6.0, 5.0, 1.0, hex("#4ac8d8"));
            c.outline(hex(OUTLINE_COL));
            PropSprite {
                tex: c.to_texture(),
                ax: 5.0,
                ay: 8.0,
                r: 0.0,
                torch: false,
                light: Some((26.0, Color::from_rgba(70, 190, 210, 128))),
            }
        }
        PropKind::Torch => {
            let mut c = Canvas::new(12, 28);
            c.p(5.0, 8.0, hex("#3a2e26"), 2, 18);
            c.p(4.0, 25.0, hex("#2c241e"), 4, 2);
            c.p(4.0, 7.0, hex("#5a5040"), 4, 2);
            c.outline(hex(OUTLINE_COL));
            PropSprite {
                tex: c.to_texture(),
                ax: 6.0,
                ay: 26.0,
                r: 0.22,
                torch: true,
                light: Some((72.0, Color::from_rgba(255, 168, 72, 191))),
            }
        }
    }
}

fn bake_flame() -> Sheet {
    let (nf, fw, fh) = (4u16, 10, 12);
    let mut c = Canvas::new(fw * nf as i32, fh);
    for f in 0..nf {
        let ox = f as f32 * fw as f32;
        let mut rnd = Mulberry32::new(f as u32 * 19 + 2);
        let lean = (f as f32 / nf as f32 * TAU32).sin().round();
        c.fill_ellipse(ox + 5.0 + lean, 7.0, 2.0, 3.0, hex("#e0561f"));
        c.fill_ellipse(ox + 5.0 + lean, 8.0, 1.5, 2.0, hex("#ff9a3c"));
        c.p(ox + 4.0 + lean, 8.0, hex("#ffd27a"), 2, 2);
        c.px1(
            ox + 4.0 + lean - (rnd.next() * 2.0 - 1.0).round(),
            3.0 + rnd.next().round(),
            hex("#ff9a3c"),
        );
        c.px1(ox + 5.0 + lean, 2.0, hex("#e0561f"));
    }
    one_anim_sheet(c, fw, fh, 5.0, 10.0, nf, 9.0, true)
}

// ============================================================================
// SKILL ICONS (12x12)
// ============================================================================

fn bake_icon(id: &str) -> Texture2D {
    let mut c = Canvas::new(12, 12);
    match id {
        "strike" => {
            c.pline(2.0, 9.0, 9.0, 2.0, hex("#c8d2dd"), 1);
            c.p(8.0, 1.0, hex("#f0f6ff"), 2, 2);
            c.pline(2.0, 6.0, 4.0, 8.0, hex("#a07a40"), 2);
        }
        "fireball" => {
            c.fill_circle(7.0, 5.0, 3.0, hex("#e0561f"));
            c.fill_circle(7.0, 5.0, 2.0, hex("#ff9a3c"));
            c.p(6.0, 4.0, hex("#ffd27a"), 2, 1);
            c.p(2.0, 8.0, hex("#e0561f"), 2, 1);
            c.p(3.0, 9.0, hex("#7a2a1a"), 2, 1);
        }
        "frostbolt" => {
            c.pline(2.0, 9.0, 9.0, 3.0, hex("#5ac8f0"), 2);
            c.p(8.0, 2.0, hex("#eafcff"), 3, 2);
            c.px1(4.0, 5.0, hex("#9be8ff"));
            c.px1(6.0, 8.0, hex("#9be8ff"));
        }
        "icenova" => {
            let mut a = 0.0f32;
            while a < TAU32 {
                c.px1(6.0 + a.cos() * 4.0, 6.0 + a.sin() * 2.6, hex("#9be8ff"));
                a += 0.35;
            }
            c.p(5.0, 5.0, hex("#eafcff"), 2, 2);
            c.p(6.0, 2.0, hex("#5ac8f0"), 1, 2);
            c.p(6.0, 8.0, hex("#5ac8f0"), 1, 2);
        }
        "arc" => {
            c.pline(3.0, 1.0, 6.0, 5.0, hex("#ffe66a"), 1);
            c.pline(6.0, 5.0, 4.0, 7.0, hex("#ffe66a"), 1);
            c.pline(4.0, 7.0, 9.0, 11.0, hex("#ffe66a"), 1);
            c.p(5.0, 4.0, hex("#fff7d0"), 2, 2);
        }
        "groundslam" => {
            c.p(4.0, 1.0, hex("#8a806c"), 4, 4);
            c.p(5.0, 5.0, hex("#5a5248"), 2, 3);
            c.pline(2.0, 9.0, 4.0, 8.0, hex("#e0561f"), 1);
            c.pline(7.0, 8.0, 10.0, 10.0, hex("#e0561f"), 1);
            c.p(5.0, 9.0, hex("#ffd27a"), 2, 1);
        }
        "knives" => {
            c.pline(2.0, 10.0, 5.0, 2.0, hex("#b8e8c8"), 1);
            c.pline(6.0, 10.0, 6.0, 2.0, hex("#b8e8c8"), 1);
            c.pline(10.0, 10.0, 7.0, 2.0, hex("#b8e8c8"), 1);
            c.p(5.0, 1.0, hex("#e8fff0"), 3, 1);
        }
        "firestorm" => {
            c.p(2.0, 2.0, hex("#ff9a3c"), 2, 3);
            c.p(6.0, 1.0, hex("#ff9a3c"), 2, 4);
            c.p(9.0, 3.0, hex("#ff9a3c"), 2, 3);
            c.p(2.0, 9.0, hex("#e0561f"), 8, 2);
            c.p(3.0, 8.0, hex("#ffd27a"), 2, 1);
        }
        "bladevortex" => {
            let mut a = 0.0f32;
            while a < TAU32 {
                c.pline(
                    6.0 + a.cos() * 2.0,
                    6.0 + a.sin() * 2.0,
                    6.0 + (a + 0.9).cos() * 4.5,
                    6.0 + (a + 0.9).sin() * 4.5,
                    hex("#b8e8c8"),
                    1,
                );
                a += TAU32 / 3.0;
            }
            c.p(5.0, 5.0, hex("#7ddb5a"), 2, 2);
        }
        _ => {}
    }
    c.to_texture()
}

// ============================================================================
// build everything
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum FxKind {
    Explosion,
    #[allow(dead_code)] // baked but unfired, same as the JS original
    ExplosionBig,
    FrostNova,
    SlamDust,
    Spark,
    FrostSpark,
    ShockSpark,
    Blood,
    Flame,
}

pub struct Sheets {
    pub player: Sheet,
    pub zombie: Sheet,
    pub skeleton: Sheet,
    pub archer: Sheet,
    pub cultist: Sheet,
    pub bloater: Sheet,

    pub fx_explosion: Sheet,
    pub fx_explosion_big: Sheet,
    pub fx_frostnova: Sheet,
    pub fx_slamdust: Sheet,
    pub fx_spark: Sheet,
    pub fx_frostspark: Sheet,
    pub fx_shockspark: Sheet,
    pub fx_blood: Sheet,
    pub fx_flame: Sheet,

    pub proj_fireball: Sheet,
    pub proj_frostbolt: Sheet,
    pub proj_knife: Sheet,
    pub proj_arrow: Sheet,
    pub proj_cultbolt: Sheet,

    pub decal_crack: Vec<DecalSprite>,
    pub decal_scorch: DecalSprite,
    pub decal_blood: Vec<DecalSprite>,

    pub tiles: Texture2D, // NTILES 32x16 tiles side by side

    pub props: Vec<(PropKind, PropSprite)>,
    pub icons: Vec<(&'static str, Texture2D)>,
    pub gem_sprites: Vec<(&'static str, Sheet)>, // keyed by gem color string

    pub orb_hp: DecalSprite,
    pub orb_mp: DecalSprite,
}

impl Sheets {
    pub fn fx(&self, k: FxKind) -> &Sheet {
        match k {
            FxKind::Explosion => &self.fx_explosion,
            FxKind::ExplosionBig => &self.fx_explosion_big,
            FxKind::FrostNova => &self.fx_frostnova,
            FxKind::SlamDust => &self.fx_slamdust,
            FxKind::Spark => &self.fx_spark,
            FxKind::FrostSpark => &self.fx_frostspark,
            FxKind::ShockSpark => &self.fx_shockspark,
            FxKind::Blood => &self.fx_blood,
            FxKind::Flame => &self.fx_flame,
        }
    }
    pub fn proj(&self, k: ProjKind) -> &Sheet {
        match k {
            ProjKind::Fireball => &self.proj_fireball,
            ProjKind::Frostbolt => &self.proj_frostbolt,
            ProjKind::Knife => &self.proj_knife,
            ProjKind::Arrow => &self.proj_arrow,
            ProjKind::Cultbolt => &self.proj_cultbolt,
        }
    }
    pub fn prop(&self, k: PropKind) -> &PropSprite {
        &self.props.iter().find(|(pk, _)| *pk == k).unwrap().1
    }
    pub fn icon(&self, id: &str) -> &Texture2D {
        &self.icons.iter().find(|(k, _)| *k == id).unwrap().1
    }
    pub fn gem_sheet(&self, color: &str) -> &Sheet {
        &self
            .gem_sprites
            .iter()
            .find(|(k, _)| *k == color)
            .unwrap()
            .1
    }
}

pub fn build_sprites(gem_colors: &[&'static str]) -> Sheets {
    let props = [
        PropKind::Pillar,
        PropKind::PillarBroken,
        PropKind::Rock,
        PropKind::Bones,
        PropKind::Grave,
        PropKind::Tree,
        PropKind::Shroom,
        PropKind::Torch,
    ]
    .iter()
    .map(|&k| (k, bake_prop(k)))
    .collect();

    let icons = [
        "strike",
        "fireball",
        "frostbolt",
        "icenova",
        "arc",
        "groundslam",
        "knives",
        "firestorm",
        "bladevortex",
    ]
    .iter()
    .map(|&id| (id, bake_icon(id)))
    .collect();

    Sheets {
        player: bake_actor(&actor_defs("player")),
        zombie: bake_actor(&actor_defs("zombie")),
        skeleton: bake_actor(&actor_defs("skeleton")),
        archer: bake_actor(&actor_defs("archer")),
        cultist: bake_actor(&actor_defs("cultist")),
        bloater: bake_bloater(),

        fx_explosion: bake_explosion(48, 9),
        fx_explosion_big: bake_explosion(72, 10),
        fx_frostnova: bake_frost_nova(),
        fx_slamdust: bake_slam_dust(),
        fx_spark: bake_spark([hex("#fff7d0"), hex("#ffe66a"), hex("#e8a03c")]),
        fx_frostspark: bake_spark([hex("#eafcff"), hex("#9be8ff"), hex("#5ac8f0")]),
        fx_shockspark: bake_spark([hex("#ffffff"), hex("#ffe66a"), hex("#c8b03c")]),
        fx_blood: bake_blood(),
        fx_flame: bake_flame(),

        proj_fireball: bake_projectile(ProjKind::Fireball),
        proj_frostbolt: bake_projectile(ProjKind::Frostbolt),
        proj_knife: bake_projectile(ProjKind::Knife),
        proj_arrow: bake_projectile(ProjKind::Arrow),
        proj_cultbolt: bake_projectile(ProjKind::Cultbolt),

        decal_crack: bake_crack_decal(),
        decal_scorch: bake_scorch_decal(),
        decal_blood: bake_blood_decal(),

        tiles: bake_tiles(),
        props,
        icons,
        gem_sprites: gem_colors
            .iter()
            .map(|&c| (c, bake_gem_sprite(hex(c))))
            .collect(),

        orb_hp: bake_orb_pickup(hex("#c83a3a")),
        orb_mp: bake_orb_pickup(hex("#3a6ac8")),
    }
}
