// ---------------------------------------------------------------------------
// sprites.rs — all pixel art is baked procedurally into spritesheets at boot.
// Characters are drawn by a parametric pixel-skeleton (head/torso/arms/legs)
// so run, attack, cast, slam and dash cycles animate naturally in 8 directions.
//
// A direct port of js/sprites.js: the bakers draw onto `Canvas` instead of a
// DOM 2d context, and the sheets are kept as CPU images that the frame blitter
// copies out of.
// ---------------------------------------------------------------------------

use crate::canvas::Canvas;
use crate::atlas::{biome, Liquid, TileStyle, BIOMES};
use crate::items::*;
use crate::util::*;
use std::collections::HashMap;

pub const OUTLINE_COL: Rgba = hex("#0b0a13");

// ---------------------------------------------------------------------------
// sheet types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnimId {
    Idle,
    /// running the way you are facing
    Run,
    /// backpedalling, and side-stepping either way, for when the mouse points
    /// somewhere other than where your feet are taking you
    RunBack,
    RunSideL,
    RunSideR,
    Melee,
    Cast,
    Slam,
    /// launching, airborne, and coming down weapon-first — leap slam
    Leap,
    Dash,
    Reload,
    Attack,
    A,
}

#[derive(Clone, Copy)]
pub struct Anim {
    pub row: usize,
    pub frames: usize,
    pub fps: f32,
    pub looping: bool,
}

pub struct Sheet {
    pub img: Canvas,
    pub fw: i32,
    pub fh: i32,
    pub ax: f32,
    pub ay: f32,
    pub dirs: usize,
    pub anims: Vec<(AnimId, Anim)>,
}

impl Sheet {
    pub fn anim(&self, id: AnimId) -> Option<Anim> {
        self.anims.iter().find(|(k, _)| *k == id).map(|(_, a)| *a)
    }
    pub fn anim_or_idle(&self, id: AnimId) -> (AnimId, Anim) {
        match self.anim(id) {
            Some(a) => (id, a),
            None => (AnimId::Idle, self.anim(AnimId::Idle).expect("idle anim")),
        }
    }
    /// pick frame index: loop anims take running seconds, one-shots take 0..1
    pub fn frame_of(&self, id: AnimId, tv: f32) -> usize {
        let a = match self.anim(id) {
            Some(a) => a,
            None => return 0,
        };
        if a.looping {
            ((tv * a.fps).floor() as i64).rem_euclid(a.frames as i64) as usize
        } else {
            ((tv * a.frames as f32).floor() as i64).clamp(0, a.frames as i64 - 1) as usize
        }
    }
}

/// A single un-animated image with an anchor (props, decals, icons, orbs).
pub struct Art {
    pub img: Canvas,
    pub ax: f32,
    pub ay: f32,
}

pub struct PropDef {
    pub art: Art,
    pub r: f32,
    pub torch: bool,
    pub light: Option<(f32, Rgba)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PropKind {
    Pillar,
    PillarBroken,
    Rock,
    Bones,
    Grave,
    Tree,
    Shroom,
    Torch,
    // -- desert --
    Cactus,
    CactusSmall,
    PalmTree,
    DeadBush,
    DesertRock,
    // -- frost --
    SnowTree,
    IceSpike,
    Snowdrift,
    FrozenRock,
    // -- volcanic --
    LavaRock,
    MagmaVent,
    CharredTree,
    Obsidian,
    // -- jungle and shore --
    JungleTree,
    Fern,
    Reeds,
    GlowMushroom,
    GlowFlower,
    Coral,
    // -- salt, fungal, vaal --
    SaltCrystal,
    FungalCap,
    Obelisk,
    /// laid over liquid so you can cross it; never blocks
    Bridge,
}

pub const PROP_KINDS: [PropKind; 31] = [
    PropKind::Pillar,
    PropKind::PillarBroken,
    PropKind::Rock,
    PropKind::Bones,
    PropKind::Grave,
    PropKind::Tree,
    PropKind::Shroom,
    PropKind::Torch,
    PropKind::Cactus,
    PropKind::CactusSmall,
    PropKind::PalmTree,
    PropKind::DeadBush,
    PropKind::DesertRock,
    PropKind::SnowTree,
    PropKind::IceSpike,
    PropKind::Snowdrift,
    PropKind::FrozenRock,
    PropKind::LavaRock,
    PropKind::MagmaVent,
    PropKind::CharredTree,
    PropKind::Obsidian,
    PropKind::JungleTree,
    PropKind::Fern,
    PropKind::Reeds,
    PropKind::GlowMushroom,
    PropKind::GlowFlower,
    PropKind::Coral,
    PropKind::SaltCrystal,
    PropKind::FungalCap,
    PropKind::Obelisk,
    PropKind::Bridge,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FxKind {
    Explosion,
    ExplosionBig,
    FrostNova,
    SlamDust,
    Spark,
    FrostSpark,
    ShockSpark,
    Blood,
    Flame,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DecalKind {
    Crack,
    Scorch,
    Blood,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActorKind {
    Zombie,
    Skeleton,
    Archer,
    Cultist,
    Bloater,
    /// the things that are not people — see `bake_critter`
    Scorpion,
    Serpent,
    Beetle,
    FrostWisp,
    MagmaHound,
    /// feral, but still a person shape
    Stalker,
}

// ---------------------------------------------------------------------------
// ACTORS — parametric pixel humanoid
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct Pal {
    pub cloth: Rgba,
    pub cloth_d: Rgba,
    pub hood: Rgba,
    pub hood_d: Rgba,
    pub pants: Rgba,
    pub boots: Rgba,
    pub skin: Rgba,
    pub sleeve: Rgba,
    pub trim: Rgba,
    pub eyes: Rgba,
    pub face: Rgba,
    pub belt: Option<Rgba>,
    pub scarf: Option<Rgba>,
    pub glow: Option<Rgba>,
    pub smear: Option<Rgba>,
}

impl Pal {
    fn apply(&mut self, o: &PalOverride) {
        if let Some(c) = o.cloth {
            self.cloth = c;
        }
        if let Some(c) = o.cloth_d {
            self.cloth_d = c;
        }
        if let Some(c) = o.sleeve {
            self.sleeve = c;
        }
        if let Some(c) = o.belt {
            self.belt = Some(c);
        }
        if let Some(c) = o.trim {
            self.trim = c;
        }
        if let Some(c) = o.hood {
            self.hood = c;
        }
        if let Some(c) = o.hood_d {
            self.hood_d = c;
        }
        if let Some(c) = o.eyes {
            self.eyes = c;
        }
    }
}

pub struct ActorDef {
    pub player: bool,
    pub hunch: bool,
    pub arms_forward: bool,
    pub robe: bool,
    pub pal: Pal,
    pub wpn: Option<WpnArt>,
    pub helm: Option<HelmShape>,
    pub body: Option<BodyStyle>,
    /// A painted weapon, stamped onto the grip instead of the weapon being
    /// drawn from its geometry. Mirrored once here rather than per frame.
    pub wpn_sprite: Option<Canvas>,
    pub wpn_sprite_flipped: Option<Canvas>,
}

impl ActorDef {
    /// Give this actor a painted weapon.
    pub fn with_weapon_sprite(mut self, spr: Option<Canvas>) -> ActorDef {
        if let Some(spr) = spr {
            self.wpn_sprite_flipped = Some(mirror_weapon_sprite(&spr));
            self.wpn_sprite = Some(spr);
        }
        self
    }
}

pub fn player_pal() -> Pal {
    Pal {
        cloth: hex("#39405e"),
        cloth_d: hex("#252a44"),
        hood: hex("#2c3050"),
        hood_d: hex("#1d2038"),
        pants: hex("#2a2438"),
        boots: hex("#241f2e"),
        skin: hex("#c19a6b"),
        sleeve: hex("#333a56"),
        trim: hex("#a07a40"),
        eyes: hex("#7ff3ff"),
        face: hex("#141126"),
        belt: Some(hex("#6b4f2a")),
        scarf: Some(hex("#a83232")),
        glow: Some(hex("#bfe6ff")),
        smear: Some(hex("#cfe8ff")),
    }
}

pub fn actor_def(kind: ActorKind) -> ActorDef {
    match kind {
        ActorKind::Bloater => ActorDef {
            player: true,
            hunch: false,
            arms_forward: false,
            robe: false,
            pal: player_pal(),
            wpn: None,
            helm: None,
            body: None,
            wpn_sprite: None,
            wpn_sprite_flipped: None,
        },
        ActorKind::Zombie => ActorDef {
            player: false,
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
                trim: hex("#5a3030"),
                eyes: hex("#d8e84a"),
                face: hex("#3d4a2c"),
                belt: None,
                scarf: None,
                glow: None,
                smear: None,
            },
            wpn: None,
            helm: None,
            body: None,
            wpn_sprite: None,
            wpn_sprite_flipped: None,
        },
        ActorKind::Skeleton => ActorDef {
            player: false,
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
                trim: hex("#6e5a3a"),
                eyes: hex("#ff6a4a"),
                face: hex("#242020"),
                belt: None,
                scarf: None,
                glow: None,
                smear: Some(hex("#c8d2dd")),
            },
            wpn: Some(WpnArt {
                class: WClass::Sword,
                len: 8.0,
                head: 0.0,
                steel: hex("#9aa4b0"),
                edge: hex("#e0e8f0"),
                wood: hex("#4a4038"),
                trim: hex("#6e5a3a"),
                glow: None,
            }),
            helm: None,
            body: None,
            wpn_sprite: None,
            wpn_sprite_flipped: None,
        },
        ActorKind::Archer => ActorDef {
            player: false,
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
                trim: hex("#6e5a3a"),
                eyes: hex("#ffb03c"),
                face: hex("#1c1c16"),
                belt: None,
                scarf: None,
                glow: None,
                smear: None,
            },
            wpn: Some(WpnArt {
                class: WClass::Bow,
                len: 11.0,
                head: 0.0,
                steel: hex("#c8c8b8"),
                edge: hex("#e8e8d8"),
                wood: hex("#6b4a2a"),
                trim: hex("#8a6a3a"),
                glow: None,
            }),
            helm: None,
            body: None,
            wpn_sprite: None,
            wpn_sprite_flipped: None,
        },
        ActorKind::Cultist => ActorDef {
            player: false,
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
                trim: hex("#7a3a5a"),
                eyes: hex("#c86bff"),
                face: hex("#191022"),
                belt: None,
                scarf: None,
                glow: Some(hex("#c86bff")),
                smear: None,
            },
            wpn: None,
            helm: None,
            body: None,
            wpn_sprite: None,
            wpn_sprite_flipped: None,
        },
        // a jungle stalker keeps the human shape, but nothing else about it
        ActorKind::Stalker => ActorDef {
            player: false,
            hunch: true,
            arms_forward: true,
            robe: false,
            pal: Pal {
                cloth: hex("#2f4a2c"),
                cloth_d: hex("#1f3220"),
                hood: hex("#6a8a4a"),
                hood_d: hex("#47643a"),
                pants: hex("#2a3a26"),
                boots: hex("#22301f"),
                skin: hex("#6a8a4a"),
                sleeve: hex("#3d6234"),
                trim: hex("#b0602a"),
                eyes: hex("#ffd24a"),
                face: hex("#22301c"),
                belt: Some(hex("#5a4426")),
                scarf: None,
                glow: None,
                smear: None,
            },
            wpn: None,
            helm: None,
            body: None,
            wpn_sprite: None,
            wpn_sprite_flipped: None,
        },
        // the critters never come through here
        _ => ActorDef {
            player: false,
            hunch: false,
            arms_forward: false,
            robe: false,
            pal: player_pal(),
            wpn: None,
            helm: None,
            body: None,
            wpn_sprite: None,
            wpn_sprite_flipped: None,
        },
    }
}

const PLAYER_ANIMS: [(AnimId, usize, f32, bool); 11] = [
    (AnimId::Idle, 4, 6.0, true),
    (AnimId::Run, 8, 14.0, true),
    (AnimId::RunBack, 8, 12.0, true),
    (AnimId::RunSideL, 8, 13.0, true),
    (AnimId::RunSideR, 8, 13.0, true),
    (AnimId::Melee, 5, 16.0, false),
    (AnimId::Cast, 5, 12.0, false),
    (AnimId::Slam, 6, 12.0, false),
    (AnimId::Leap, 6, 12.0, false),
    (AnimId::Dash, 3, 18.0, false),
    (AnimId::Reload, 5, 6.0, false),
];

const MONSTER_ANIMS: [(AnimId, usize, f32, bool); 4] = [
    (AnimId::Idle, 4, 5.0, true),
    (AnimId::Run, 6, 9.0, true),
    (AnimId::Attack, 5, 9.0, false),
    (AnimId::Cast, 5, 8.0, false),
];

// --- pose ------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
pub struct Hand {
    pub fwd: f32,
    pub side: f32,
    pub up: f32,
    pub abs: Option<(f32, f32)>,
}

fn hand(fwd: f32, side: f32, up: f32) -> Hand {
    Hand {
        fwd,
        side,
        up,
        abs: None,
    }
}

#[derive(Clone, Copy, Default)]
pub struct WpnPose {
    pub sw: f32,
    pub fwd: f32,
    pub side: f32,
    pub rise: f32,
    pub two: bool,
    pub draw: f32,
    pub recoil: f32,
}

pub struct Pose {
    pub feet: [(f32, f32); 2],
    /// how far each foot is placed across the facing rather than along it —
    /// what makes a side-step look like one
    pub feet_side: [f32; 2],
    pub hands: [Hand; 2],
    pub bob: f32,
    pub crouch: f32,
    pub lean: f32,
    /// the torso leaning across the facing, into a side-step
    pub lean_side: f32,
    pub wpn: Option<WpnPose>,
    pub smear: f32,
    pub glow: f32,
    pub y_off: f32,
    pub scarf: f32,
    pub stream: f32,
}

/// `actorPose` — the animation curves, keyed by frame index.
pub fn actor_pose(def: &ActorDef, anim: AnimId, t: f32, f: usize) -> Pose {
    let mut p = Pose {
        feet: [(0.0, 0.0), (0.0, 0.0)],
        feet_side: [0.0, 0.0],
        hands: [hand(0.0, 1.0, 3.5), hand(0.0, 1.0, 3.5)],
        bob: 0.0,
        crouch: 0.0,
        lean: 0.0,
        lean_side: 0.0,
        wpn: None,
        smear: 0.0,
        glow: 0.0,
        y_off: 0.0,
        scarf: t * TAU,
        stream: 0.0,
    };
    let wc = def.wpn.map(|w| w.class).unwrap_or(WClass::None);
    let hafted = wc.hafted();
    let ranged = wc.ranged();
    // heavier weapons wind up further and land slower
    let heft = if wc == WClass::Axe || wc == WClass::Mace {
        1.15
    } else {
        1.0
    };
    let xbow_draw = if wc == WClass::Crossbow { 1.0 } else { 0.0 };

    match anim {
        AnimId::Idle | AnimId::A => {
            let br = (t * TAU).sin();
            p.bob = (br * 0.9).round();
            // carried two-handed, centred in front of the chest
            if hafted {
                p.wpn = Some(WpnPose {
                    sw: br * 0.06,
                    fwd: 3.2,
                    side: 0.0,
                    rise: br * 0.4,
                    two: true,
                    ..Default::default()
                });
            }
            if ranged {
                p.wpn = Some(WpnPose {
                    fwd: 3.4,
                    side: 0.6,
                    rise: 1.2 + br * 0.3,
                    draw: xbow_draw,
                    ..Default::default()
                });
            }
            if def.arms_forward {
                p.hands = [hand(3.0, 0.5, 5.5), hand(3.5, 0.5, 5.0)];
            }
        }
        AnimId::Run => {
            let ph = t * TAU;
            let spd = if def.hunch { 0.8 } else { 1.0 };
            // One foot's path through a stride, traced off a photographed
            // running sheet (refs/man-running-animation-sprite-sheet…, untracked)
            // and measured against that runner's leg length, hip to floor. Three
            // things in this table are what a walk has not got, and none of them
            // survive a sine wave:
            //   - after toe-off the foot keeps going BACKWARDS while the heel
            //     flicks up. The furthest-back point of the whole stride is in
            //     the air, not on the floor.
            //   - it peaks at three-quarters of leg height — the reference foot
            //     comes up to just under the hip — and it is still behind the
            //     hip when it gets there.
            //   - it reaches out past where it will land, and is already pulling
            //     back when it plants.
            // `s` runs 0 at toe-off to 1 at the next foot-plant.
            // The one liberty taken with it: the reference foot peaks a fifth of
            // a leg BEHIND the hip, heel to backside. Traced literally that puts
            // the ankle within a pixel of the hip joint, and thigh and shin land
            // on the same three pixels — a folded leg at this size is a blob, and
            // the knee lift disappears into it. The peak is pulled forward to sit
            // under the hip instead, which keeps the height and buys the knee
            // enough room in front to read as a knee.
            const SWING: [(f32, f32); 9] = [
                (-0.40, 0.00), // toe-off, well behind the hips
                (-0.60, 0.22), // heel flicking up, still travelling backwards
                (-0.66, 0.50), // furthest back of the stride, half way up
                (-0.34, 0.68),
                (0.12, 0.72), // highest, knee driven up in front of the body
                (0.30, 0.60), // knee swinging through
                (0.48, 0.38),
                (0.54, 0.16), // furthest forward, dropping onto it
                (0.40, 0.00), // pulled back a little as it plants
            ];
            // The foot is on the floor for the 35% of the cycle that is left
            // over. Under half is the whole point: the two feet are half a cycle
            // apart, so anything at or over half means one of them is always
            // down, and no amount of stride makes that a run.
            let fly = PI * 0.65; // mid-swing to toe-off, in phase
            let span = 8.0 * spd; // the leg, which the table is a fraction of
            let rise = 6.0 * spd; // less, because our boot is a fat 2px of it
            let stride = |a: f32| -> (f32, f32) {
                let u = (a + PI).rem_euclid(TAU) - PI; // -PI..PI, mid-swing at 0
                if u.abs() <= fly {
                    let k = (u + fly) / (2.0 * fly) * 8.0;
                    let i = (k.floor() as usize).min(7);
                    let f = k - i as f32;
                    let (f0, u0) = SWING[i];
                    let (f1, u1) = SWING[i + 1];
                    ((f0 + (f1 - f0) * f) * span, (u0 + (u1 - u0) * f) * rise)
                } else {
                    // planted: the floor is not moving, so the foot tracks
                    // straight back under the body at a constant rate
                    let v = if u > 0.0 { u - fly } else { u + TAU - fly };
                    (span * (0.40 - 0.80 * v / (TAU - 2.0 * fly)), 0.0)
                }
            };
            p.feet[0] = stride(ph);
            p.feet[1] = stride(ph + PI);
            // The body barely moves next to all that — the reference waist rides
            // only about a twentieth of a leg length between mid-stance and
            // flight. Crouch moves the hips and not the feet, so a planted foot
            // stays where it was put; y_off moves everything, feet included,
            // which is only ever right while nothing is touching the ground, so
            // it is driven by whichever foot is lower.
            p.crouch = ph.cos().abs() * 0.7;
            p.bob = ph.cos().abs() * 0.25;
            p.y_off = -p.feet[0].1.min(p.feet[1].1) * 0.35;
            p.lean = 2.6;
            if def.arms_forward {
                p.hands = [
                    hand(3.0 + ph.sin() * 0.8, 0.5, 5.5),
                    hand(3.5 - ph.sin() * 0.8, 0.5, 5.0),
                ];
            } else {
                p.hands = [
                    hand((ph + PI).sin() * 3.4, 1.0, 4.6),
                    hand(ph.sin() * 3.4, 1.0, 4.6),
                ];
            }
            // weapon stays up in front, riding the stride
            if hafted {
                p.wpn = Some(WpnPose {
                    sw: ph.sin() * 0.1,
                    fwd: 3.0,
                    side: 0.2,
                    rise: 0.3 - ph.sin().abs() * 0.6,
                    two: true,
                    ..Default::default()
                });
            }
            if ranged {
                p.wpn = Some(WpnPose {
                    fwd: 3.0,
                    side: 0.8,
                    rise: 1.0 - ph.sin().abs() * 0.5,
                    draw: xbow_draw,
                    ..Default::default()
                });
            }
        }
        AnimId::RunBack => {
            // Backpedalling: short, wary steps that never get out in front of
            // the body, weight kept behind, and the guard held up because the
            // thing you are retreating from is still in your face.
            let ph = t * TAU;
            let spd = if def.hunch { 0.8 } else { 1.0 };
            // both feet stay behind the hips through the whole cycle, which is
            // what stops it reading as a forward run played in reverse
            p.feet[0] = (-ph.sin() * 2.4 * spd - 1.3, ph.cos().max(0.0) * 1.5);
            p.feet[1] = (
                -(ph + PI).sin() * 2.4 * spd - 1.3,
                (ph + PI).cos().max(0.0) * 1.5,
            );
            p.bob = -ph.sin().abs() * 0.9;
            p.lean = -2.4;
            if def.arms_forward {
                p.hands = [
                    hand(2.4 + ph.sin() * 0.5, 0.6, 5.5),
                    hand(2.8 - ph.sin() * 0.5, 0.6, 5.0),
                ];
            } else {
                p.hands = [
                    hand(0.6 - (ph + PI).sin() * 1.4, 1.2, 4.6),
                    hand(0.6 - ph.sin() * 1.4, 1.2, 4.6),
                ];
            }
            if hafted {
                p.wpn = Some(WpnPose {
                    sw: -0.18 + ph.sin() * 0.06,
                    fwd: 2.4,
                    side: 0.6,
                    rise: 1.4 - ph.sin().abs() * 0.4,
                    two: true,
                    ..Default::default()
                });
            }
            if ranged {
                p.wpn = Some(WpnPose {
                    fwd: 2.6,
                    side: 1.0,
                    rise: 1.4 - ph.sin().abs() * 0.3,
                    draw: xbow_draw,
                    ..Default::default()
                });
            }
        }
        AnimId::RunSideL | AnimId::RunSideR => {
            // Side-stepping: the feet cross and uncross across the facing
            // instead of swinging along it, and the body leans into the travel.
            // `dir` is +1 for the side the perpendicular axis points at.
            let dir = if anim == AnimId::RunSideR { 1.0 } else { -1.0 };
            let ph = t * TAU;
            let spd = if def.hunch { 0.8 } else { 1.0 };
            // Both feet travel the same axis half a cycle apart, so they widen,
            // cross and widen again — a side-step, not a march. Keeping the
            // amplitude equal and only flipping the sign makes the two
            // directions true mirrors of each other.
            p.feet_side[0] = ph.sin() * 3.4 * spd * dir;
            p.feet_side[1] = (ph + PI).sin() * 3.4 * spd * dir;
            p.feet[0] = (-0.4 + ph.cos() * 0.6, ph.cos().max(0.0) * 1.7);
            p.feet[1] = (-0.4 - ph.cos() * 0.6, (ph + PI).cos().max(0.0) * 1.7);
            p.bob = -ph.sin().abs() * 1.1;
            p.lean = 0.3;
            p.lean_side = 1.7 * dir;
            // the trailing arm counterweights the lead one across the body
            if def.arms_forward {
                p.hands = [hand(2.8, 0.5 + ph.sin() * 0.8, 5.5), hand(3.0, 0.5 - ph.sin() * 0.8, 5.0)];
            } else {
                p.hands = [
                    hand(0.4, 1.0 + ph.sin() * 1.6 * dir, 4.2),
                    hand(0.4, 1.0 - ph.sin() * 1.6 * dir, 4.2),
                ];
            }
            if hafted {
                p.wpn = Some(WpnPose {
                    sw: ph.sin() * 0.08,
                    fwd: 2.8,
                    side: 0.2 + 0.7 * dir,
                    rise: 0.6 - ph.sin().abs() * 0.4,
                    two: true,
                    ..Default::default()
                });
            }
            if ranged {
                p.wpn = Some(WpnPose {
                    fwd: 3.0,
                    side: 0.8 + 0.5 * dir,
                    rise: 1.0 - ph.sin().abs() * 0.4,
                    draw: xbow_draw,
                    ..Default::default()
                });
            }
        }
        AnimId::Melee | AnimId::Attack => {
            if hafted {
                // guard -> cock back over the shoulder -> chop down -> settle
                let sw = [-0.55, -1.05, 1.95, 2.75, 0.5];
                let fwd = [1.2, 0.6, 4.2, 4.0, 3.2];
                let sid = [0.8, 1.2, 0.4, 0.0, 0.2];
                let rise = [1.6, 2.6, 0.8, 0.5, 0.4];
                let lean = [-1.0, -1.5, 2.5, 1.5, 0.5];
                let smr = [0.0, 0.0, 1.0, 0.4, 0.0];
                p.wpn = Some(WpnPose {
                    sw: sw[f] * heft,
                    fwd: fwd[f],
                    side: sid[f],
                    rise: rise[f],
                    two: true,
                    ..Default::default()
                });
                p.lean = lean[f];
                p.smear = smr[f];
            } else if wc == WClass::Bow {
                // raise -> draw to full -> loose -> string snaps home -> recover
                let draw = [0.3, 0.75, 1.0, 0.0, 0.0][f];
                p.wpn = Some(WpnPose {
                    fwd: [3.6, 3.8, 4.0, 4.0, 3.6][f],
                    side: 0.4,
                    rise: [1.4, 1.6, 1.8, 1.8, 1.4][f],
                    draw,
                    ..Default::default()
                });
                p.lean = [0.5, 1.0, 1.5, 0.5, 0.0][f];
            } else if wc == WClass::Crossbow {
                // level it, snap the shot, ride the kick out
                p.wpn = Some(WpnPose {
                    fwd: [4.0, 4.0, 3.8, 3.8, 3.8][f],
                    side: 0.4,
                    rise: [1.2, 1.6, 1.4, 1.2, 1.2][f],
                    draw: if f == 0 { 1.0 } else { 0.0 },
                    recoil: [0.0, 2.6, 1.6, 0.7, 0.0][f],
                    ..Default::default()
                });
                p.lean = [1.0, -1.5, -0.8, 0.0, 0.5][f];
            } else {
                // claw / lunge
                let fw = [-1.0, -2.0, 4.5, 3.5, 1.0][f];
                p.hands = [hand(fw, 0.6, 5.5), hand(fw + 0.5, 0.6, 5.0)];
                p.lean = [-1.0, -2.0, 3.0, 2.0, 0.5][f];
            }
        }
        AnimId::Cast => {
            let gl = [0.5, 0.9, 1.3, 1.6, 0.0][f];
            let fw = [1.0, 2.0, 3.0, 4.5, 3.0][f];
            p.glow = gl;
            p.hands = [hand(fw - 0.5, 0.3, 6.0), hand(fw, 0.3, 6.5)];
            p.lean = if f >= 3 { 1.5 } else { -0.5 };
            // weapon arm keeps the guard, the free hand channels the spell
            if hafted {
                let sw = [-0.12, -0.22, -0.3, -0.1, 0.0][f];
                p.wpn = Some(WpnPose {
                    sw,
                    fwd: [3.0, 2.8, 2.6, 3.6, 3.4][f],
                    side: [1.0, 1.2, 1.4, 0.8, 0.8][f],
                    rise: [0.4, 0.9, 1.2, 0.2, 0.0][f],
                    ..Default::default()
                });
                let h = hand(fw, 0.3, 6.5);
                p.hands = [h, h];
            }
            if ranged {
                p.wpn = Some(WpnPose {
                    fwd: 2.4,
                    side: 1.6,
                    rise: 0.6,
                    draw: xbow_draw,
                    ..Default::default()
                });
            }
        }
        AnimId::Slam => {
            let y_off = [-2.0, -5.0, -4.0, 0.0, 0.0, 0.0];
            let cr = [0.0, 0.0, 0.0, 3.0, 2.0, 1.0];
            let smr = [0.0, 0.0, 0.0, 1.0, 0.4, 0.0];
            p.y_off = y_off[f];
            p.crouch = cr[f];
            p.smear = smr[f];
            // guard -> raise overhead -> drive the head into the ground
            if hafted {
                let sw = [-0.4, -0.7, -0.85, 2.1, 2.5, 0.6];
                p.wpn = Some(WpnPose {
                    sw: sw[f],
                    fwd: [1.2, 0.6, 0.3, 3.6, 3.2, 3.0][f],
                    side: [0.4, 0.6, 0.8, 0.2, 0.0, 0.4][f],
                    rise: [2.5, 4.0, 5.0, 1.0, 0.5, 0.5][f],
                    two: true,
                    ..Default::default()
                });
            }
            if ranged {
                p.wpn = Some(WpnPose {
                    fwd: 2.0,
                    side: 1.4,
                    rise: [-1.0, -1.0, -1.0, 1.0, 0.6, 0.0][f],
                    draw: xbow_draw,
                    ..Default::default()
                });
            }
            let h = hand(1.5, -0.5, if f >= 3 { 2.0 } else { 6.0 });
            p.hands = [h, h];
            p.lean = if f >= 3 { 2.0 } else { 0.0 };
        }
        AnimId::Leap => {
            // crouch, launch, tuck at the top of the arc, then drive the
            // weapon down ahead of you and land on it
            let y_off = [1.0, -6.0, -12.0, -9.0, 0.0, 0.0];
            let cr = [3.0, 0.0, 0.0, 0.0, 3.5, 2.0];
            let smr = [0.0, 0.0, 0.0, 0.6, 1.0, 0.3];
            p.y_off = y_off[f];
            p.crouch = cr[f];
            p.smear = smr[f];
            p.lean = [-2.0, -1.0, 1.0, 2.5, 3.0, 1.0][f];
            p.feet = [
                ([0.0, 2.0, 3.0, 1.0, -2.0, -1.0][f], [0.0, 2.5, 3.0, 2.0, 0.0, 0.0][f]),
                ([0.0, 1.0, 2.5, 0.5, -1.5, -0.5][f], [0.0, 1.5, 2.5, 1.5, 0.0, 0.0][f]),
            ];
            if hafted {
                // overhead through the whole arc, then buried in the ground
                let sw = [-0.5, -1.1, -1.3, 1.2, 2.6, 0.8];
                p.wpn = Some(WpnPose {
                    sw: sw[f] * heft,
                    fwd: [1.0, 0.4, 0.2, 2.6, 3.8, 3.2][f],
                    side: [0.5, 0.7, 0.9, 0.4, 0.0, 0.3][f],
                    rise: [2.2, 4.2, 5.2, 3.0, 0.6, 0.5][f],
                    two: true,
                    ..Default::default()
                });
            }
            if ranged {
                p.wpn = Some(WpnPose {
                    fwd: [1.6, 1.2, 1.0, 1.8, 2.4, 3.0][f],
                    side: 1.4,
                    rise: [0.4, 0.8, 1.0, 0.8, 0.4, 0.2][f],
                    draw: xbow_draw,
                    ..Default::default()
                });
            }
            let h = hand(
                [0.5, -0.5, -1.0, 1.5, 2.5, 1.5][f],
                -0.5,
                [5.0, 6.5, 7.0, 5.0, 2.0, 3.5][f],
            );
            p.hands = [h, h];
        }
        AnimId::Dash => {
            p.lean = 4.0;
            p.stream = 1.0;
            p.feet = [(-3.0, 1.0), (-2.0, 0.5)];
            p.hands = [hand(-2.0, 1.0, 5.0), hand(-2.5, 1.0, 5.0)];
            p.bob = -1.0;
            // weapon tucked back along the body, still upright
            if hafted {
                p.wpn = Some(WpnPose {
                    sw: [-0.45, -0.55, -0.4][f],
                    fwd: [0.8, 0.5, 1.0][f],
                    side: 0.6,
                    rise: [1.0, 1.3, 0.9][f],
                    two: true,
                    ..Default::default()
                });
            }
            if ranged {
                p.wpn = Some(WpnPose {
                    fwd: [0.8, 0.5, 1.0][f],
                    side: 1.8,
                    rise: 0.4,
                    draw: xbow_draw,
                    ..Default::default()
                });
            }
        }
        AnimId::Reload => {
            // crossbow: tip it up, haul the string to the catch, level it again
            let dr = [0.0, 0.2, 0.5, 0.8, 1.0][f];
            p.bob = [0.0, -1.0, -1.0, 0.0, 0.0][f];
            p.lean = [-1.0, -2.0, -2.0, -1.0, 0.0][f];
            if ranged {
                p.wpn = Some(WpnPose {
                    fwd: [3.0, 2.2, 2.0, 2.4, 3.2][f],
                    side: [0.6, 1.4, 1.6, 1.2, 0.6][f],
                    rise: [1.2, 2.4, 2.8, 2.2, 1.2][f],
                    draw: dr,
                    ..Default::default()
                });
            } else if hafted {
                p.wpn = Some(WpnPose {
                    sw: 0.0,
                    fwd: 3.2,
                    side: 0.0,
                    rise: 0.0,
                    two: true,
                    ..Default::default()
                });
            }
        }
    }
    p
}

// ---------------------------------------------------------------------------
// Weapon silhouettes. Drawn in screen space from a grip point along `ang`, so
// the same routine serves the animated actor sheets and the item icons.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
pub struct WOpts {
    pub draw: f32,
    pub two: bool,
    pub smear: f32,
    pub smear_dir: f32,
    pub skew: f32,
    pub head_side: f32,
    /// The weapon's body comes from a painted sprite, so only draw the parts
    /// that move: a bow's string and arrow, a crossbow's string and bolt, and
    /// the smear a swing drags behind it.
    pub body_from_sprite: bool,
    /// Drawing the reference pose that gets painted over: no lean, no cant.
    pub canonical: bool,
}

// A painted weapon is stamped onto the grip and rotated per frame, so it is
// drawn once into a fixed pose: haft along +x from a grip near the left edge.
pub const WPN_SPRITE_W: i32 = 32;
pub const WPN_SPRITE_H: i32 = 32;
pub const WPN_GRIP_X: f32 = 6.0;
pub const WPN_GRIP_Y: f32 = 16.0;

/// How far a bow tilts out of the vertical for this pose — shared so a painted
/// bow can be rotated by exactly what the procedural one would have used.
pub fn bow_cant(ca: f32, draw: f32, skew: f32) -> f32 {
    let head_on = 1.0 - (ca.abs() / 0.5).min(1.0);
    let skew = if skew == 0.0 { 1.0 } else { skew };
    (0.55 * head_on).max(0.42 * (1.0 - draw)) * skew
}

/// The reference image for a weapon: what the game would draw, in the fixed
/// pose, ready to be painted over. Bows stand upright here; the tilt is applied
/// when the sprite is stamped.
pub fn bake_weapon_sprite(art: &WpnArt) -> Canvas {
    let mut c = Canvas::new(WPN_SPRITE_W, WPN_SPRITE_H);
    draw_weapon_shape(
        &mut c,
        art,
        WPN_GRIP_X,
        WPN_GRIP_Y,
        0.0,
        None,
        &WOpts {
            draw: 0.0,
            two: true,
            skew: 1.0,
            head_side: 1.0,
            canonical: true,
            ..Default::default()
        },
    );
    c
}

/// Mirror across the haft, for the facings where an axe head hangs the other
/// way — done once per sheet rather than per frame.
pub fn mirror_weapon_sprite(src: &Canvas) -> Canvas {
    let mut out = Canvas::new(src.w, src.h);
    for y in 0..src.h {
        let sy = (2.0 * WPN_GRIP_Y) as i32 - y;
        if sy < 0 || sy >= src.h {
            continue;
        }
        for x in 0..src.w {
            let si = ((sy * src.w + x) * 4) as usize;
            let di = ((y * src.w + x) * 4) as usize;
            out.px[di..di + 4].copy_from_slice(&src.px[si..si + 4]);
        }
    }
    out
}

pub fn draw_weapon_shape(
    g: &mut Canvas,
    w: &WpnArt,
    gx: f32,
    gy: f32,
    ang: f32,
    pal: Option<&Pal>,
    opts: &WOpts,
) {
    let len = if w.len != 0.0 { w.len } else { 10.0 };
    let ca = ang.cos();
    let sa = ang.sin();
    let (px, py) = (-sa, ca); // perpendicular to the shaft
    let steel = w.steel;
    let edge = w.edge;
    let wood = w.wood;
    let trim = w.trim;
    let at = |along: f32, off: f32| (gx + ca * along + px * off, gy + sa * along + py * off);

    if w.class == WClass::Bow {
        // A bow's limbs run along world-up, which is straight up the screen at
        // any facing — only the string and the arrow follow the aim. Left
        // upright the whole thing reads as one vertical stroke, so cant it: hard
        // over when the shot is head-on and the silhouette would otherwise
        // collapse, a lazier tilt the rest of the time that unwinds as the
        // string comes back.
        let draw = opts.draw;
        let r = len * 0.5;
        let back = 2.2;
        let cant = if opts.canonical {
            0.0
        } else {
            bow_cant(ca, draw, opts.skew)
        };
        let ux = cant.sin();
        let uy = -cant.cos();
        let string = w.steel;
        // How far each limb bellies forward of the straight grip-to-tip line. A
        // braced bow carries a lot of it and the draw pulls it out of them.
        let camber = 0.9 + 2.2 * (1.0 - draw);
        let mut tips: [(f32, f32); 2] = [(0.0, 0.0); 2];
        for (i, s) in [-1.0f32, 1.0].into_iter().enumerate() {
            let tx2 = gx - ca * back + ux * r * s;
            let ty2 = gy - sa * back + uy * r * s;
            if opts.body_from_sprite {
                tips[i] = (tx2, ty2);
                continue;
            }
            // quadratic bowed off the chord, walked in a few steps so the limb
            // draws as an arc rather than two straight runs
            let cpx = gx + (tx2 - gx) * 0.5 + ca * camber * 2.0;
            let cpy = gy + (ty2 - gy) * 0.5 + sa * camber * 2.0;
            let mut lx = gx;
            let mut ly = gy;
            for k in 1..=4 {
                let t = k as f32 / 4.0;
                let it = 1.0 - t;
                let qx = it * it * gx + 2.0 * it * t * cpx + t * t * tx2;
                let qy = it * it * gy + 2.0 * it * t * cpy + t * t * ty2;
                g.pline(lx, ly, qx, qy, wood, 1);
                lx = qx;
                ly = qy;
            }
            tips[i] = (tx2, ty2);
        }
        let nock = (gx - ca * (back + draw * 4.8), gy - sa * (back + draw * 4.8));
        g.pline(tips[0].0, tips[0].1, nock.0, nock.1, string, 1);
        g.pline(nock.0, nock.1, tips[1].0, tips[1].1, string, 1);
        if draw > 0.15 {
            // arrow nocked on the string
            let atip = (nock.0 + ca * 7.0 + ux * 0.6, nock.1 + sa * 7.0 + uy * 0.6);
            g.pline(nock.0, nock.1, atip.0, atip.1, hex("#8a7a5a"), 1);
            g.px1(atip.0.round(), atip.1.round(), edge);
        }
        if !opts.body_from_sprite {
            g.px1(gx.round(), gy.round(), trim); // grip wrap
            if let Some(glow) = w.glow {
                g.alpha = 0.45;
                g.p((gx).round(), (gy - r).round(), glow, 2, 2);
                g.alpha = 1.0;
            }
        }
        return;
    }

    if w.class == WClass::Crossbow {
        // Held level, so its limbs lie in the ground plane: squash the
        // perpendicular to sit them in the isometric floor.
        let draw = opts.draw;
        let r = len * 0.44;
        let qx = -sa;
        let qy = ca * 0.6;
        let cat = |along: f32, off: f32| (gx + ca * along + qx * off, gy + sa * along + qy * off);
        let cseg = |g: &mut Canvas, a0: f32, o0: f32, a1: f32, o1: f32, col: Rgba| {
            let q0 = cat(a0, o0);
            let q1 = cat(a1, o1);
            g.pline(q0.0, q0.1, q1.0, q1.1, col, 1);
        };
        let fa = len * 0.45; // prod across the front
        if !opts.body_from_sprite {
            cseg(g, -2.4, 0.0, len * 0.55, 0.0, wood); // stock
            g.px1((gx - ca * 2.4).round(), (gy - sa * 2.4).round(), trim);
            cseg(g, fa - 0.6, -r, fa + 0.6, -r * 0.35, steel);
            cseg(g, fa + 0.6, -r * 0.35, fa + 0.6, r * 0.35, steel);
            cseg(g, fa + 0.6, r * 0.35, fa - 0.6, r, steel);
        }
        let st = fa - 0.8 - draw * 3.8; // string sits forward once spent
        cseg(g, fa - 0.6, -r, st, 0.0, hex("#c8c8b8"));
        cseg(g, st, 0.0, fa - 0.6, r, hex("#c8c8b8"));
        if draw > 0.7 {
            // bolt seated in the groove
            cseg(g, st, 0.0, st + 5.0, 0.0, hex("#8a7a5a"));
            let bt = cat(st + 5.0, 0.0);
            g.px1(bt.0.round(), bt.1.round(), edge);
        }
        if !opts.body_from_sprite {
            if let Some(glow) = w.glow {
                g.alpha = 0.45;
                let q = cat(fa, 0.0);
                g.p(q.0.round(), q.1.round(), glow, 2, 2);
                g.alpha = 1.0;
            }
        }
        return;
    }

    // hafted: shaft from the fists out to the head. `head` is the mass hung on
    // the end — how far the bit or ball reaches past the haft, in pixels.
    let reach = (w.head.round()).max(2.0);
    let shaft_col = if w.class == WClass::Sword {
        steel
    } else {
        wood
    };
    let body = !opts.body_from_sprite;
    let dot = |g: &mut Canvas, along: f32, off: f32, col: Rgba, w2: i32, h2: i32| {
        let q = at(along, off);
        g.p(q.0.round(), q.1.round(), col, w2, h2);
    };
    let seg = |g: &mut Canvas, a0: f32, o0: f32, a1: f32, o1: f32, col: Rgba, th: i32| {
        let q0 = at(a0, o0);
        let q1 = at(a1, o1);
        g.pline(q0.0, q0.1, q1.0, q1.1, col, th);
    };
    if body {
        seg(g, 1.0, 0.0, len, 0.0, shaft_col, 1);
    }

    match if body { w.class } else { WClass::None } {
        WClass::Sword => {
            dot(g, len * 0.85, 0.0, edge, 1, 1); // blade highlight
            dot(g, 1.0, 1.0, trim, 1, 1);
            dot(g, 1.0, -1.0, trim, 1, 1); // crossguard
            dot(g, -(if opts.two { 2.6 } else { 1.4 }), 0.0, trim, 1, 1); // pommel
        }
        WClass::Axe => {
            // The bearded head is welded to one side of the haft, so which side
            // it hangs off is a property of the pose: the caller passes the
            // screen side that faces away from the body.
            let side = if opts.head_side < 0.0 { -1.0 } else { 1.0 };
            // `head` is how far the bit reaches out; it runs one row further
            // down the haft than that. Rows and offsets step by halves because
            // the haft is rarely at 45 degrees.
            let rows = reach + 1.0;
            let top = len - rows + 1.0;
            let mut i = 0.0f32;
            while i < rows {
                // crescent: horns top and bottom, fattest just past the middle
                let u = (i + 0.5) / rows;
                let wdt = (reach * (0.35 + 0.65 * (PI * (u * 1.12).min(1.0)).sin()))
                    .round()
                    .max(1.0);
                let mut o = 0.75f32;
                while o <= wdt {
                    dot(
                        g,
                        top + i,
                        o * side,
                        if o >= wdt - 0.25 { edge } else { steel },
                        1,
                        1,
                    );
                    o += 0.5;
                }
                i += 0.5;
            }
            dot(g, len, 0.0, steel, 1, 1); // poll standing above the eye
            if reach >= 5.0 {
                dot(g, len + 1.0, 0.0, steel, 1, 1); // and a spike on the big ones
            }
            dot(g, -1.4, 0.0, trim, 1, 1);
        }
        WClass::Mace => {
            // the head is a ball rather than a blade; sink it onto the haft as
            // it grows so the weapon keeps its length
            let r = reach * 0.5 + 0.2;
            let hc = len + 0.6 - r;
            let h = at(hc, 0.0);
            g.fill_circle(h.0.round(), h.1.round(), r, steel);
            let lo = at(hc - r * 0.55, r * 0.55);
            let hi = at(hc + r * 0.5, -r * 0.5);
            g.px1(lo.0.round(), lo.1.round(), shade(steel, 0.72));
            g.px1(hi.0.round(), hi.1.round(), edge);
            // flanges bitten out of the ball rather than floating beside it
            let fi = r * 0.5;
            let fo = r + 1.0;
            seg(g, hc, -fi, hc, -fo, edge, 1);
            seg(g, hc, fi, hc, fo, edge, 1);
            seg(g, hc + fi, 0.0, hc + fo, 0.0, edge, 1);
            seg(g, hc - fi, 0.0, hc - fo, 0.0, edge, 1);
            if r >= 2.6 {
                // heavier heads bristle all round
                let dg = fo * 0.7;
                let di = fi * 0.7;
                seg(g, hc + di, -di, hc + dg, -dg, edge, 1);
                seg(g, hc + di, di, hc + dg, dg, edge, 1);
                seg(g, hc - di, -di, hc - dg, -dg, edge, 1);
                seg(g, hc - di, di, hc - dg, dg, edge, 1);
            }
            dot(g, -1.4, 0.0, trim, 1, 1);
        }
        WClass::Staff => {
            let h = at(len, 0.0);
            if let Some(glow) = w.glow {
                g.alpha = 0.45;
                g.fill_circle(h.0.round(), h.1.round(), 3.0, glow);
                g.alpha = 1.0;
            }
            g.fill_circle(h.0.round(), h.1.round(), 1.5, w.glow.unwrap_or(edge));
            g.px1(h.0.round(), h.1.round(), hex("#ffffff"));
            dot(g, len - 2.2, 1.0, trim, 1, 1);
            dot(g, len - 2.2, -1.0, trim, 1, 1); // prongs cradling the gem
            dot(g, -1.4, 0.0, trim, 1, 1);
        }
        _ => {}
    }

    if opts.smear > 0.0 {
        // a heavy head sweeps a wider, fatter arc — that trail is most of what
        // sells the weight of the swing
        let dir = if opts.smear_dir == 0.0 {
            1.0
        } else {
            opts.smear_dir
        };
        let heavy = w.head >= 5.0;
        let rad = len - 1.0 + w.head * 0.25;
        g.alpha = 0.45 * opts.smear;
        let col = pal.and_then(|p| p.smear).unwrap_or(hex("#cfe8ff"));
        let mut a = 0.11f32;
        while a <= 1.0 {
            g.p(
                (gx + (ang - a * dir).cos() * rad).round(),
                (gy + (ang - a * dir).sin() * rad).round(),
                col,
                if heavy { 3 } else { 2 },
                if heavy { 3 } else { 2 },
            );
            a += 0.11;
        }
        g.alpha = 1.0;
    }
}

// ---------------------------------------------------------------------------
// the humanoid itself
// ---------------------------------------------------------------------------

/// A limb that thins along its length: `w0` px across at the start, `w1` at the
/// end. A leg drawn at one thickness reads as a grub; the taper from thigh to
/// ankle is most of what makes it read as a leg. The trailing edge is dropped a
/// shade so the taper reads as round rather than as a flat wedge.
fn taper_limb(g: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, col: Rgba, w0: f32, w1: f32) {
    let n = (((x1 - x0).abs().max((y1 - y0).abs())).max(1.0) * 2.0) as i32;
    let dark = shade(col, 0.78);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let x = x0 + (x1 - x0) * t;
        let y = y0 + (y1 - y0) * t;
        let w = (w0 + (w1 - w0) * t).round().max(1.0) as i32;
        let off = (w - 1) as f32 / 2.0;
        g.p(x - off, y - off, col, w, w);
        if w >= 2 {
            g.p(x + off, y - off, dark, 1, w);
        }
    }
}

pub fn draw_actor_frame(
    g: &mut Canvas,
    ax0: f32,
    ay0: f32,
    fx: f32,
    fy: f32,
    p: &Pose,
    def: &ActorDef,
) {
    let pal = &def.pal;
    let rx = -fy;
    let ry = fx;
    let ay = ay0 + p.y_off;
    let ax = ax0;
    let crouch = p.crouch;
    let bob = p.bob;
    let hunch = if def.hunch { 2.0 } else { 0.0 };
    let rside = -fy * p.lean_side;
    let hip_y = ay - 8.0 + crouch + fx * p.lean_side * 0.5;
    let sh_y = ay - 13.0 + crouch + bob + hunch + fx * p.lean_side;
    let cx = ax + fx * p.lean + rside;
    let towards = fy > 0.15;
    let near_side: f32 = if ry >= 0.0 { 1.0 } else { -1.0 };
    // Which way the pose reads across the screen: right when facing east, left
    // when west. Due N/S there is no screen-forward, so fall back to the
    // weapon-hand side.
    let face_sgn: f32 = if fx.abs() > 0.05 {
        if fx > 0.0 {
            1.0
        } else {
            -1.0
        }
    } else if rx * near_side >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let hx = (cx + fx * 1.5).round();
    let hy = (sh_y - 4.0 + hunch * 0.5).round(); // head centre

    // -- arm solver ----------------------------------------------------------
    let hand_pos = |h: &Hand, s: f32| -> (f32, f32, f32, f32) {
        let sx = cx + rx * 3.0 * s;
        let sy = sh_y + 1.0 + ry * 3.0 * s;
        if let Some(abs) = h.abs {
            return (abs.0, abs.1, sx, sy);
        }
        (
            sx + fx * h.fwd + rx * h.side * s,
            sy + fy * h.fwd + ry * h.side * s + (7.0 - h.up),
            sx,
            sy,
        )
    };
    let mut hands = p.hands;

    // -- weapon placement -----------------------------------------------------
    // Hafted weapons hang off an absolute guard angle (head up, leaning toward
    // the facing) so the pose reads the same in all 8 dirs; ranged weapons aim
    // along the facing and let the off hand ride the string.
    let w = def.wpn;
    let wc = w.map(|w| w.class).unwrap_or(WClass::None);
    let ranged = wc.ranged();
    let wp = if w.is_some() { p.wpn } else { None };
    let len = w.map(|w| w.len).unwrap_or(8.0);
    let behind = fy < -0.15; // facing away, so the weapon is on the far side
    let mut wang = 0.0f32;
    let mut grip_x = 0.0f32;
    let mut grip_y = 0.0f32;
    let mut swing_sign = 1.0f32;
    if let Some(wp) = wp {
        let w_side = near_side; // carried on the camera side so it never buries
        grip_x = cx + fx * wp.fwd + rx * wp.side * w_side;
        grip_y = sh_y + 3.0 - wp.rise + fy * wp.fwd * 0.5;
        if ranged {
            wang = fy.atan2(fx); // pointing where the shot goes
            if wp.recoil != 0.0 {
                grip_x -= wang.cos() * wp.recoil;
                grip_y -= wang.sin() * wp.recoil;
            }
            hands[if w_side > 0.0 { 1 } else { 0 }] = Hand {
                abs: Some((grip_x, grip_y)),
                ..Default::default()
            };
            // the free hand holds the string, so it draws back with it
            let pull = 1.2 + wp.draw * if wc == WClass::Bow { 4.8 } else { 3.4 };
            hands[if w_side > 0.0 { 0 } else { 1 }] = Hand {
                abs: Some((grip_x - wang.cos() * pull, grip_y - wang.sin() * pull)),
                ..Default::default()
            };
        } else {
            // Lean and swing must share a sign, or the wind-up compounds with
            // the lean instead of rotating out of it — and the axe head, drawn a
            // quarter turn round the haft on this same sign, must lead the swing.
            let lean_sgn = face_sgn;
            wang = -PI / 2.0 + (0.45 + wp.sw) * lean_sgn;
            swing_sign = if wp.sw * lean_sgn >= 0.0 { 1.0 } else { -1.0 };
            // The lean clears the head on its own in every direction but due S,
            // where the weapon rises dead centre. Nudge only that case.
            if !behind && wp.sw.abs() < 0.7 && fx.abs() < 0.3 {
                let head_x = cx + fx * 1.5;
                let head_y = sh_y - 4.0 + hunch * 0.5;
                let along = clamp((grip_y - head_y) / (-wang.sin()).max(0.2), 0.0, len);
                let gap = grip_x + wang.cos() * along - head_x; // offset at head height
                let want = lean_sgn * 4.0;
                if if want > 0.0 { gap < want } else { gap > want } {
                    grip_x += want - gap;
                }
            }
            hands[if w_side > 0.0 { 1 } else { 0 }] = Hand {
                abs: Some((grip_x, grip_y)),
                ..Default::default()
            };
            // both fists stacked on the haft
            if wp.two {
                hands[if w_side > 0.0 { 0 } else { 1 }] = Hand {
                    abs: Some((grip_x - wang.cos() * 1.5, grip_y - wang.sin() * 1.5)),
                    ..Default::default()
                };
            }
        }
    }

    let draw_arm = |g: &mut Canvas, hands: &[Hand; 2], s: f32| -> (f32, f32, f32, f32) {
        let h = hands[if s < 0.0 { 0 } else { 1 }];
        let hp = hand_pos(&h, s);
        g.pline(hp.2, hp.3, hp.0, hp.1, pal.sleeve, 1);
        g.px1(hp.0, hp.1, pal.skin);
        hp
    };

    // skew cants a head-on bow to the side the body already leans to; head_side
    // keeps an axe's blade on the outward side of the haft rather than east
    let draw_weapon = |g: &mut Canvas| {
        if let (Some(w), Some(wp)) = (w, wp) {
            // a painted weapon is rotated onto the grip: hafted weapons follow
            // the swing, a crossbow follows the aim, a bow only takes the tilt
            if let Some(spr) = def.wpn_sprite.as_ref() {
                let rot = match w.class {
                    WClass::Bow => bow_cant(wang.cos(), wp.draw, face_sgn),
                    _ => wang,
                };
                let flip = w.class.hafted() && face_sgn < 0.0;
                let src = if flip {
                    def.wpn_sprite_flipped.as_ref().unwrap_or(spr)
                } else {
                    spr
                };
                g.blit_transform(
                    src,
                    0,
                    0,
                    src.w,
                    src.h,
                    grip_x.round(),
                    grip_y.round(),
                    rot,
                    1.0,
                    1.0,
                    WPN_GRIP_X,
                    WPN_GRIP_Y,
                );
            }
            draw_weapon_shape(
                g,
                &w,
                grip_x,
                grip_y,
                wang,
                Some(pal),
                &WOpts {
                    draw: wp.draw,
                    two: wp.two,
                    smear: p.smear,
                    smear_dir: swing_sign,
                    skew: face_sgn,
                    head_side: face_sgn,
                    body_from_sprite: def.wpn_sprite.is_some(),
                    canonical: false,
                },
            );
        }
    };

    // -- scarf tail: streams opposite the facing, in depth as well as across --
    let draw_scarf_tail = |g: &mut Canvas| {
        let Some(scarf) = pal.scarf else { return };
        for i in 0..3 {
            let back = 2.5 + i as f32 * 2.0;
            let wob = (p.scarf + i as f32 * 1.3).sin() * if p.stream != 0.0 { 0.5 } else { 1.0 };
            g.p(
                (hx - fx * back).round(),
                (hy + 2.0 - fy * back * 0.5
                    + i as f32 * if p.stream != 0.0 { 0.1 } else { 0.6 }
                    + wob)
                    .round(),
                if i == 2 { shade(scarf, 0.7) } else { scarf },
                2,
                1,
            );
        }
    };

    // Facing away puts the weapon — and the arms reaching for it — on the far
    // side of the body, so they go down before the torso and get occluded.
    let wpn_behind = wp.is_some() && behind;
    if wpn_behind {
        draw_weapon(g);
        draw_arm(g, &hands, -near_side);
        draw_arm(g, &hands, near_side);
    }
    if towards {
        draw_scarf_tail(g);
    }

    // -- legs (hidden under a robe) --
    // Thigh, calf and boot are three separate masses, not one tube: heavy at the
    // hip, down to a single pixel at the ankle, and back out again for the foot.
    let draw_leg = |g: &mut Canvas, s: f32| {
        let i = if s < 0.0 { 0 } else { 1 };
        let hipx = ax + rx * 1.5 * s + rside * 0.5;
        let hipy = hip_y + ry * 1.5 * s + fx * p.lean_side * 0.5;
        let ffwd = p.feet[i].0;
        let lift = p.feet[i].1;
        let side = p.feet_side[i];
        let fpx = ax + rx * 2.2 * s + fx * ffwd + rx * side;
        let fpy = ay + ry * 2.2 * s + fy * ffwd - lift + ry * side;
        // the ankle sits a boot's height above the ground contact
        let akx = fpx;
        let aky = fpy - 2.0;
        // The knee is solved, not guessed at. Thigh and shin are one fixed
        // length, so how far the ankle has ended up from the hip is what decides
        // the fold: a foot tucked up behind the hip has nowhere to put the knee
        // but forward and high, and a foot reaching for the floor straightens
        // the leg out on its own. An offset added to the hip-to-ankle line can
        // never do that — it slides the knee about without ever folding it,
        // which is why a raised foot still read as a straight leg lifted.
        const BONE: f32 = 3.05;
        let dx = akx - hipx;
        let dy = aky - hipy;
        let d = (dx * dx + dy * dy).sqrt().max(0.001);
        let halfway = (d * 0.5).min(BONE * 0.98);
        let bulge = (BONE * BONE - halfway * halfway).sqrt();
        // and a knee only ever bends one way: along the facing
        let knx = hipx + dx * 0.5 + fx * bulge;
        let kny = hipy + dy * 0.5 + fy * bulge * 0.5;
        taper_limb(g, hipx, hipy, knx, kny, pal.pants, 3.4, 2.4);
        taper_limb(g, knx, kny, akx, aky, pal.pants, 2.4, 1.0);
        // boot: a heel block under the ankle, and a toe cap reaching along the
        // facing — toward the camera it steps a row down the screen, away from
        // it the toe is hidden behind the heel
        g.p(fpx - 1.0, fpy - 1.0, pal.boots, 2, 2);
        g.p(
            (fpx - 1.0 + fx * 1.6).round(),
            (fpy + fy.max(0.0) * 0.8).round(),
            shade(pal.boots, 1.18),
            2,
            1,
        );
    };
    if !def.robe {
        for s in [-near_side, near_side] {
            draw_leg(g, s);
        }
    }

    // -- torso / cloak / robe --
    let bottom = if def.robe {
        ay - 1.0
    } else {
        (hip_y + 2.0).round()
    };
    // A robe hangs as a bell, but a body does not. Under cloth the stops down
    // the torso are shoulder, chest, stomach, hip: broad across the shoulders,
    // drawn in through the stomach, then back out again at the hips. Widening
    // all the way down is what made it read as a sheet on a peg.
    let torso_span = |y: f32| -> (i32, i32) {
        let t01 = (y - sh_y) / (bottom - sh_y).max(1.0);
        // half-widths at each stop down the body. Both edges round on their own,
        // so a row is always symmetric about the spine — rounding an origin plus
        // a width instead lets an even row sit half a pixel off, and the taper
        // then only shows up on one side.
        const ROBE: [(f32, f32); 2] = [(0.0, 2.2), (1.0, 4.6)];
        const BODY: [(f32, f32); 7] = [
            (0.0, 3.65),  // the shoulder line, a row broader than the chest
            (0.143, 3.2), // chest
            (0.30, 2.9),  // ribs
            (0.44, 2.3),  // in under them
            (0.72, 2.2),  // stomach, the narrowest of it
            (0.86, 2.9),  // out again onto the hips
            (1.0, 3.1),
        ];
        let stops: &[(f32, f32)] = if def.robe { &ROBE } else { &BODY };
        let mut w2 = stops[0].1;
        for k in stops.windows(2) {
            if t01 >= k[0].0 {
                let f = ((t01 - k[0].0) / (k[1].0 - k[0].0)).min(1.0);
                w2 = k[0].1 + (k[1].1 - k[0].1) * f;
            }
        }
        ((cx - w2).round() as i32, (cx + w2).round() as i32)
    };
    let mut y = sh_y.round();
    while y <= bottom {
        let (x0, x1) = torso_span(y);
        let hw = (x1 - x0) as f32 * 0.5;
        for x in x0..=x1 {
            if def.robe && y == bottom && (x + y as i32).rem_euclid(3) == 0 {
                continue; // ragged hem
            }
            g.px1(
                x as f32,
                y,
                if (x as f32) > cx + hw * 0.2 {
                    pal.cloth_d
                } else {
                    pal.cloth
                },
            );
        }
        y += 1.0;
    }
    // belt / trim
    if !def.robe {
        // the belt sits on the hips, so it spans whatever the body is there
        let by = (hip_y + 1.0).round();
        let (bx0, bx1) = torso_span(by);
        g.p(
            bx0 as f32,
            by,
            pal.belt.unwrap_or(pal.cloth_d),
            bx1 - bx0 + 1,
            1,
        );
        g.p(cx.round(), by, pal.trim, 1, 1);
    } else {
        g.p((cx - 2.0).round(), (sh_y + 4.0).round(), pal.trim, 5, 1);
    }
    // subtle top-left light along the shoulder line
    g.p(
        torso_span(sh_y.round()).0 as f32,
        sh_y.round(),
        shade(pal.cloth, 1.35),
        3,
        1,
    );

    // -- body armour styling (equipped chest piece) --
    match def.body {
        Some(BodyStyle::Leather) => {
            g.pline(cx - 2.0, sh_y + 1.0, cx + 2.0, sh_y + 4.0, pal.trim, 1); // chest strap
            g.p(
                (cx + rx * 3.0 * near_side).round() - 1.0,
                (sh_y + ry * near_side).round(),
                pal.trim,
                2,
                1,
            );
        }
        Some(BodyStyle::Mail) => {
            let mut yy = sh_y.round() + 1.0;
            while yy <= hip_y {
                let mut xx = cx.round() - 2.0;
                while xx <= cx.round() + 2.0 {
                    if ((xx as i32) + (yy as i32)).rem_euclid(2) == 0 {
                        g.px1(xx, yy, shade(pal.cloth, 1.22)); // ring texture
                    }
                    xx += 1.0;
                }
                yy += 1.0;
            }
        }
        Some(BodyStyle::Plate) => {
            let mut s = -1.0f32;
            while s <= 1.0 {
                // pauldrons
                let px2 = (cx + rx * 3.0 * s).round();
                let py2 = (sh_y + ry * 3.0 * s).round();
                g.p(px2 - 1.0, py2 - 1.0, shade(pal.cloth, 1.3), 3, 2);
                g.p(px2 - 1.0, py2 + 1.0, pal.cloth_d, 3, 1);
                s += 2.0;
            }
            g.p((cx - 1.0).round(), (sh_y + 1.0).round(), pal.trim, 1, 4); // ridge
            g.p(
                (cx - 2.0).round(),
                (sh_y + 1.0).round(),
                shade(pal.cloth, 1.25),
                1,
                3,
            );
        }
        _ => {}
    }

    // -- a driven knee comes in front of the body --
    // The hip joint sits two rows above the hem, so at the top of a swing the
    // whole raised thigh lands underneath the tunic — buried exactly when it is
    // doing the most work, which is why the knee lift never read. A leg that far
    // up is in front of the body anyway, so paint it again over the cloth.
    //
    // It goes down through a canvas of its own first and comes back outlined.
    // Painted straight onto the body it reads as a chunk bitten out of the chest
    // piece rather than a limb crossing in front of one — flat pants against
    // flat mail, with nothing between them to say which is nearer. The same
    // contour also parts it from the leg behind it.
    //
    // Then everything above the hip joint is cut away again. A limb stroke is
    // centred on the bone, so half its width sits above the joint it hangs off,
    // and on a near-horizontal thigh that half climbs into the chest piece and
    // takes a bite out of it. Cutting after the outline rather than before
    // leaves no contour along the cut, so the thigh passes under the armour
    // instead of stopping dead against it.
    if !def.robe {
        for s in [-near_side, near_side] {
            if p.feet[if s < 0.0 { 0 } else { 1 }].1 > 2.4 {
                let mut fore = Canvas::new(g.w, g.h);
                draw_leg(&mut fore, s);
                fore.outline(OUTLINE_COL);
                let cut = hip_y.round().clamp(0.0, fore.h as f32) as i32;
                for y in 0..cut {
                    for x in 0..fore.w {
                        fore.px[((y * fore.w + x) * 4 + 3) as usize] = 0;
                    }
                }
                g.blit(&fore, 0, 0);
            }
        }
    }

    // -- arms --
    if !wpn_behind {
        draw_arm(g, &hands, -near_side);
    }

    // -- head + equipped helm --
    let shape = def.helm.unwrap_or(HelmShape::Hood);
    g.fill_circle(hx, hy, 3.0, pal.hood);
    g.p(hx + 2.0, hy - 1.0, pal.hood_d, 1, 3);
    g.p(hx + 1.0, hy + 2.0, pal.hood_d, 2, 1);
    match shape {
        HelmShape::Hood => {
            g.p(hx - (fx * 2.0).round(), hy - 2.0, pal.hood_d, 1, 1); // peak shadow
        }
        HelmShape::Cap => {
            g.p(hx - 3.0, hy + 1.0, shade(pal.hood, 0.7), 7, 1); // brim
            g.p(hx - 2.0, hy - 3.0, shade(pal.hood, 1.2), 4, 1);
        }
        HelmShape::Helm | HelmShape::Horned | HelmShape::Great => {
            g.p(hx - 3.0, hy - 1.0, shade(pal.hood, 1.3), 6, 1); // brow band
            g.p(hx - 2.0, hy - 3.0, shade(pal.hood, 1.45), 3, 1); // dome shine
            if shape == HelmShape::Horned {
                let mut s = -1.0f32;
                while s <= 1.0 {
                    // horns sweeping up
                    g.px1(hx + 3.0 * s, hy - 1.0, pal.trim);
                    g.px1(hx + 4.0 * s, hy - 3.0, pal.trim);
                    s += 2.0;
                }
            }
            if shape == HelmShape::Great && towards {
                g.p(hx - 3.0, hy + 1.0, shade(pal.hood, 0.6), 7, 1);
            }
        }
        HelmShape::Crown => {
            for i in -1..=1 {
                g.px1(
                    hx + i as f32 * 2.0,
                    hy - 4.0 - if i == 0 { 1.0 } else { 0.0 },
                    pal.trim,
                );
            }
            g.p(hx - 3.0, hy - 2.0, pal.trim, 7, 1); // circlet band
        }
    }
    if towards {
        let fcx = hx + (fx * 1.2).round();
        let slit = matches!(
            shape,
            HelmShape::Great | HelmShape::Helm | HelmShape::Horned
        );
        g.p(fcx - 1.0, hy, pal.face, 3, if slit { 1 } else { 2 });
        g.px1((hx + fx * 1.2 + rx).round(), hy, pal.eyes);
        g.px1((hx + fx * 1.2 - rx).round(), hy, pal.eyes);
        if slit {
            g.p(fcx, hy + 1.0, shade(pal.hood, 0.8), 1, 2); // nose guard
        }
    }

    // -- scarf: knot at the collar always shows, the tail only when it is
    // nearer the camera than the body
    if let Some(scarf) = pal.scarf {
        g.p((cx - 1.0).round(), sh_y.round(), scarf, 2, 1);
    }
    if !towards {
        draw_scarf_tail(g);
    }

    if !wpn_behind {
        draw_arm(g, &hands, near_side);
    }

    // -- weapon --
    if wp.is_some() && !wpn_behind {
        draw_weapon(g);
    }

    // -- cast glow (channelled by whichever hand is not on the grip) --
    if p.glow > 0.0 {
        let gs = if wp.is_some() { -near_side } else { 1.0 };
        let hp2 = hand_pos(&hands[if gs < 0.0 { 0 } else { 1 }], gs);
        g.alpha = clamp(p.glow * 0.7, 0.0, 1.0);
        g.fill_circle(
            hp2.0 + fx,
            hp2.1 + fy,
            1.0 + p.glow,
            pal.glow.unwrap_or(hex("#bfe6ff")),
        );
        g.alpha = 1.0;
        g.px1(hp2.0, hp2.1, hex("#ffffff"));
    }
}

pub fn bake_actor(def: &ActorDef) -> Sheet {
    // Sized off the worst case a frame has to hold: a voidcaller staff overhead
    // in the slam, and a carnage cleaver at the end of its follow-through.
    let (fw, fh, axr, ayr) = (50, 54, 25.0f32, 40.0f32);
    let anims: &[(AnimId, usize, f32, bool)] = if def.player {
        &PLAYER_ANIMS
    } else {
        &MONSTER_ANIMS
    };
    let max_frames = anims.iter().map(|a| a.1).max().unwrap();
    let mut img = Canvas::new(fw * max_frames as i32, fh * anims.len() as i32 * 8);
    let mut metas = Vec::new();
    let mut row_base = 0usize;
    for (name, frames, fps, looping) in anims.iter().copied() {
        metas.push((
            name,
            Anim {
                row: row_base,
                frames,
                fps,
                looping,
            },
        ));
        for d in 0..8 {
            let fv = dir_vec(d);
            for f in 0..frames {
                let pose = actor_pose(def, name, f as f32 / frames as f32, f);
                let mut fc = Canvas::new(fw, fh);
                draw_actor_frame(&mut fc, axr, ayr, fv.0, fv.1, &pose, def);
                fc.outline(OUTLINE_COL);
                img.blit(&fc, f as i32 * fw, (row_base + d) as i32 * fh);
            }
        }
        row_base += 8;
    }
    Sheet {
        img,
        fw,
        fh,
        ax: axr,
        ay: ayr,
        dirs: 8,
        anims: metas,
    }
}

/// Build the actor def for a player wearing `eq`.
pub fn player_actor_def(eq: &Equipment) -> ActorDef {
    let helm = item(eq.helm);
    let body = item(eq.body);
    let weapon = item(eq.weapon);
    let mut pal = player_pal();
    pal.apply(&body.pal);
    pal.apply(&helm.pal);
    ActorDef {
        player: true,
        hunch: false,
        arms_forward: false,
        robe: body.robe,
        pal,
        wpn: Some(weapon.art),
        helm: Some(helm.shape),
        body: Some(body.style),
        wpn_sprite: None,
        wpn_sprite_flipped: None,
    }
}

// -- bloater: a shambling gas-bloated corpse, custom body --------------------
fn bake_bloater() -> Sheet {
    let (fw, fh, axr, ayr) = (44, 40, 22.0f32, 34.0f32);
    let anims: [(AnimId, usize, f32); 2] = [(AnimId::Idle, 4, 5.0), (AnimId::Run, 6, 10.0)];
    let mut img = Canvas::new(fw * 6, fh * anims.len() as i32 * 8);
    let mut metas = Vec::new();
    let mut row_base = 0usize;
    for (name, frames, fps) in anims {
        metas.push((
            name,
            Anim {
                row: row_base,
                frames,
                fps,
                looping: true,
            },
        ));
        for d in 0..8 {
            let (fx, fy) = dir_vec(d);
            for f in 0..frames {
                let t = f as f32 / frames as f32;
                let ph = t * TAU;
                let mut fg = Canvas::new(fw, fh);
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
                        (ph + if s > 0.0 { PI } else { 0.0 }).sin() * 2.0
                    } else {
                        0.0
                    };
                    fg.pline(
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
                fg.fill_ellipse(axr, cy, 6.0 + wob * 0.6, 5.0 - wob * 0.4, hex("#a0955a"));
                fg.fill_ellipse(axr - 1.0, cy - 1.0, 4.0, 3.0, hex("#b8ad6e"));
                // gut wound + pustules
                fg.p(
                    axr + (fx * 3.0).round() - 1.0,
                    cy + 1.0,
                    hex("#7a3a2a"),
                    3,
                    2,
                );
                fg.p(axr - 3.0, cy - 2.0, hex("#d8c86b"), 2, 1);
                fg.p(axr + 3.0, cy, hex("#d8c86b"), 1, 2);
                fg.p(axr - 1.0, cy + 3.0, hex("#d8c86b"), 1, 1);
                // tiny head
                fg.fill_circle(
                    axr + (fx * 4.0).round(),
                    cy - 4.0 + (fy * 2.0).round(),
                    2.0,
                    hex("#8f855a"),
                );
                if fy > 0.15 {
                    fg.px1(
                        axr + (fx * 4.0).round(),
                        cy - 4.0 + (fy * 2.0).round(),
                        hex("#e8f04a"),
                    );
                }
                fg.outline(OUTLINE_COL);
                img.blit(&fg, f as i32 * fw, (row_base + d) as i32 * fh);
            }
        }
        row_base += 8;
    }
    Sheet {
        img,
        fw,
        fh,
        ax: axr,
        ay: ayr,
        dirs: 8,
        anims: metas,
    }
}

// ============================================================================
// EFFECT SHEETS
// ============================================================================

fn single_anim(frames: usize, fps: f32, looping: bool) -> Vec<(AnimId, Anim)> {
    vec![(
        AnimId::A,
        Anim {
            row: 0,
            frames,
            fps,
            looping,
        },
    )]
}

fn bake_explosion(size: i32, nf: usize) -> Sheet {
    let cols = [
        hex("#fff7d0"),
        hex("#ffd27a"),
        hex("#ff9a3c"),
        hex("#e0561f"),
        hex("#7a2a1a"),
        hex("#3a2027"),
    ];
    let half = size as f32 / 2.0;
    let mut g = Canvas::new(size * nf as i32, size);
    for f in 0..nf {
        let t = f as f32 / (nf - 1) as f32;
        let cx = f as f32 * size as f32 + half;
        let cy = half;
        let r = lerp(4.0, half - 4.0, t.powf(0.7));
        let mut rnd = Mulberry32::new((f * 7 + 13) as u32);
        if t < 0.55 {
            g.fill_circle(cx, cy, r, cols[3]);
            g.fill_circle(cx, cy, r * 0.75, cols[2]);
            g.fill_circle(cx - r * 0.15, cy - r * 0.15, r * 0.45, cols[1]);
            if t < 0.3 {
                g.fill_circle(cx, cy, r * 0.3, cols[0]);
            }
        }
        let nring = 12 + f * 3;
        for _ in 0..nring {
            let a = rnd.next() * TAU;
            let rr = r * (0.8 + rnd.next() * 0.4);
            let col = if t < 0.5 {
                cols[1 + (rnd.next() * 3.0) as usize]
            } else if rnd.next() < 0.5 {
                cols[4]
            } else {
                cols[5]
            };
            let w = if rnd.next() < 0.3 { 2 } else { 1 };
            g.p(cx + a.cos() * rr, cy + a.sin() * rr * 0.75, col, w, 1);
        }
        if t >= 0.4 {
            for _ in 0..8 {
                let a = rnd.next() * TAU;
                let rr = r * 0.6 * rnd.next();
                let rad = 1.0 + rnd.next() * 3.0 * t;
                let col = if rnd.next() < 0.5 {
                    cols[5]
                } else {
                    hex("#2a2430")
                };
                g.fill_circle(
                    cx + a.cos() * rr,
                    cy + a.sin() * rr * 0.7 - t * 5.0,
                    rad,
                    col,
                );
            }
        }
    }
    Sheet {
        img: g,
        fw: size,
        fh: size,
        ax: half,
        ay: half,
        dirs: 1,
        anims: single_anim(nf, 22.0, false),
    }
}

fn bake_frost_nova() -> Sheet {
    let (fw, fh, nf) = (128, 72, 9usize);
    let mut g = Canvas::new(fw * nf as i32, fh);
    let cols = [
        hex("#eafcff"),
        hex("#9be8ff"),
        hex("#5ac8f0"),
        hex("#2a7ea8"),
    ];
    let _ = cols[3];
    for f in 0..nf {
        let t = f as f32 / (nf - 1) as f32;
        let cx = f as f32 * fw as f32 + fw as f32 / 2.0;
        let cy = fh as f32 / 2.0;
        let rx = lerp(7.0, 58.0, t);
        let ry = rx * 0.5;
        let mut rnd = Mulberry32::new((f * 31 + 5) as u32);
        let alpha = 1.0 - t * 0.55;
        g.alpha = alpha;
        let mut a = 0.0f32;
        while a < TAU {
            let jitter = 0.9 + rnd.next() * 0.25;
            let col = cols[(rnd.next() * 3.0) as usize];
            let w = if rnd.next() < 0.4 { 2 } else { 1 };
            g.p(
                cx + a.cos() * rx * jitter,
                cy + a.sin() * ry * jitter,
                col,
                w,
                1,
            );
            a += 0.045;
        }
        // ice shards standing on the ring
        for _ in 0..14 {
            let a = rnd.next() * TAU;
            let h2 = 2.0 + rnd.next() * 4.0;
            let sxp = cx + a.cos() * rx;
            let syp = cy + a.sin() * ry;
            g.pline(sxp, syp, sxp, syp - h2, cols[1], 1);
            g.px1(sxp, syp - h2, cols[0]);
        }
        // interior glitter
        g.alpha = alpha * 0.5;
        for _ in 0..16 {
            let a = rnd.next() * TAU;
            let rr = rnd.next();
            g.px1(
                cx + a.cos() * rx * 0.85 * rr,
                cy + a.sin() * ry * 0.85 * rr,
                cols[2],
            );
        }
        g.alpha = 1.0;
    }
    Sheet {
        img: g,
        fw,
        fh,
        ax: fw as f32 / 2.0,
        ay: fh as f32 / 2.0,
        dirs: 1,
        anims: single_anim(nf, 18.0, false),
    }
}

fn bake_slam_dust() -> Sheet {
    let (fw, fh, nf) = (112, 64, 7usize);
    let mut g = Canvas::new(fw * nf as i32, fh);
    let cols = [
        hex("#6b6355"),
        hex("#5a5248"),
        hex("#3d3830"),
        hex("#8a806c"),
    ];
    for f in 0..nf {
        let t = f as f32 / (nf - 1) as f32;
        let cx = f as f32 * fw as f32 + fw as f32 / 2.0;
        let cy = fh as f32 / 2.0;
        let rx = lerp(6.0, 50.0, t.powf(0.8));
        let ry = rx * 0.5;
        let mut rnd = Mulberry32::new((f * 17 + 3) as u32);
        g.alpha = 1.0 - t * 0.7;
        let mut a = 0.0f32;
        while a < TAU {
            let j = 0.85 + rnd.next() * 0.35;
            let col = cols[(rnd.next() * cols.len() as f32) as usize];
            let w = 1 + if rnd.next() < 0.5 { 1 } else { 0 };
            g.p(cx + a.cos() * rx * j, cy + a.sin() * ry * j, col, w, 1);
            a += 0.07;
        }
        for _ in 0..12 {
            let a = rnd.next() * TAU;
            let rr = 0.75 + rnd.next() * 0.3;
            // drawn in the JS argument order: the lift, then the radius, then
            // the colour, each of which pulls from the same seeded stream
            let lift = rnd.next() * 5.0 * t;
            let rad = 1.0 + rnd.next() * 2.0;
            let col = cols[(rnd.next() * 3.0) as usize];
            g.fill_circle(
                cx + a.cos() * rx * rr,
                cy + a.sin() * ry * rr - lift,
                rad,
                col,
            );
        }
        g.alpha = 1.0;
    }
    Sheet {
        img: g,
        fw,
        fh,
        ax: fw as f32 / 2.0,
        ay: fh as f32 / 2.0,
        dirs: 1,
        anims: single_anim(nf, 20.0, false),
    }
}

fn bake_spark(cols: [Rgba; 3]) -> Sheet {
    let (fw, fh, nf) = (18, 18, 4usize);
    let mut g = Canvas::new(fw * nf as i32, fh);
    for f in 0..nf {
        let t = f as f32 / (nf - 1) as f32;
        let cx = f as f32 * fw as f32 + 9.0;
        let cy = 9.0;
        let mut rnd = Mulberry32::new((f * 11 + 7) as u32);
        let r = lerp(2.0, 7.0, t);
        for i in 0..8 {
            let a = (i as f32 / 8.0) * TAU + rnd.next() * 0.5;
            let col = cols[(rnd.next() * cols.len() as f32) as usize];
            g.px1(cx + a.cos() * r, cy + a.sin() * r * 0.8, col);
            if t < 0.5 {
                g.px1(cx + a.cos() * r * 0.5, cy + a.sin() * r * 0.4, cols[0]);
            }
        }
        if f == 0 {
            g.fill_circle(cx, cy, 2.0, cols[0]);
        }
    }
    Sheet {
        img: g,
        fw,
        fh,
        ax: 9.0,
        ay: 9.0,
        dirs: 1,
        anims: single_anim(nf, 24.0, false),
    }
}

fn bake_blood() -> Sheet {
    let (fw, fh, nf) = (20, 20, 5usize);
    let mut g = Canvas::new(fw * nf as i32, fh);
    let cols = [hex("#a02828"), hex("#6e1a1a"), hex("#4a1212")];
    for f in 0..nf {
        let t = f as f32 / (nf - 1) as f32;
        let cx = f as f32 * fw as f32 + 10.0;
        let cy = 8.0;
        let mut rnd = Mulberry32::new((f * 23 + 1) as u32);
        for _ in 0..10 {
            let a = rnd.next() * TAU;
            let spd = 2.0 + rnd.next() * 5.0;
            let px2 = cx + a.cos() * spd * t * 1.6;
            let py2 = cy + a.sin() * spd * t * 0.8 + 8.0 * t * t; // gravity
            let col = cols[(rnd.next() * cols.len() as f32) as usize];
            let w = if rnd.next() < 0.4 { 2 } else { 1 };
            g.p(px2, py2, col, w, 1);
        }
    }
    Sheet {
        img: g,
        fw,
        fh,
        ax: 10.0,
        ay: 10.0,
        dirs: 1,
        anims: single_anim(nf, 20.0, false),
    }
}

fn bake_flame() -> Sheet {
    let (fw, fh, nf) = (10, 12, 4usize);
    let mut g = Canvas::new(fw * nf as i32, fh);
    for f in 0..nf {
        let ox = f as f32 * fw as f32;
        let mut rnd = Mulberry32::new((f * 19 + 2) as u32);
        let lean = ((f as f32 / nf as f32) * TAU).sin().round();
        g.fill_ellipse(ox + 5.0 + lean, 7.0, 2.0, 3.0, hex("#e0561f"));
        g.fill_ellipse(ox + 5.0 + lean, 8.0, 1.5, 2.0, hex("#ff9a3c"));
        g.p(ox + 4.0 + lean, 8.0, hex("#ffd27a"), 2, 2);
        g.px1(
            ox + 4.0 + lean - (rnd.next() * 2.0 - 1.0).round(),
            3.0 + rnd.next().round(),
            hex("#ff9a3c"),
        );
        g.px1(ox + 5.0 + lean, 2.0, hex("#e0561f"));
    }
    Sheet {
        img: g,
        fw,
        fh,
        ax: 5.0,
        ay: 10.0,
        dirs: 1,
        anims: single_anim(nf, 9.0, true),
    }
}

// -- decals -------------------------------------------------------------------

fn bake_crack_decal() -> Vec<Art> {
    let mut out = Vec::new();
    for v in 0..3 {
        let mut g = Canvas::new(48, 26);
        let mut rnd = Mulberry32::new((v * 97 + 11) as u32);
        let (cx, cy) = (24.0f32, 13.0f32);
        let arms = 5 + (rnd.next() * 3.0) as i32;
        for i in 0..arms {
            let mut a = (i as f32 / arms as f32) * TAU + rnd.next() * 0.8;
            let mut x = cx;
            let mut y = cy;
            let mut r = 0.0f32;
            let maxr = 8.0 + rnd.next() * 12.0;
            while r < maxr {
                let step = 2.0 + rnd.next() * 2.0;
                r += step;
                a += (rnd.next() - 0.5) * 0.8;
                let nx = cx + a.cos() * r;
                let ny = cy + a.sin() * r * 0.5;
                g.pline(x, y, nx, ny, hex("#14121f"), 1);
                if rnd.next() < 0.5 {
                    g.px1(nx + 1.0, ny, hex("#3a3648"));
                }
                x = nx;
                y = ny;
            }
        }
        g.fill_ellipse(cx, cy, 4.0, 2.0, hex("#14121f"));
        out.push(Art {
            img: g,
            ax: 24.0,
            ay: 13.0,
        });
    }
    out
}

fn bake_scorch_decal() -> Art {
    let mut g = Canvas::new(36, 20);
    let mut rnd = Mulberry32::new(321);
    for _ in 0..130 {
        let a = rnd.next() * TAU;
        let r = rnd.next().powf(0.6);
        let col = if rnd.next() < 0.6 {
            hex("#171420")
        } else {
            hex("#241c22")
        };
        g.px1(18.0 + a.cos() * r * 16.0, 10.0 + a.sin() * r * 8.0, col);
    }
    Art {
        img: g,
        ax: 18.0,
        ay: 10.0,
    }
}

fn bake_blood_decal() -> Vec<Art> {
    let mut out = Vec::new();
    for v in 0..3 {
        let mut g = Canvas::new(24, 14);
        let mut rnd = Mulberry32::new((v * 53 + 7) as u32);
        for _ in 0..40 {
            let a = rnd.next() * TAU;
            let r = rnd.next().powf(0.7);
            let col = if rnd.next() < 0.6 {
                hex("#4a1114")
            } else {
                hex("#611a1a")
            };
            let w = if rnd.next() < 0.3 { 2 } else { 1 };
            g.p(
                12.0 + a.cos() * r * 10.0,
                7.0 + a.sin() * r * 5.0,
                col,
                w,
                1,
            );
        }
        out.push(Art {
            img: g,
            ax: 12.0,
            ay: 7.0,
        });
    }
    out
}

// -- projectile sprites (baked pointing East, rotated at draw) ---------------
fn bake_projectile(kind: ProjKind) -> Sheet {
    let (nf, fw, fh) = (4usize, 20, 12);
    let mut g = Canvas::new(fw * nf as i32, fh);
    for f in 0..nf {
        let ox = f as f32 * fw as f32;
        let mut rnd = Mulberry32::new((f * 41 + 9) as u32);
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
                    g.p(tx, 5.0 + (rnd.next() - 0.5) * 3.0, col, 2, 1);
                }
                g.fill_circle(ox + 14.0, 6.0, 3.0, hex("#ff9a3c"));
                g.fill_circle(ox + 14.0, 6.0, 2.0, hex("#ffd27a"));
                g.p(ox + 14.0, 5.0, hex("#fff7d0"), 2, 2);
            }
            ProjKind::Frostbolt => {
                g.pline(ox + 4.0, 6.0, ox + 17.0, 6.0, hex("#5ac8f0"), 2);
                g.p(ox + 15.0, 5.0, hex("#eafcff"), 3, 2);
                g.p(ox + 10.0, 4.0, hex("#9be8ff"), 3, 1);
                g.p(ox + 10.0, 7.0, hex("#9be8ff"), 3, 1);
                for _ in 0..3 {
                    g.px1(
                        ox + 2.0 + rnd.next() * 6.0,
                        3.0 + rnd.next() * 6.0,
                        hex("#9be8ff"),
                    );
                }
            }
            ProjKind::Knife => {
                g.pline(ox + 4.0, 6.0, ox + 16.0, 6.0, hex("#b8e8c8"), 1);
                g.p(ox + 14.0, 5.0, hex("#e8fff0"), 2, 1);
                g.p(ox + 5.0, 5.0, hex("#5a9a6a"), 2, 3);
                g.alpha = 0.5;
                g.pline(ox + 1.0, 6.0, ox + 5.0, 6.0, hex("#7ddb5a"), 1);
                g.alpha = 1.0;
            }
            ProjKind::Arrow => {
                g.pline(ox + 4.0, 6.0, ox + 16.0, 6.0, hex("#8a7a5a"), 1);
                g.p(ox + 15.0, 5.0, hex("#c8c8c8"), 2, 2);
                g.p(ox + 4.0, 5.0, hex("#a0a0a0"), 1, 3);
            }
            ProjKind::Bolt => {
                // shorter and heavier than an arrow
                g.pline(ox + 7.0, 6.0, ox + 16.0, 6.0, hex("#6a5a44"), 1);
                g.p(ox + 14.0, 5.0, hex("#e8f0f8"), 3, 2);
                g.p(ox + 7.0, 5.0, hex("#8a929e"), 1, 3);
                g.alpha = 0.4;
                g.pline(ox + 3.0, 6.0, ox + 7.0, 6.0, hex("#c8d2dd"), 1);
                g.alpha = 1.0;
            }
            ProjKind::Cultbolt => {
                g.fill_circle(ox + 13.0, 6.0, 3.0, hex("#8a3aa8"));
                g.fill_circle(ox + 13.0, 6.0, 2.0, hex("#c86bff"));
                g.p(ox + 13.0, 5.0, hex("#f0d8ff"), 2, 2);
                for _ in 0..4 {
                    g.px1(
                        ox + 4.0 + rnd.next() * 6.0,
                        4.0 + rnd.next() * 5.0,
                        hex("#8a3aa8"),
                    );
                }
            }
            ProjKind::Spark => {
                // a jittering scribble of current, redrawn every frame
                let mut x = ox + 5.0;
                let mut y = 6.0;
                for _ in 0..5 {
                    let nx = x + 2.0 + rnd.next() * 1.5;
                    let ny = 3.0 + rnd.next() * 6.0;
                    g.pline(x, y, nx, ny, hex("#ffe66a"), 1);
                    x = nx;
                    y = ny;
                }
                g.p(ox + 13.0, 5.0, hex("#fff7d0"), 2, 2);
                g.alpha = 0.5;
                g.px1(ox + 3.0, 4.0 + rnd.next() * 4.0, hex("#c8b03c"));
                g.alpha = 1.0;
            }
            ProjKind::Venom => {
                // a gobbet of something that should not touch skin
                g.fill_ellipse(13.0, 6.0, 4.0, 3.0, hex("#3f6a24"));
                g.fill_ellipse(13.0, 6.0, 2.6, 2.0, hex("#7ab53a"));
                g.px1(12.0, 5.0, hex("#d4ff8a"));
                for _ in 0..4 {
                    g.px1(
                        4.0 + rnd.next() * 6.0,
                        4.0 + rnd.next() * 5.0,
                        hex("#3f6a24"),
                    );
                }
            }
            ProjKind::BallLightning => {
                // a fat slow orb with current crawling round its rim
                g.fill_circle(ox + 10.0, 6.0, 5.0, hex("#8a7a1a"));
                g.fill_circle(ox + 10.0, 6.0, 4.0, hex("#e8e66a"));
                g.fill_circle(ox + 10.0, 6.0, 2.0, hex("#fff7d0"));
                for i in 0..5 {
                    let a = (f as f32 * 0.7 + i as f32 * TAU / 5.0) % TAU;
                    g.px1(ox + 10.0 + a.cos() * 5.0, 6.0 + a.sin() * 5.0, hex("#ffffff"));
                }
            }
        }
    }
    Sheet {
        img: g,
        fw,
        fh,
        ax: 12.0,
        ay: 6.0,
        dirs: 1,
        anims: single_anim(nf, 14.0, true),
    }
}

// -- pickups ------------------------------------------------------------------
fn bake_gem_sprite(color: Rgba) -> Sheet {
    let (nf, fw, fh) = (4usize, 12, 14);
    let mut g = Canvas::new(fw * nf as i32, fh);
    let lite = shade(color, 1.5);
    let dark = shade(color, 0.55);
    for f in 0..nf {
        let ox = f as f32 * fw as f32;
        let cx = ox + 6.0;
        let cy = 7.0;
        // faceted crystal
        for y in -4..=4 {
            let w = 3.0 - (y as f32).abs() * 0.7;
            let x0 = (-w).round() as i32;
            let x1 = w.round() as i32;
            for x in x0..=x1 {
                g.px1(
                    cx + x as f32,
                    cy + y as f32,
                    if x < 0 { color } else { dark },
                );
            }
        }
        g.p(cx - 1.0, cy - 2.0, lite, 1, 3);
        // travelling sparkle
        let sp = [(-2.0, -3.0), (2.0, -1.0), (0.0, 3.0), (-2.0, 1.0)][f];
        g.px1(cx + sp.0, cy + sp.1, hex("#ffffff"));
    }
    Sheet {
        img: g,
        fw,
        fh,
        ax: 6.0,
        ay: 12.0,
        dirs: 1,
        anims: single_anim(nf, 6.0, true),
    }
}

fn bake_orb_pickup(color: Rgba) -> Art {
    let mut g = Canvas::new(8, 8);
    g.fill_circle(4.0, 4.0, 3.0, shade(color, 0.7));
    g.fill_circle(3.0, 3.0, 2.0, color);
    g.px1(3.0, 2.0, shade(color, 1.7));
    g.outline(OUTLINE_COL);
    Art {
        img: g,
        ax: 4.0,
        ay: 7.0,
    }
}

// -- item icons: the same shapes the actor wears, drawn small ------------------
pub fn bake_item_icon(it: &Item) -> Art {
    bake_item_icon_from(it, None)
}

/// The icon for an item. Given a painted weapon, the icon is that painting —
/// scaled and turned into the pose the icon uses — so the thing on the ground
/// and in the panel is the same weapon the exile swings.
pub fn bake_item_icon_from(it: &Item, painted: Option<&Canvas>) -> Art {
    let mut g = Canvas::new(16, 16);
    match it.slot {
        SlotKind::Weapon => {
            let scale = (11.0 / it.art.len.max(1.0)).min(1.0);
            let w2 = WpnArt {
                len: it.art.len * scale,
                ..it.art
            };
            let ranged = it.art.class == WClass::Bow || it.art.class == WClass::Crossbow;
            let (gx, gy, ang) = if ranged {
                (4.0, 8.0, 0.0)
            } else {
                (3.0, 13.0, -PI / 4.0)
            };
            if let Some(spr) = painted {
                // the same stamp the character sheet makes, at icon size
                g.blit_transform(
                    spr,
                    0,
                    0,
                    spr.w,
                    spr.h,
                    gx,
                    gy,
                    ang,
                    scale,
                    scale,
                    WPN_GRIP_X * scale,
                    WPN_GRIP_Y * scale,
                );
                // and the parts the game keeps drawing: string, arrow, bolt
                draw_weapon_shape(
                    &mut g,
                    &w2,
                    gx,
                    gy,
                    ang,
                    None,
                    &WOpts {
                        draw: if it.art.class == WClass::Crossbow {
                            1.0
                        } else if ranged {
                            0.35
                        } else {
                            0.0
                        },
                        skew: 1.0,
                        head_side: 1.0,
                        body_from_sprite: true,
                        canonical: true,
                        ..Default::default()
                    },
                );
                g.outline(OUTLINE_COL);
                return Art {
                    img: g,
                    ax: 8.0,
                    ay: 14.0,
                };
            }
            if ranged {
                draw_weapon_shape(
                    &mut g,
                    &w2,
                    4.0,
                    8.0,
                    0.0,
                    None,
                    &WOpts {
                        draw: if it.art.class == WClass::Crossbow {
                            1.0
                        } else {
                            0.35
                        },
                        skew: 1.0,
                        head_side: 1.0,
                        ..Default::default()
                    },
                );
            } else {
                draw_weapon_shape(
                    &mut g,
                    &w2,
                    3.0,
                    13.0,
                    -PI / 4.0,
                    None,
                    &WOpts {
                        skew: 1.0,
                        head_side: 1.0,
                        ..Default::default()
                    },
                );
            }
        }
        SlotKind::Helm => {
            let mut pal = player_pal();
            pal.apply(&it.pal);
            g.fill_circle(8.0, 9.0, 4.0, pal.hood);
            g.p(4.0, 8.0, shade(pal.hood, 1.3), 8, 1);
            g.p(10.0, 6.0, pal.hood_d, 1, 4);
            if it.shape == HelmShape::Horned {
                g.px1(3.0, 6.0, pal.trim);
                g.px1(13.0, 6.0, pal.trim);
            }
            if it.shape == HelmShape::Crown {
                for i in -1..=1 {
                    g.px1(
                        8.0 + i as f32 * 3.0,
                        3.0 - if i == 0 { 1.0 } else { 0.0 },
                        hex("#ffd24a"),
                    );
                }
            }
            if it.shape == HelmShape::Cap {
                g.p(3.0, 10.0, shade(pal.hood, 0.7), 10, 1);
            }
            if it.shape == HelmShape::Great {
                g.p(5.0, 9.0, hex("#161226"), 6, 1);
            }
        }
        SlotKind::Body => {
            let mut pal = player_pal();
            pal.apply(&it.pal);
            for y in 3..=13 {
                let w2 = 3.0 + (y - 3) as f32 * 0.22;
                let x0 = (8.0 - w2).round() as i32;
                let x1 = (8.0 + w2).round() as i32;
                for x in x0..=x1 {
                    if it.style == BodyStyle::Robe && y == 13 && (x + y).rem_euclid(3) == 0 {
                        continue;
                    }
                    g.px1(
                        x as f32,
                        y as f32,
                        if x > 8 { pal.cloth_d } else { pal.cloth },
                    );
                }
            }
            g.p(4.0, 3.0, shade(pal.cloth, 1.35), 3, 1);
            if it.style == BodyStyle::Plate {
                g.p(3.0, 3.0, shade(pal.cloth, 1.3), 3, 2);
                g.p(10.0, 3.0, shade(pal.cloth, 1.3), 3, 2);
            }
            if it.style == BodyStyle::Mail {
                let mut y = 4;
                while y <= 12 {
                    let mut x = 6;
                    while x <= 10 {
                        g.px1(x as f32, y as f32, shade(pal.cloth, 1.22));
                        x += 2;
                    }
                    y += 2;
                }
            }
            if it.style == BodyStyle::Leather {
                g.pline(5.0, 4.0, 11.0, 10.0, pal.trim, 1);
            }
            g.p(5.0, 11.0, pal.belt.unwrap_or(pal.cloth_d), 6, 1);
        }
    }
    g.outline(OUTLINE_COL);
    Art {
        img: g,
        ax: 8.0,
        ay: 14.0,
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

/// how tall a wall block stands above the ground it sits on
pub const WALL_H: i32 = 18;

/// One ground tile of a biome. `accent` is the patch colour laid over the base
/// (moss, snow, scorch); `style` is what the ground itself is made of.
fn bake_tile(seed: u32, base: Rgba, style: TileStyle, accent: Option<Rgba>) -> Canvas {
    let mut g = Canvas::new(32, 16);
    let mut rnd = Mulberry32::new(seed);
    // grain: how speckled the surface is, and how far the speckles stray
    let (grit, spread) = match style {
        TileStyle::Rock | TileStyle::Ash => (0.13, 0.24),
        TileStyle::Sand => (0.22, 0.10),
        TileStyle::Snow => (0.10, 0.07),
        TileStyle::Basalt => (0.18, 0.30),
        TileStyle::Jungle => (0.26, 0.22),
        TileStyle::Salt => (0.12, 0.09),
        TileStyle::Fungal => (0.16, 0.26),
    };
    for y in 0..16 {
        let hw = diamond_row(y);
        let x0 = (16.0 - hw).ceil() as i32;
        let x1 = (16.0 + hw).floor() as i32 - 1;
        for x in x0..=x1 {
            let mut col = base;
            let r = rnd.next();
            if r < grit * 0.45 {
                col = shade(base, 1.0 - spread);
            } else if r < grit * 0.85 {
                col = shade(base, 1.0 + spread * 0.8);
            } else if r < grit {
                col = shade(base, 1.0 - spread * 1.6);
            }
            g.px1(x as f32, y as f32, col);
        }
    }
    // top-left edge light, bottom-right edge dark: the tile reads as a facet
    for y in 0..8 {
        let hw = diamond_row(y);
        g.px1((16.0 - hw).ceil(), y as f32, shade(base, 1.22));
    }
    for y in 8..16 {
        let hw = diamond_row(y);
        g.px1((16.0 + hw).floor() - 1.0, y as f32, shade(base, 0.72));
    }

    match style {
        TileStyle::Rock | TileStyle::Ash => {
            if rnd.next() < 0.5 {
                let mut x = 8.0 + rnd.next() * 14.0;
                let mut y = 3.0 + rnd.next() * 8.0;
                for _ in 0..5 {
                    let nx = x + rnd.next() * 4.0 - 1.0;
                    let ny = y + rnd.next() * 3.0 - 1.0;
                    g.pline(x, y, nx, ny, shade(base, 0.5), 1);
                    x = nx;
                    y = ny;
                }
            }
            if style == TileStyle::Ash {
                // drifts of ash lying along the facet
                for _ in 0..4 {
                    let y = rnd.randi(3, 12);
                    let hw = diamond_row(y);
                    let x = 16.0 - hw + rnd.next() * hw * 1.6;
                    g.p(x, y as f32, shade(base, 1.3), rnd.randi(2, 5), 1);
                }
            }
        }
        TileStyle::Sand => {
            // wind ripples, running along the grain of the diamond
            for _ in 0..3 {
                let y = rnd.randi(2, 13);
                let hw = diamond_row(y);
                let x = 16.0 - hw + rnd.next() * hw;
                let len = 3 + rnd.randi(0, 6);
                g.p(x, y as f32, shade(base, 0.88), len, 1);
                g.p(x + 1.0, y as f32 - 1.0, shade(base, 1.12), len - 1, 1);
            }
        }
        TileStyle::Snow => {
            // a few hard sparkles, and nothing else — snow is a flat white lie
            for _ in 0..3 {
                let y = rnd.randi(2, 13);
                let hw = diamond_row(y);
                let x = 16.0 - hw + rnd.next() * hw * 2.0;
                g.px1(x, y as f32, hex("#ffffff"));
            }
            if rnd.next() < 0.25 {
                // black ice showing through
                let y = rnd.randi(5, 11);
                let hw = diamond_row(y);
                let x = 16.0 - hw + rnd.next() * hw;
                g.p(x, y as f32, shade(base, 0.72), rnd.randi(3, 6), 1);
            }
        }
        TileStyle::Basalt => {
            // angular fracture, and once in a while the heat below shows
            let cx = 10.0 + rnd.next() * 12.0;
            let cy = 4.0 + rnd.next() * 7.0;
            for i in 0..3 {
                let a = rnd.next() * TAU;
                g.pline(
                    cx,
                    cy,
                    cx + a.cos() * (3.0 + i as f32),
                    cy + a.sin() * (2.0 + i as f32) * 0.5,
                    shade(base, 0.5),
                    1,
                );
            }
            if rnd.next() < 0.18 {
                g.px1(cx, cy, hex("#c03a10"));
                g.px1(cx + 1.0, cy, hex("#e0561f"));
            }
        }
        TileStyle::Jungle => {
            // leaf litter and roots
            for _ in 0..5 {
                let y = rnd.randi(2, 13);
                let hw = diamond_row(y);
                let x = 16.0 - hw + rnd.next() * hw * 1.8;
                let c = if rnd.next() < 0.5 {
                    shade(base, 1.35)
                } else {
                    hex("#4a3a1e")
                };
                g.p(x, y as f32, c, rnd.randi(1, 3), 1);
            }
        }
        TileStyle::Salt => {
            // a polygon of crust, drawn as three straight cracks
            for _ in 0..3 {
                let y0 = rnd.randi(3, 12) as f32;
                let hw = diamond_row(y0 as i32);
                let x0 = 16.0 - hw + rnd.next() * hw * 1.6;
                let len = 4.0 + rnd.next() * 7.0;
                let dy = (rnd.next() - 0.5) * 4.0;
                g.pline(x0, y0, x0 + len, y0 + dy, shade(base, 0.78), 1);
            }
        }
        TileStyle::Fungal => {
            // spores caught in the dark
            for _ in 0..4 {
                let y = rnd.randi(2, 13);
                let hw = diamond_row(y);
                let x = 16.0 - hw + rnd.next() * hw * 2.0;
                let c = if rnd.next() < 0.5 {
                    hex("#6a4a8a")
                } else {
                    hex("#3a7a7a")
                };
                g.px1(x, y as f32, c);
            }
        }
    }

    if let Some(a) = accent {
        let n = match style {
            TileStyle::Snow | TileStyle::Salt => 16,
            _ => 26,
        };
        for _ in 0..n {
            let y = rnd.randi(2, 13);
            let hw = diamond_row(y);
            let x = 16.0 - hw + rnd.next() * hw * 2.0;
            let col = if rnd.next() < 0.6 { a } else { shade(a, 1.25) };
            let w = if rnd.next() < 0.4 { 2 } else { 1 };
            g.p(x, y as f32, col, w, 1);
        }
    }
    g
}

/// The ten variants a biome's ground is drawn from: six of plain floor, two
/// patched with the biome's first accent, two with its second.
fn bake_biome_tiles(def: &crate::atlas::BiomeDef) -> Vec<Canvas> {
    let mut tiles = Vec::new();
    for i in 0..6u32 {
        let base = shade(def.ground, 0.94 + (i as f64) * 0.024);
        tiles.push(bake_tile(i * 101 + 7, base, def.style, None));
    }
    tiles.push(bake_tile(701, def.ground, def.style, Some(def.accent_a)));
    tiles.push(bake_tile(809, def.ground, def.style, Some(def.accent_a)));
    tiles.push(bake_tile(907, def.ground, def.style, Some(def.accent_b)));
    tiles.push(bake_tile(1013, def.ground, def.style, Some(def.accent_b)));
    tiles
}

/// Water, lava, swamp or glowing shallows, in a few frames so it moves.
fn bake_liquid_tiles(l: Liquid) -> Vec<Canvas> {
    let (surface, deep, hi) = l.cols();
    let mut out = Vec::new();
    for f in 0..4u32 {
        let mut g = Canvas::new(32, 16);
        let mut rnd = Mulberry32::new(f * 733 + 17);
        // a body of liquid has to tile seamlessly, so the tile is nearly flat:
        // any gradient inside it would draw a grid across the whole lake
        for y in 0..16 {
            let hw = diamond_row(y);
            let x0 = (16.0 - hw).ceil() as i32;
            let x1 = (16.0 + hw).floor() as i32 - 1;
            for x in x0..=x1 {
                let r = rnd.next();
                let col = if r < 0.16 {
                    deep
                } else if r < 0.22 {
                    shade(surface, 1.12)
                } else {
                    surface
                };
                g.px1(x as f32, y as f32, col);
            }
        }
        // the light caught on the surface, drifting frame to frame
        let ph = f as f32 * TAU / 4.0;
        for i in 0..3 {
            let y = 4.0 + i as f32 * 4.0 + (ph + i as f32 * 2.1).sin() * 1.4;
            let hw = diamond_row(y as i32);
            let x = 16.0 - hw * 0.5 + (ph * 0.8 + i as f32 * 1.7).cos() * hw * 0.6;
            g.p(x, y, hi, 2 + (i % 2), 1);
        }
        if l == Liquid::Lava {
            // crust floating on the top
            for _ in 0..3 {
                let y = rnd.randi(3, 12);
                let hw = diamond_row(y);
                let x = 16.0 - hw + rnd.next() * hw * 1.5;
                g.p(x, y as f32, hex("#3a1a12"), rnd.randi(2, 5), 1);
            }
        }
        out.push(g);
    }
    out
}

/// A block of the biome's rock, one tile square, standing `WALL_H` tall. The
/// top face sits where the ground tile would be and the two near faces hang
/// down toward the viewer, which is what makes a corridor read as a corridor.
fn bake_wall_block(def: &crate::atlas::BiomeDef) -> Art {
    let hgt = 16 + WALL_H;
    let mut g = Canvas::new(32, hgt);
    let top = def.wall_top;
    let side_l = shade(def.wall_side, 1.12);
    let side_r = shade(def.wall_side, 0.82);
    let mut rnd = Mulberry32::new(0x5A17 ^ (top[0] as u32) << 8 ^ top[1] as u32);

    // the two faces first, so the top can sit cleanly on them
    for x in 0..32 {
        let edge = if x < 16 { 8.0 + x as f32 * 0.5 } else { 8.0 + (31 - x) as f32 * 0.5 };
        let col = if x < 16 { side_l } else { side_r };
        for y in 0..WALL_H {
            let yy = edge + y as f32;
            let mut c = col;
            let r = rnd.next();
            if r < 0.08 {
                c = shade(col, 0.8);
            } else if r < 0.14 {
                c = shade(col, 1.15);
            }
            // darker toward the foot, so the block has weight
            let k = 1.0 - (y as f64 / WALL_H as f64) * 0.30;
            g.px1(x as f32, yy, shade(c, k));
        }
    }
    // top face
    for y in 0..16 {
        let hw = diamond_row(y);
        let x0 = (16.0 - hw).ceil() as i32;
        let x1 = (16.0 + hw).floor() as i32 - 1;
        for x in x0..=x1 {
            let mut c = top;
            let r = rnd.next();
            if r < 0.09 {
                c = shade(top, 0.86);
            } else if r < 0.15 {
                c = shade(top, 1.14);
            }
            g.px1(x as f32, y as f32, c);
        }
    }
    // the bright lip along the north-west edges, and the dark seam at the front
    for y in 0..8 {
        let hw = diamond_row(y);
        g.px1((16.0 - hw).ceil(), y as f32, shade(top, 1.3));
        g.px1((16.0 + hw).floor() - 1.0, y as f32, shade(top, 1.12));
    }
    for y in 8..16 {
        let hw = diamond_row(y);
        g.px1((16.0 - hw).ceil(), y as f32, shade(top, 0.94));
        g.px1((16.0 + hw).floor() - 1.0, y as f32, shade(top, 0.86));
    }
    // the corner where the two faces meet
    for y in 0..WALL_H {
        g.px1(16.0, 16.0 + y as f32, shade(def.wall_side, 0.7));
    }
    Art {
        img: g,
        ax: 16.0,
        ay: WALL_H as f32,
    }
}

fn bake_prop(name: PropKind) -> PropDef {
    match name {
        PropKind::Pillar => {
            let mut g = Canvas::new(20, 44);
            for y in 8..40 {
                g.p(6.0, y as f32, hex("#4a4658"), 8, 1);
                g.p(6.0, y as f32, hex("#5a5668"), 2, 1);
                g.p(12.0, y as f32, hex("#37344a"), 2, 1);
            }
            g.p(4.0, 4.0, hex("#514d60"), 12, 4);
            g.p(4.0, 4.0, hex("#5f5b6e"), 12, 1);
            g.p(4.0, 38.0, hex("#3d3a4e"), 12, 4);
            let mut rnd = Mulberry32::new(55);
            for _ in 0..10 {
                g.px1(
                    6.0 + rnd.next() * 8.0,
                    10.0 + rnd.next() * 26.0,
                    hex("#2c2a3c"),
                );
            }
            for _ in 0..8 {
                g.px1(
                    6.0 + rnd.next() * 6.0,
                    26.0 + rnd.next() * 12.0,
                    hex("#2c3a24"),
                );
            }
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art {
                    img: g,
                    ax: 10.0,
                    ay: 42.0,
                },
                r: 0.42,
                torch: false,
                light: None,
            }
        }
        PropKind::PillarBroken => {
            let mut g = Canvas::new(20, 26);
            for y in 6..22 {
                g.p(6.0, y as f32, hex("#4a4658"), 8, 1);
                g.p(6.0, y as f32, hex("#5a5668"), 2, 1);
                g.p(12.0, y as f32, hex("#37344a"), 2, 1);
            }
            // jagged top
            g.p(6.0, 4.0, hex("#514d60"), 3, 2);
            g.p(10.0, 2.0, hex("#514d60"), 2, 4);
            g.p(13.0, 5.0, hex("#514d60"), 1, 1);
            g.p(4.0, 20.0, hex("#3d3a4e"), 12, 4);
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art {
                    img: g,
                    ax: 10.0,
                    ay: 24.0,
                },
                r: 0.42,
                torch: false,
                light: None,
            }
        }
        PropKind::Rock => {
            let mut g = Canvas::new(18, 12);
            g.fill_ellipse(9.0, 7.0, 7.0, 4.0, hex("#3d3a4e"));
            g.fill_ellipse(8.0, 6.0, 5.0, 3.0, hex("#4a4658"));
            g.p(5.0, 4.0, hex("#5a5668"), 4, 2);
            g.p(11.0, 8.0, hex("#2c2a3c"), 4, 2);
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art {
                    img: g,
                    ax: 9.0,
                    ay: 10.0,
                },
                r: 0.4,
                torch: false,
                light: None,
            }
        }
        PropKind::Bones => {
            let mut g = Canvas::new(20, 10);
            let mut rnd = Mulberry32::new(77);
            for _ in 0..9 {
                // the argument order here is the RNG draw order in the JS
                let x = 2.0 + rnd.next() * 14.0;
                let y = 3.0 + rnd.next() * 5.0;
                let x1 = x + 2.0 + rnd.next() * 3.0;
                let y1 = y + rnd.next() * 2.0 - 1.0;
                let col = if rnd.next() < 0.6 {
                    hex("#b7ae97")
                } else {
                    hex("#8e8672")
                };
                g.pline(x, y, x1, y1, col, 1);
            }
            g.fill_circle(14.0, 4.0, 2.0, hex("#b7ae97"));
            g.px1(13.0, 4.0, hex("#211d28"));
            g.px1(15.0, 4.0, hex("#211d28"));
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art {
                    img: g,
                    ax: 10.0,
                    ay: 8.0,
                },
                r: 0.0,
                torch: false,
                light: None,
            }
        }
        PropKind::Grave => {
            let mut g = Canvas::new(14, 18);
            for y in 4..15 {
                g.p(3.0, y as f32, hex("#413e52"), 8, 1);
            }
            g.p(4.0, 2.0, hex("#413e52"), 6, 2);
            g.p(5.0, 1.0, hex("#413e52"), 4, 1);
            g.p(4.0, 2.0, hex("#514d60"), 6, 1);
            g.p(3.0, 4.0, hex("#514d60"), 2, 8);
            g.p(6.0, 6.0, hex("#2c2a3c"), 2, 1);
            g.p(5.0, 8.0, hex("#2c2a3c"), 4, 1);
            g.p(2.0, 14.0, hex("#33303f"), 10, 3);
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art {
                    img: g,
                    ax: 7.0,
                    ay: 16.0,
                },
                r: 0.35,
                torch: false,
                light: None,
            }
        }
        PropKind::Tree => {
            let mut g = Canvas::new(30, 42);
            g.pline(15.0, 40.0, 14.0, 22.0, hex("#2e2430"), 3);
            g.pline(14.0, 24.0, 8.0, 12.0, hex("#2e2430"), 2);
            g.pline(14.0, 24.0, 22.0, 10.0, hex("#2e2430"), 2);
            g.pline(8.0, 12.0, 4.0, 6.0, hex("#241c26"), 1);
            g.pline(8.0, 12.0, 12.0, 4.0, hex("#241c26"), 1);
            g.pline(22.0, 10.0, 26.0, 4.0, hex("#241c26"), 1);
            g.pline(22.0, 10.0, 19.0, 3.0, hex("#241c26"), 1);
            g.pline(15.0, 32.0, 21.0, 26.0, hex("#241c26"), 1);
            g.p(13.0, 36.0, hex("#3a2e3c"), 2, 4);
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art {
                    img: g,
                    ax: 15.0,
                    ay: 40.0,
                },
                r: 0.38,
                torch: false,
                light: None,
            }
        }
        PropKind::Shroom => {
            let mut g = Canvas::new(10, 9);
            g.p(2.0, 5.0, hex("#4a5a6a"), 2, 3);
            g.p(6.0, 6.0, hex("#4a5a6a"), 1, 2);
            g.fill_circle(3.0, 4.0, 2.0, hex("#4ac8d8"));
            g.p(2.0, 3.0, hex("#9af0f8"), 2, 1);
            g.fill_circle(6.0, 5.0, 1.0, hex("#4ac8d8"));
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art {
                    img: g,
                    ax: 5.0,
                    ay: 8.0,
                },
                r: 0.0,
                torch: false,
                light: Some((26.0, rgba(70, 190, 210, 0.5))),
            }
        }
        PropKind::Torch => {
            let mut g = Canvas::new(12, 28);
            g.p(5.0, 8.0, hex("#3a2e26"), 2, 18);
            g.p(4.0, 25.0, hex("#2c241e"), 4, 2);
            g.p(4.0, 7.0, hex("#5a5040"), 4, 2);
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art {
                    img: g,
                    ax: 6.0,
                    ay: 26.0,
                },
                r: 0.22,
                torch: true,
                light: Some((72.0, rgba(255, 168, 72, 0.75))),
            }
        }

        // ================================================================
        // DESERT
        // ================================================================
        PropKind::Cactus => {
            // a saguaro: ribbed column, two arms, and spines all over it
            let mut g = Canvas::new(22, 42);
            let body = hex("#3f7a45");
            let lite = hex("#569a55");
            let dark = hex("#2a5630");
            let column = |g: &mut Canvas, x: f32, y0: f32, y1: f32, w: f32| {
                for y in y0 as i32..y1 as i32 {
                    g.p(x, y as f32, body, w as i32, 1);
                    g.p(x, y as f32, lite, 1, 1);
                    g.p(x + w - 1.0, y as f32, dark, 1, 1);
                }
            };
            column(&mut g, 8.0, 6.0, 40.0, 6.0);
            g.fill_ellipse(11.0, 6.0, 3.0, 2.0, lite);
            // the arms: out, then up
            column(&mut g, 3.0, 20.0, 32.0, 4.0);
            g.p(4.0, 20.0, body, 6, 3);
            g.fill_ellipse(5.0, 20.0, 2.0, 1.5, lite);
            column(&mut g, 15.0, 15.0, 30.0, 4.0);
            g.p(12.0, 15.0, body, 6, 3);
            g.fill_ellipse(17.0, 15.0, 2.0, 1.5, lite);
            let mut rnd = Mulberry32::new(311);
            for _ in 0..26 {
                let x = 3.0 + rnd.next() * 16.0;
                let y = 8.0 + rnd.next() * 30.0;
                g.px1(x, y, hex("#e8e0b0"));
            }
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 11.0, ay: 40.0 },
                r: 0.34,
                torch: false,
                light: None,
            }
        }
        PropKind::CactusSmall => {
            // a barrel cactus, flowering
            let mut g = Canvas::new(16, 15);
            g.fill_ellipse(8.0, 10.0, 6.0, 5.0, hex("#3f7a45"));
            g.fill_ellipse(7.0, 9.0, 4.0, 3.5, hex("#569a55"));
            for i in 0..5 {
                let x = 3.0 + i as f32 * 2.5;
                g.pline(x, 5.0, x, 14.0, hex("#2a5630"), 1);
            }
            let mut rnd = Mulberry32::new(97);
            for _ in 0..10 {
                g.px1(3.0 + rnd.next() * 10.0, 6.0 + rnd.next() * 8.0, hex("#e8e0b0"));
            }
            g.p(6.0, 3.0, hex("#e0603c"), 3, 2);
            g.px1(7.0, 2.0, hex("#ffb07a"));
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 8.0, ay: 14.0 },
                r: 0.0,
                torch: false,
                light: None,
            }
        }
        PropKind::PalmTree => {
            // leaning trunk, a crown of fronds and a couple of dates
            let mut g = Canvas::new(30, 46);
            let trunk = hex("#6b5030");
            let trunk_d = hex("#4a3620");
            for y in 10..44 {
                let t = (y - 10) as f32 / 34.0;
                let x = 15.0 - (1.0 - t) * 5.0;
                g.p(x, y as f32, trunk, 4, 1);
                g.p(x + 3.0, y as f32, trunk_d, 1, 1);
                if (y - 10) % 4 == 0 {
                    g.p(x, y as f32, hex("#84663f"), 4, 1);
                }
            }
            let leaf = hex("#3f8a45");
            let leaf_d = hex("#2a6030");
            let leaf_l = hex("#63b05a");
            for i in 0..7 {
                let a = -PI + i as f32 * (PI / 6.0);
                let (cx, cy) = (10.0f32, 10.0f32);
                for s in 0..9 {
                    let t = s as f32 / 8.0;
                    let x = cx + a.cos() * t * 11.0;
                    let y = cy + a.sin() * t * 6.0 + t * t * 5.0;
                    let c = if s < 3 { leaf_l } else if s < 6 { leaf } else { leaf_d };
                    g.p(x, y, c, 2, 2);
                }
            }
            g.fill_ellipse(10.0, 10.0, 3.0, 2.0, leaf_d);
            g.px1(9.0, 12.0, hex("#b0602a"));
            g.px1(11.0, 13.0, hex("#b0602a"));
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 15.0, ay: 44.0 },
                r: 0.3,
                torch: false,
                light: None,
            }
        }
        PropKind::DeadBush => {
            let mut g = Canvas::new(18, 14);
            let mut rnd = Mulberry32::new(413);
            for _ in 0..12 {
                let x = 9.0 + (rnd.next() - 0.5) * 10.0;
                let y = 12.0;
                let x1 = x + (rnd.next() - 0.5) * 9.0;
                let y1 = 2.0 + rnd.next() * 6.0;
                let col = if rnd.next() < 0.5 { hex("#8a7048") } else { hex("#5f4c30") };
                g.pline(x, y, x1, y1, col, 1);
            }
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 9.0, ay: 12.0 },
                r: 0.0,
                torch: false,
                light: None,
            }
        }
        PropKind::DesertRock => {
            let mut g = Canvas::new(24, 18);
            g.fill_ellipse(12.0, 12.0, 11.0, 6.0, hex("#8a6f44"));
            g.fill_ellipse(11.0, 10.0, 8.0, 5.0, hex("#a8875a"));
            g.fill_ellipse(10.0, 8.0, 5.0, 3.0, hex("#c2a373"));
            // wind-cut bands
            g.p(3.0, 11.0, hex("#7a6038"), 16, 1);
            g.p(5.0, 14.0, hex("#7a6038"), 13, 1);
            g.p(6.0, 6.0, hex("#d8bc8a"), 6, 1);
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 12.0, ay: 16.0 },
                r: 0.42,
                torch: false,
                light: None,
            }
        }
        // ================================================================
        // FROST
        // ================================================================
        PropKind::SnowTree => {
            // a conifer wearing more snow than needles
            let mut g = Canvas::new(24, 42);
            g.p(11.0, 30.0, hex("#3a2e22"), 3, 10);
            let green = [hex("#24503a"), hex("#2e6446"), hex("#1c4030")];
            for tier in 0..4 {
                let y = 6.0 + tier as f32 * 7.0;
                let w = 5.0 + tier as f32 * 3.0;
                for k in 0..8 {
                    let yy = y + k as f32;
                    let ww = w * (k as f32 / 8.0) + 2.0;
                    g.p(12.0 - ww, yy, green[tier % 3], (ww * 2.0) as i32, 1);
                }
                // snow sitting on the shoulders of each tier
                for k in 0..3 {
                    let yy = y + k as f32;
                    let ww = w * ((k + 1) as f32 / 8.0) + 2.0;
                    g.p(12.0 - ww, yy, hex("#e4eef8"), (ww * 2.0) as i32, 1);
                }
            }
            g.p(11.0, 3.0, hex("#e4eef8"), 2, 4);
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 12.0, ay: 40.0 },
                r: 0.34,
                torch: false,
                light: None,
            }
        }
        PropKind::IceSpike => {
            // a shard of blue ice out of the ground, lit from inside
            let mut g = Canvas::new(18, 32);
            let ice = hex("#8fc8e8");
            let ice_l = hex("#d8f0ff");
            let ice_d = hex("#4a86ac");
            for y in 4..30 {
                let t = (y - 4) as f32 / 26.0;
                let hw = 1.0 + t * 5.0;
                g.p(9.0 - hw, y as f32, ice, (hw * 2.0) as i32, 1);
                g.p(9.0 - hw, y as f32, ice_l, 2, 1);
                g.p(9.0 + hw - 2.0, y as f32, ice_d, 2, 1);
            }
            g.p(6.0, 20.0, ice_d, 2, 10);
            g.p(11.0, 16.0, ice_l, 1, 8);
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 9.0, ay: 30.0 },
                r: 0.32,
                torch: false,
                light: Some((26.0, rgba(150, 210, 255, 0.35))),
            }
        }
        PropKind::Snowdrift => {
            let mut g = Canvas::new(26, 12);
            g.fill_ellipse(13.0, 9.0, 12.0, 4.0, hex("#c8d8e8"));
            g.fill_ellipse(11.0, 7.0, 9.0, 3.0, hex("#e4eef8"));
            g.fill_ellipse(16.0, 8.0, 5.0, 2.0, hex("#f4fbff"));
            PropDef {
                art: Art { img: g, ax: 13.0, ay: 11.0 },
                r: 0.0,
                torch: false,
                light: None,
            }
        }
        PropKind::FrozenRock => {
            let mut g = Canvas::new(20, 14);
            g.fill_ellipse(10.0, 9.0, 9.0, 5.0, hex("#4a5464"));
            g.fill_ellipse(9.0, 7.0, 6.0, 3.5, hex("#606c7e"));
            g.p(4.0, 5.0, hex("#c8d8e8"), 6, 2);
            g.p(12.0, 9.0, hex("#8fc8e8"), 5, 2);
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 10.0, ay: 12.0 },
                r: 0.4,
                torch: false,
                light: None,
            }
        }
        // ================================================================
        // VOLCANIC
        // ================================================================
        PropKind::LavaRock => {
            // black stone with the fire still in the cracks
            let mut g = Canvas::new(22, 18);
            g.fill_ellipse(11.0, 12.0, 10.0, 6.0, hex("#241a1e"));
            g.fill_ellipse(10.0, 10.0, 7.0, 4.5, hex("#3a2a2e"));
            g.fill_ellipse(9.0, 8.0, 4.0, 2.5, hex("#4a3438"));
            let mut rnd = Mulberry32::new(613);
            for _ in 0..5 {
                let x = 5.0 + rnd.next() * 12.0;
                let y = 7.0 + rnd.next() * 8.0;
                let x1 = x + (rnd.next() - 0.5) * 6.0;
                let y1 = y + (rnd.next() - 0.5) * 4.0;
                g.pline(x, y, x1, y1, hex("#e0561f"), 1);
                g.px1(x, y, hex("#ffd27a"));
            }
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 11.0, ay: 16.0 },
                r: 0.42,
                torch: false,
                light: Some((30.0, rgba(255, 120, 40, 0.5))),
            }
        }
        PropKind::MagmaVent => {
            // a hole in the crust with something bright a long way down
            let mut g = Canvas::new(22, 16);
            g.fill_ellipse(11.0, 11.0, 10.0, 5.0, hex("#241a1e"));
            g.fill_ellipse(11.0, 11.0, 8.0, 4.0, hex("#5a2010"));
            g.fill_ellipse(11.0, 11.0, 6.0, 3.0, hex("#c03a10"));
            g.fill_ellipse(11.0, 11.0, 4.0, 2.0, hex("#ff8a2a"));
            g.fill_ellipse(11.0, 11.0, 2.0, 1.0, hex("#ffe0a0"));
            PropDef {
                art: Art { img: g, ax: 11.0, ay: 14.0 },
                r: 0.0,
                torch: true,
                light: Some((60.0, rgba(255, 130, 45, 0.8))),
            }
        }
        PropKind::CharredTree => {
            let mut g = Canvas::new(22, 38);
            let mut rnd = Mulberry32::new(719);
            g.p(10.0, 14.0, hex("#1c1618"), 3, 22);
            g.p(10.0, 14.0, hex("#2c2426"), 1, 22);
            for _ in 0..7 {
                let y = 6.0 + rnd.next() * 16.0;
                let dir = if rnd.next() < 0.5 { -1.0 } else { 1.0 };
                let len = 4.0 + rnd.next() * 6.0;
                g.pline(11.0, y, 11.0 + dir * len, y - 3.0 - rnd.next() * 5.0, hex("#241c1e"), 1);
            }
            g.px1(11.0, 18.0, hex("#e0561f"));
            g.px1(12.0, 26.0, hex("#a03010"));
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 11.0, ay: 36.0 },
                r: 0.3,
                torch: false,
                light: None,
            }
        }
        PropKind::Obsidian => {
            // shards of black glass, catching what light there is
            let mut g = Canvas::new(18, 24);
            let dark = hex("#14101a");
            let mid = hex("#241c30");
            let lite = hex("#4a3a60");
            for (x, h, w) in [(3.0f32, 12.0f32, 4.0f32), (7.0, 20.0, 5.0), (12.0, 14.0, 4.0)] {
                for y in 0..h as i32 {
                    let yy = 22.0 - y as f32;
                    let ww = w * (1.0 - y as f32 / h) + 1.0;
                    g.p(x, yy, mid, ww as i32, 1);
                    g.p(x, yy, lite, 1, 1);
                    g.p(x + ww - 1.0, yy, dark, 1, 1);
                }
            }
            g.px1(8.0, 6.0, hex("#8a6ab0"));
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 9.0, ay: 22.0 },
                r: 0.35,
                torch: false,
                light: None,
            }
        }
        // ================================================================
        // JUNGLE AND SHORE
        // ================================================================
        PropKind::JungleTree => {
            // a broad wet canopy on a buttressed trunk
            let mut g = Canvas::new(34, 52);
            let trunk = hex("#4a3a24");
            for y in 24..50 {
                g.p(15.0, y as f32, trunk, 5, 1);
                g.p(15.0, y as f32, hex("#5f4a2e"), 2, 1);
                g.p(19.0, y as f32, hex("#332615"), 1, 1);
            }
            // buttress roots
            g.pline(15.0, 44.0, 10.0, 50.0, hex("#40311e"), 2);
            g.pline(19.0, 44.0, 24.0, 50.0, hex("#40311e"), 2);
            let leaf = [hex("#2f6a33"), hex("#3f8a45"), hex("#245026")];
            let mut rnd = Mulberry32::new(823);
            for i in 0..16 {
                let a = rnd.next() * TAU;
                let r = 4.0 + rnd.next() * 11.0;
                let x = 17.0 + a.cos() * r;
                let y = 14.0 + a.sin() * r * 0.62;
                g.fill_ellipse(x, y, 5.0 + rnd.next() * 3.0, 3.0 + rnd.next() * 2.0, leaf[i % 3]);
            }
            g.fill_ellipse(14.0, 10.0, 6.0, 3.0, hex("#57a85a"));
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 17.0, ay: 50.0 },
                r: 0.4,
                torch: false,
                light: None,
            }
        }
        PropKind::Fern => {
            let mut g = Canvas::new(24, 18);
            let leaf = [hex("#3f8a45"), hex("#2f6a33"), hex("#57a85a")];
            for i in 0..7 {
                let a = -PI + 0.32 + i as f32 * (PI - 0.64) / 6.0;
                for s in 1..7 {
                    let t = s as f32 / 6.0;
                    let x = 12.0 + a.cos() * t * 10.0;
                    let y = 16.0 + a.sin() * t * 12.0;
                    g.p(x, y, leaf[(i + s) % 3], 2, 1);
                }
            }
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 12.0, ay: 16.0 },
                r: 0.0,
                torch: false,
                light: None,
            }
        }
        PropKind::Reeds => {
            let mut g = Canvas::new(20, 24);
            let mut rnd = Mulberry32::new(929);
            for _ in 0..11 {
                let x = 3.0 + rnd.next() * 14.0;
                let h = 10.0 + rnd.next() * 11.0;
                let lean = (rnd.next() - 0.5) * 5.0;
                let col = if rnd.next() < 0.5 { hex("#5f7a3a") } else { hex("#7a9450") };
                g.pline(x, 22.0, x + lean, 22.0 - h, col, 1);
                if rnd.next() < 0.4 {
                    g.p(x + lean - 0.5, 22.0 - h - 2.0, hex("#8a6a3a"), 2, 3);
                }
            }
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 10.0, ay: 22.0 },
                r: 0.0,
                torch: false,
                light: None,
            }
        }
        PropKind::GlowMushroom => {
            let mut g = Canvas::new(18, 24);
            g.p(8.0, 12.0, hex("#c8bcd8"), 3, 10);
            g.p(8.0, 12.0, hex("#eae0f4"), 1, 10);
            g.fill_ellipse(9.0, 10.0, 8.0, 5.0, hex("#1f6a78"));
            g.fill_ellipse(9.0, 9.0, 7.0, 4.0, hex("#2f9ca8"));
            g.fill_ellipse(8.0, 8.0, 4.0, 2.5, hex("#7affe0"));
            let mut rnd = Mulberry32::new(1031);
            for _ in 0..7 {
                g.px1(3.0 + rnd.next() * 12.0, 6.0 + rnd.next() * 6.0, hex("#d8fff4"));
            }
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 9.0, ay: 22.0 },
                r: 0.0,
                torch: false,
                light: Some((34.0, rgba(90, 230, 210, 0.55))),
            }
        }
        PropKind::GlowFlower => {
            let mut g = Canvas::new(16, 16);
            g.pline(8.0, 14.0, 8.0, 7.0, hex("#3f7a45"), 1);
            for i in 0..6 {
                let a = i as f32 * TAU / 6.0;
                g.p(8.0 + a.cos() * 3.0, 6.0 + a.sin() * 2.4, hex("#c86bff"), 2, 2);
            }
            g.fill_circle(8.0, 6.0, 2.0, hex("#f0d8ff"));
            g.px1(8.0, 6.0, hex("#ffffff"));
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 8.0, ay: 14.0 },
                r: 0.0,
                torch: false,
                light: Some((24.0, rgba(190, 120, 255, 0.45))),
            }
        }
        PropKind::Coral => {
            let mut g = Canvas::new(20, 22);
            let cols = [hex("#c8567a"), hex("#e07a9a"), hex("#8a3a5a")];
            let mut rnd = Mulberry32::new(1123);
            for i in 0..5 {
                let x = 4.0 + i as f32 * 3.0;
                let mut cx = x;
                let mut cy = 20.0;
                let h = 8.0 + rnd.next() * 9.0;
                for s in 0..(h as i32) {
                    cx += (rnd.next() - 0.5) * 1.4;
                    cy -= 1.0;
                    g.p(cx, cy, cols[(i + s as usize) % 3], 2, 1);
                }
                g.fill_circle(cx, cy, 1.5, hex("#ffb0c8"));
            }
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 10.0, ay: 20.0 },
                r: 0.3,
                torch: false,
                light: None,
            }
        }
        // ================================================================
        // SALT, FUNGAL, VAAL
        // ================================================================
        PropKind::SaltCrystal => {
            let mut g = Canvas::new(20, 26);
            let pale = hex("#e8e4d0");
            let mid = hex("#c8c2ac");
            let dark = hex("#9a927c");
            for (x, h, w) in [(3.0f32, 14.0f32, 4.0f32), (8.0, 22.0, 5.0), (14.0, 11.0, 3.0)] {
                for y in 0..h as i32 {
                    let yy = 24.0 - y as f32;
                    let ww = w * (1.0 - y as f32 / h) + 1.0;
                    g.p(x, yy, mid, ww as i32, 1);
                    g.p(x, yy, pale, 1, 1);
                    g.p(x + ww - 1.0, yy, dark, 1, 1);
                }
            }
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 10.0, ay: 24.0 },
                r: 0.32,
                torch: false,
                light: Some((18.0, rgba(230, 226, 210, 0.25))),
            }
        }
        PropKind::FungalCap => {
            // a mushroom you could shelter under, if it were not humming
            let mut g = Canvas::new(32, 40);
            g.p(14.0, 20.0, hex("#b8a8c8"), 5, 18);
            g.p(14.0, 20.0, hex("#d8c8e8"), 2, 18);
            g.p(18.0, 20.0, hex("#8a7a9a"), 1, 18);
            g.fill_ellipse(16.0, 16.0, 15.0, 9.0, hex("#4a2a6a"));
            g.fill_ellipse(16.0, 14.0, 14.0, 8.0, hex("#6a3a9a"));
            g.fill_ellipse(14.0, 11.0, 8.0, 4.0, hex("#9a5ac8"));
            let mut rnd = Mulberry32::new(1229);
            for _ in 0..12 {
                let a = rnd.next() * TAU;
                let r = rnd.next() * 12.0;
                g.p(16.0 + a.cos() * r, 13.0 + a.sin() * r * 0.55, hex("#e0b0ff"), 2, 1);
            }
            // gills under the cap
            for i in 0..9 {
                let x = 3.0 + i as f32 * 3.2;
                g.px1(x, 21.0, hex("#3a1a52"));
            }
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 16.0, ay: 38.0 },
                r: 0.42,
                torch: false,
                light: Some((46.0, rgba(190, 110, 255, 0.55))),
            }
        }
        PropKind::Obelisk => {
            // vaal work: a black monolith that has not stopped humming
            let mut g = Canvas::new(18, 48);
            for y in 4..46 {
                let t = (y - 4) as f32 / 42.0;
                let hw = 3.0 + t * 2.0;
                g.p(9.0 - hw, y as f32, hex("#2a2038"), (hw * 2.0) as i32, 1);
                g.p(9.0 - hw, y as f32, hex("#3d3050"), 1, 1);
                g.p(9.0 + hw - 1.0, y as f32, hex("#180f24"), 1, 1);
            }
            g.p(6.0, 2.0, hex("#2a2038"), 6, 3);
            let mut rnd = Mulberry32::new(1327);
            for _ in 0..9 {
                let y = 8.0 + rnd.next() * 32.0;
                g.p(7.0, y, hex("#c86bff"), 4, 1);
            }
            g.outline(OUTLINE_COL);
            PropDef {
                art: Art { img: g, ax: 9.0, ay: 46.0 },
                r: 0.35,
                torch: false,
                light: Some((40.0, rgba(180, 100, 255, 0.5))),
            }
        }
        PropKind::Bridge => {
            // planks and two rails, laid flat along the tile diamond
            let mut g = Canvas::new(40, 24);
            let plank = hex("#5f4a2e");
            let plank_l = hex("#7a6040");
            let plank_d = hex("#3d2f1c");
            for i in 0..11 {
                let t = i as f32 / 10.0;
                let x = 2.0 + t * 34.0;
                let y = 4.0 + t * 15.0;
                g.p(x, y, if i % 2 == 0 { plank } else { plank_l }, 5, 4);
                g.p(x, y + 3.0, plank_d, 5, 1);
            }
            g.pline(3.0, 3.0, 35.0, 19.0, hex("#4a3824"), 1);
            g.pline(6.0, 9.0, 38.0, 25.0, hex("#4a3824"), 1);
            PropDef {
                art: Art { img: g, ax: 20.0, ay: 12.0 },
                r: 0.0,
                torch: false,
                light: None,
            }
        }
    }
}

// ============================================================================
// SKILL ICONS (12x12)
// ============================================================================

// --- skill gem icons ---------------------------------------------------------
// Each is a 12x12 sigil drawn from a handful of primitives. Auras share a
// visual language — an emblem inside a broken ring — so the passive half of the
// library reads as one family at a glance.

/// the ring of an aura icon: dots on a circle, in the aura's own colour
fn aura_ring(g: &mut Canvas, col: Rgba) {
    let mut a = 0.0f32;
    while a < TAU {
        g.px1(6.0 + a.cos() * 5.2, 6.0 + a.sin() * 5.2, col);
        a += TAU / 10.0;
    }
}

fn drop_shape(g: &mut Canvas, cx: f32, cy: f32, col: Rgba, lite: Rgba) {
    g.fill_circle(cx, cy + 1.0, 2.5, col);
    g.p(cx - 1.0, cy - 3.0, col, 2, 3);
    g.px1(cx, cy - 3.0, lite);
    g.px1(cx - 1.0, cy + 1.0, lite);
}

pub fn bake_icon(id: &str) -> Canvas {
    let mut g = Canvas::new(12, 12);
    match id {
        // ---- the original nine ---------------------------------------------
        "strike" => {
            g.pline(2.0, 9.0, 9.0, 2.0, hex("#c8d2dd"), 1);
            g.p(8.0, 1.0, hex("#f0f6ff"), 2, 2);
            g.pline(2.0, 6.0, 4.0, 8.0, hex("#a07a40"), 2);
        }
        "fireball" => {
            g.fill_circle(7.0, 5.0, 3.0, hex("#e0561f"));
            g.fill_circle(7.0, 5.0, 2.0, hex("#ff9a3c"));
            g.p(6.0, 4.0, hex("#ffd27a"), 2, 1);
            g.p(2.0, 8.0, hex("#e0561f"), 2, 1);
            g.p(3.0, 9.0, hex("#7a2a1a"), 2, 1);
        }
        "frostbolt" => {
            g.pline(2.0, 9.0, 9.0, 3.0, hex("#5ac8f0"), 2);
            g.p(8.0, 2.0, hex("#eafcff"), 3, 2);
            g.px1(4.0, 5.0, hex("#9be8ff"));
            g.px1(6.0, 8.0, hex("#9be8ff"));
        }
        "icenova" => {
            let mut a = 0.0f32;
            while a < TAU {
                g.px1(6.0 + a.cos() * 4.0, 6.0 + a.sin() * 2.6, hex("#9be8ff"));
                a += 0.35;
            }
            g.p(5.0, 5.0, hex("#eafcff"), 2, 2);
            g.p(6.0, 2.0, hex("#5ac8f0"), 1, 2);
            g.p(6.0, 8.0, hex("#5ac8f0"), 1, 2);
        }
        "arc" => {
            g.pline(3.0, 1.0, 6.0, 5.0, hex("#ffe66a"), 1);
            g.pline(6.0, 5.0, 4.0, 7.0, hex("#ffe66a"), 1);
            g.pline(4.0, 7.0, 9.0, 11.0, hex("#ffe66a"), 1);
            g.p(5.0, 4.0, hex("#fff7d0"), 2, 2);
        }
        "groundslam" => {
            g.p(4.0, 1.0, hex("#8a806c"), 4, 4);
            g.p(5.0, 5.0, hex("#5a5248"), 2, 3);
            g.pline(2.0, 9.0, 4.0, 8.0, hex("#e0561f"), 1);
            g.pline(7.0, 8.0, 10.0, 10.0, hex("#e0561f"), 1);
            g.p(5.0, 9.0, hex("#ffd27a"), 2, 1);
        }
        "knives" => {
            g.pline(2.0, 10.0, 5.0, 2.0, hex("#b8e8c8"), 1);
            g.pline(6.0, 10.0, 6.0, 2.0, hex("#b8e8c8"), 1);
            g.pline(10.0, 10.0, 7.0, 2.0, hex("#b8e8c8"), 1);
            g.p(5.0, 1.0, hex("#e8fff0"), 3, 1);
        }
        "firestorm" => {
            g.p(2.0, 2.0, hex("#ff9a3c"), 2, 3);
            g.p(6.0, 1.0, hex("#ff9a3c"), 2, 4);
            g.p(9.0, 3.0, hex("#ff9a3c"), 2, 3);
            g.p(2.0, 9.0, hex("#e0561f"), 8, 2);
            g.p(3.0, 8.0, hex("#ffd27a"), 2, 1);
        }
        "bladevortex" => {
            let mut a = 0.0f32;
            while a < TAU {
                g.pline(
                    6.0 + a.cos() * 2.0,
                    6.0 + a.sin() * 2.0,
                    6.0 + (a + 0.9).cos() * 4.5,
                    6.0 + (a + 0.9).sin() * 4.5,
                    hex("#b8e8c8"),
                    1,
                );
                a += TAU / 3.0;
            }
            g.p(5.0, 5.0, hex("#7ddb5a"), 2, 2);
        }

        // ---- attacks ---------------------------------------------------------
        "cleave" => {
            // two crossing sweeps
            let mut a = -0.9f32;
            while a < 0.9 {
                g.px1(3.0 + a.cos() * 7.0, 6.0 + a.sin() * 7.0, hex("#d8a06a"));
                g.px1(3.0 + a.cos() * 5.5, 6.0 + a.sin() * 5.5, hex("#f0d8b8"));
                a += 0.16;
            }
            g.p(1.0, 5.0, hex("#8a6a3a"), 2, 2);
        }
        "doublestrike" => {
            g.pline(2.0, 10.0, 7.0, 2.0, hex("#e0c8a0"), 1);
            g.pline(5.0, 10.0, 10.0, 2.0, hex("#e0c8a0"), 1);
            g.p(6.0, 1.0, hex("#fff0d8"), 2, 1);
            g.p(9.0, 1.0, hex("#fff0d8"), 2, 1);
        }
        "moltenstrike" => {
            g.pline(1.0, 9.0, 6.0, 3.0, hex("#c8c8c8"), 1);
            g.p(5.0, 2.0, hex("#f0f6ff"), 2, 2);
            g.fill_circle(9.0, 8.0, 2.0, hex("#e0561f"));
            g.fill_circle(9.0, 8.0, 1.0, hex("#ffd27a"));
            g.px1(8.0, 4.0, hex("#ff9a3c"));
            g.px1(11.0, 5.0, hex("#ff9a3c"));
        }
        "lightningstrike" => {
            g.pline(1.0, 9.0, 6.0, 4.0, hex("#c8d2dd"), 1);
            g.p(5.0, 3.0, hex("#f0f6ff"), 2, 2);
            g.pline(8.0, 1.0, 9.0, 5.0, hex("#ffe66a"), 1);
            g.pline(9.0, 5.0, 7.0, 6.0, hex("#ffe66a"), 1);
            g.pline(7.0, 6.0, 10.0, 10.0, hex("#ffe66a"), 1);
        }
        "glacialhammer" => {
            g.p(2.0, 1.0, hex("#5a8aa0"), 8, 4);
            g.p(3.0, 2.0, hex("#8ae8ff"), 6, 2);
            g.p(4.0, 2.0, hex("#eafcff"), 2, 1);
            g.p(5.0, 5.0, hex("#4a5a68"), 2, 6);
            g.pline(1.0, 11.0, 3.0, 9.0, hex("#9be8ff"), 1);
            g.pline(10.0, 11.0, 8.0, 9.0, hex("#9be8ff"), 1);
        }
        "infernalblow" => {
            g.p(2.0, 0.0, hex("#6a6050"), 8, 3);
            g.p(3.0, 1.0, hex("#a89880"), 6, 1);
            g.p(5.0, 3.0, hex("#4a4438"), 2, 3);
            g.fill_circle(6.0, 9.0, 3.0, hex("#e0561f"));
            g.fill_circle(6.0, 9.0, 2.0, hex("#ff9a3c"));
            g.px1(6.0, 8.0, hex("#fff7d0"));
            g.px1(1.0, 8.0, hex("#e0561f"));
            g.px1(10.0, 8.0, hex("#e0561f"));
        }
        "cyclone" => {
            let mut a = 0.0f32;
            while a < TAU * 1.6 {
                let r = 1.2 + a * 0.9;
                g.px1(6.0 + a.cos() * r, 6.0 + a.sin() * r * 0.85, hex("#c8b8a0"));
                a += 0.28;
            }
            g.p(5.0, 5.0, hex("#f0e8d8"), 2, 2);
        }
        "flickerstrike" => {
            g.alpha = 0.45;
            g.pline(1.0, 9.0, 5.0, 4.0, hex("#b06bff"), 1);
            g.alpha = 1.0;
            g.pline(6.0, 10.0, 10.0, 2.0, hex("#e0c8ff"), 1);
            g.p(9.0, 1.0, hex("#ffffff"), 2, 1);
            g.px1(3.0, 3.0, hex("#b06bff"));
            g.px1(2.0, 6.0, hex("#b06bff"));
        }
        "splitarrow" => {
            g.pline(1.0, 6.0, 9.0, 2.0, hex("#a8d86a"), 1);
            g.pline(1.0, 6.0, 10.0, 6.0, hex("#a8d86a"), 1);
            g.pline(1.0, 6.0, 9.0, 10.0, hex("#a8d86a"), 1);
            g.px1(9.0, 2.0, hex("#e8ffd0"));
            g.px1(10.0, 6.0, hex("#e8ffd0"));
            g.px1(9.0, 10.0, hex("#e8ffd0"));
        }
        "rainofarrows" => {
            for i in 0..4 {
                let x = 1.0 + i as f32 * 3.0;
                g.pline(x, 0.0, x + 1.0, 6.0, hex("#8ac86a"), 1);
                g.px1(x + 1.0, 6.0, hex("#e8ffd0"));
            }
            let mut a = 0.0f32;
            while a < TAU {
                g.px1(6.0 + a.cos() * 4.5, 9.5 + a.sin() * 1.8, hex("#4a7a3a"));
                a += 0.5;
            }
        }

        // ---- slams -------------------------------------------------------------
        "sunder" => {
            // a fracture running away from the impact, widening
            g.p(1.0, 4.0, hex("#8a806c"), 2, 2);
            g.pline(3.0, 5.0, 6.0, 6.0, hex("#e8a86a"), 1);
            g.pline(6.0, 6.0, 10.0, 4.0, hex("#e8a86a"), 1);
            g.p(4.0, 8.0, hex("#5a5248"), 2, 2);
            g.p(8.0, 7.0, hex("#5a5248"), 3, 3);
            g.px1(9.0, 3.0, hex("#ffd27a"));
        }
        "earthshatter" => {
            // spikes out of the ground
            for (i, h) in [3.0f32, 6.0, 4.0, 7.0].iter().enumerate() {
                let x = 1.0 + i as f32 * 3.0;
                g.pline(x, 10.0, x + 1.0, 10.0 - h, hex("#c89a5a"), 1);
                g.px1(x + 1.0, 10.0 - h, hex("#e8d0a0"));
            }
            g.p(0.0, 10.0, hex("#5a5248"), 12, 2);
        }
        "tectonicslam" => {
            let mut a = -1.1f32;
            while a < 1.1 {
                g.px1(2.0 + a.cos() * 8.0, 6.0 + a.sin() * 8.0, hex("#ff9a4a"));
                g.px1(2.0 + a.cos() * 5.0, 6.0 + a.sin() * 5.0, hex("#e0561f"));
                a += 0.28;
            }
            g.p(1.0, 5.0, hex("#8a806c"), 2, 2);
            g.px1(7.0, 6.0, hex("#ffd27a"));
        }
        "icecrash" => {
            for r in [5.0f32, 3.4, 1.8] {
                let mut a = 0.0f32;
                while a < TAU {
                    g.px1(6.0 + a.cos() * r, 7.0 + a.sin() * r * 0.55, hex("#7ad8ff"));
                    a += 0.45;
                }
            }
            g.p(5.0, 0.0, hex("#eafcff"), 2, 4);
        }
        "leapslam" => {
            // an arc coming down into an impact
            let mut t = 0.0f32;
            while t <= 1.0 {
                let x = 1.0 + t * 8.0;
                let y = 8.0 - (t * PI).sin() * 6.0;
                g.px1(x, y, hex("#d86a3c"));
                t += 0.12;
            }
            g.p(7.0, 8.0, hex("#8a806c"), 4, 3);
            g.px1(6.0, 10.0, hex("#ffd27a"));
            g.px1(11.0, 10.0, hex("#ffd27a"));
        }

        // ---- cold ----------------------------------------------------------------
        "freezingpulse" => {
            let mut a = -0.85f32;
            while a < 0.85 {
                g.px1(0.0 + a.cos() * 10.0, 6.0 + a.sin() * 10.0, hex("#a0e8ff"));
                g.px1(0.0 + a.cos() * 7.0, 6.0 + a.sin() * 7.0, hex("#5ac8f0"));
                g.px1(0.0 + a.cos() * 4.0, 6.0 + a.sin() * 4.0, hex("#eafcff"));
                a += 0.17;
            }
            g.p(0.0, 5.0, hex("#eafcff"), 2, 2);
        }
        "frostbomb" => {
            g.fill_circle(6.0, 6.0, 4.0, hex("#3a6a8a"));
            g.fill_circle(6.0, 6.0, 3.0, hex("#6ac8e8"));
            g.p(5.0, 4.0, hex("#eafcff"), 2, 2);
            g.px1(1.0, 1.0, hex("#9be8ff"));
            g.px1(10.0, 1.0, hex("#9be8ff"));
            g.px1(1.0, 10.0, hex("#9be8ff"));
            g.px1(10.0, 10.0, hex("#9be8ff"));
        }
        "vortex" => {
            let mut a = 0.0f32;
            while a < TAU * 1.5 {
                let r = 5.0 - a * 0.5;
                if r > 0.5 {
                    g.px1(6.0 + a.cos() * r, 6.0 + a.sin() * r, hex("#5ab8ff"));
                }
                a += 0.3;
            }
            g.p(5.0, 5.0, hex("#eafcff"), 2, 2);
        }

        // ---- lightning ------------------------------------------------------------
        "spark" => {
            for (i, sy) in [1.0f32, 5.0, 9.0].iter().enumerate() {
                let o = i as f32;
                g.pline(1.0, *sy + 1.0, 4.0 + o, *sy, hex("#fff06a"), 1);
                g.pline(4.0 + o, *sy, 7.0 + o, *sy + 2.0, hex("#fff06a"), 1);
                g.px1(7.0 + o, *sy + 2.0, hex("#ffffff"));
            }
        }
        "balllightning" => {
            g.fill_circle(6.0, 6.0, 4.0, hex("#8a7a1a"));
            g.fill_circle(6.0, 6.0, 3.0, hex("#e8e66a"));
            g.fill_circle(6.0, 6.0, 1.0, hex("#fff7d0"));
            let mut a = 0.0f32;
            while a < TAU {
                g.px1(6.0 + a.cos() * 5.4, 6.0 + a.sin() * 5.4, hex("#ffffff"));
                a += TAU / 6.0;
            }
        }
        "stormcall" => {
            g.pline(6.0, 0.0, 5.0, 4.0, hex("#ffd24a"), 1);
            g.pline(5.0, 4.0, 8.0, 4.0, hex("#ffd24a"), 1);
            g.pline(8.0, 4.0, 5.0, 8.0, hex("#ffd24a"), 1);
            g.p(5.0, 3.0, hex("#fff7d0"), 2, 2);
            let mut a = 0.0f32;
            while a < TAU {
                g.px1(6.0 + a.cos() * 5.0, 10.0 + a.sin() * 1.6, hex("#8a7a2a"));
                a += 0.5;
            }
        }
        "discharge" => {
            for (i, col) in [hex("#ff6a3c"), hex("#8ae8ff"), hex("#ffe66a")]
                .into_iter()
                .enumerate()
            {
                let r = 5.0 - i as f32 * 1.6;
                let mut a = i as f32 * 0.4;
                while a < TAU + i as f32 * 0.4 {
                    g.px1(6.0 + a.cos() * r, 6.0 + a.sin() * r, col);
                    a += 0.5;
                }
            }
            g.p(5.0, 5.0, hex("#ffffff"), 2, 2);
        }
        "bladefall" => {
            for (i, x) in [1.0f32, 4.0, 7.0, 10.0].iter().enumerate() {
                let top = 0.0 + (i % 2) as f32 * 2.0;
                g.pline(*x, top, *x, top + 6.0, hex("#a0e08a"), 1);
                g.px1(*x, top + 6.0, hex("#e8ffd0"));
            }
            g.p(0.0, 10.0, hex("#4a6a3a"), 12, 1);
        }

        // ---- auras -----------------------------------------------------------------
        "heraldofash" => {
            aura_ring(&mut g, hex("#ff7a3c"));
            g.p(4.0, 3.0, hex("#e0561f"), 4, 5);
            g.p(5.0, 2.0, hex("#ff9a3c"), 2, 2);
            g.px1(6.0, 4.0, hex("#ffd27a"));
        }
        "heraldofice" => {
            aura_ring(&mut g, hex("#8ae8ff"));
            g.pline(6.0, 2.0, 6.0, 10.0, hex("#5ac8f0"), 1);
            g.pline(3.0, 4.0, 9.0, 8.0, hex("#5ac8f0"), 1);
            g.pline(3.0, 8.0, 9.0, 4.0, hex("#5ac8f0"), 1);
            g.p(5.0, 5.0, hex("#eafcff"), 2, 2);
        }
        "heraldofthunder" => {
            aura_ring(&mut g, hex("#ffe66a"));
            g.pline(7.0, 2.0, 5.0, 6.0, hex("#ffe66a"), 1);
            g.pline(5.0, 6.0, 7.0, 6.0, hex("#ffe66a"), 1);
            g.pline(7.0, 6.0, 4.0, 10.0, hex("#ffe66a"), 1);
            g.px1(6.0, 5.0, hex("#ffffff"));
        }
        "hatred" => {
            aura_ring(&mut g, hex("#6ad8ff"));
            drop_shape(&mut g, 6.0, 6.0, hex("#3a8ab8"), hex("#eafcff"));
        }
        "anger" => {
            aura_ring(&mut g, hex("#ff6a3c"));
            drop_shape(&mut g, 6.0, 6.0, hex("#e0561f"), hex("#ffd27a"));
        }
        "wrath" => {
            aura_ring(&mut g, hex("#ffe66a"));
            drop_shape(&mut g, 6.0, 6.0, hex("#c8b03c"), hex("#fff7d0"));
        }
        "determination" => {
            aura_ring(&mut g, hex("#c8c0a8"));
            // a shield
            g.p(4.0, 2.0, hex("#8a929e"), 5, 5);
            g.p(5.0, 7.0, hex("#8a929e"), 3, 1);
            g.px1(6.0, 8.0, hex("#8a929e"));
            g.p(5.0, 3.0, hex("#c8d2dd"), 1, 4);
        }
        "grace" => {
            aura_ring(&mut g, hex("#6ada78"));
            // a feather
            g.pline(4.0, 9.0, 8.0, 3.0, hex("#4a8a50"), 1);
            g.pline(5.0, 7.0, 8.0, 6.0, hex("#8adc98"), 1);
            g.pline(6.0, 5.0, 9.0, 4.0, hex("#8adc98"), 1);
        }
        "discipline" => {
            aura_ring(&mut g, hex("#6aa8ff"));
            g.stroke_ellipse(6.0, 6.0, 3.5, 3.5, 1.0, hex("#6aa8ff"));
            g.stroke_ellipse(6.0, 6.0, 2.0, 2.0, 1.0, hex("#c8e0ff"));
            g.px1(6.0, 6.0, hex("#ffffff"));
        }
        "haste" => {
            aura_ring(&mut g, hex("#a0e8c8"));
            g.pline(2.0, 4.0, 8.0, 4.0, hex("#a0e8c8"), 1);
            g.pline(3.0, 6.0, 9.0, 6.0, hex("#d0f8e8"), 1);
            g.pline(2.0, 8.0, 8.0, 8.0, hex("#a0e8c8"), 1);
        }
        "clarity" => {
            aura_ring(&mut g, hex("#8ac8ff"));
            drop_shape(&mut g, 6.0, 6.0, hex("#3a6ac8"), hex("#c8e0ff"));
        }
        "vitality" => {
            aura_ring(&mut g, hex("#e05a5a"));
            drop_shape(&mut g, 6.0, 6.0, hex("#a02828"), hex("#ff9a9a"));
        }
        "precision" => {
            aura_ring(&mut g, hex("#e8e0c8"));
            g.stroke_ellipse(6.0, 6.0, 3.0, 3.0, 1.0, hex("#e8e0c8"));
            g.pline(6.0, 1.0, 6.0, 3.0, hex("#e8e0c8"), 1);
            g.pline(6.0, 9.0, 6.0, 11.0, hex("#e8e0c8"), 1);
            g.pline(1.0, 6.0, 3.0, 6.0, hex("#e8e0c8"), 1);
            g.pline(9.0, 6.0, 11.0, 6.0, hex("#e8e0c8"), 1);
            g.px1(6.0, 6.0, hex("#ffffff"));
        }
        "malevolence" => {
            aura_ring(&mut g, hex("#c86bff"));
            g.fill_circle(6.0, 6.0, 3.0, hex("#5a2a7a"));
            g.fill_circle(6.0, 6.0, 2.0, hex("#c86bff"));
            g.px1(5.0, 5.0, hex("#f0d8ff"));
            g.px1(7.0, 7.0, hex("#f0d8ff"));
        }
        "purityofelements" => {
            aura_ring(&mut g, hex("#c8b98a"));
            g.p(4.0, 3.0, hex("#e0561f"), 2, 2);
            g.p(6.0, 3.0, hex("#5ac8f0"), 2, 2);
            g.p(5.0, 6.0, hex("#ffe66a"), 2, 2);
            g.px1(5.0, 9.0, hex("#c8b98a"));
            g.px1(6.0, 9.0, hex("#c8b98a"));
        }
        "zealotry" => {
            aura_ring(&mut g, hex("#e8d8ff"));
            g.pline(6.0, 1.0, 6.0, 10.0, hex("#e8d8ff"), 1);
            g.pline(3.0, 4.0, 9.0, 4.0, hex("#e8d8ff"), 1);
            g.px1(6.0, 2.0, hex("#ffffff"));
        }
        "righteousfire" => {
            aura_ring(&mut g, hex("#ff9a2a"));
            g.p(4.0, 4.0, hex("#e0561f"), 4, 5);
            g.p(5.0, 2.0, hex("#ff9a3c"), 2, 3);
            g.p(5.0, 6.0, hex("#ffd27a"), 2, 2);
            g.px1(6.0, 3.0, hex("#fff7d0"));
        }
        _ => {}
    }
    g
}


// ---------------------------------------------------------------------------
// CRITTERS — the things that are not people
//
// The humanoid baker above draws exiles and the risen dead. Nothing in a desert
// or a jungle has that shape, so this draws the other kind: a body slung along
// the direction it is facing, legs coming off it in pairs, and whatever else it
// carries — a tail with a sting in it, pincers, a hood, a shell, or nothing at
// all because it is floating.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct CritterDef {
    pub body: Rgba,
    pub body_d: Rgba,
    pub body_l: Rgba,
    pub limb: Rgba,
    pub eye: Rgba,
    /// half-length along the facing, and half-width across it
    pub len: f32,
    pub wid: f32,
    /// how far off the ground the body rides
    pub hgt: f32,
    /// pairs of legs, and how far they reach
    pub legs: usize,
    pub leg_len: f32,
    /// segments of tail behind it; 0 for none
    pub tail: usize,
    pub stinger: Option<Rgba>,
    pub pincers: bool,
    /// a serpent's flared hood
    pub hood: bool,
    /// a beetle's split carapace
    pub shell: bool,
    /// hovers instead of walking, and bobs while it does
    pub float: bool,
    pub glow: Option<Rgba>,
}

impl Default for CritterDef {
    fn default() -> Self {
        CritterDef {
            body: hex("#8a6a3a"),
            body_d: hex("#5a4020"),
            body_l: hex("#b89060"),
            limb: hex("#6a4c28"),
            eye: hex("#ffd24a"),
            len: 7.0,
            wid: 4.0,
            hgt: 4.0,
            legs: 3,
            leg_len: 6.0,
            tail: 0,
            stinger: None,
            pincers: false,
            hood: false,
            shell: false,
            float: false,
            glow: None,
        }
    }
}

pub fn critter_def(kind: ActorKind) -> CritterDef {
    match kind {
        ActorKind::Scorpion => CritterDef {
            body: hex("#9a6a2a"),
            body_d: hex("#5f3f14"),
            body_l: hex("#c99a48"),
            limb: hex("#7a5220"),
            eye: hex("#2a1408"),
            len: 6.5,
            wid: 4.5,
            hgt: 3.0,
            legs: 4,
            leg_len: 7.0,
            tail: 5,
            stinger: Some(hex("#e8c060")),
            pincers: true,
            ..Default::default()
        },
        ActorKind::Serpent => CritterDef {
            body: hex("#5a7a3a"),
            body_d: hex("#334a20"),
            body_l: hex("#8aae5a"),
            limb: hex("#334a20"),
            eye: hex("#ffd24a"),
            len: 9.0,
            wid: 3.0,
            hgt: 3.5,
            legs: 0,
            leg_len: 0.0,
            tail: 6,
            stinger: None,
            hood: true,
            ..Default::default()
        },
        ActorKind::Beetle => CritterDef {
            body: hex("#3a4a5a"),
            body_d: hex("#1f2a36"),
            body_l: hex("#5e7488"),
            limb: hex("#26313d"),
            eye: hex("#e05a3a"),
            len: 7.0,
            wid: 6.0,
            hgt: 3.5,
            legs: 3,
            leg_len: 6.0,
            shell: true,
            pincers: true,
            ..Default::default()
        },
        ActorKind::FrostWisp => CritterDef {
            body: hex("#8fc8e8"),
            body_d: hex("#4a86ac"),
            body_l: hex("#e0f4ff"),
            limb: hex("#6aa8cc"),
            eye: hex("#ffffff"),
            len: 5.0,
            wid: 5.0,
            hgt: 12.0,
            legs: 0,
            leg_len: 0.0,
            tail: 4,
            float: true,
            glow: Some(hex("#bfe6ff")),
            ..Default::default()
        },
        ActorKind::MagmaHound => CritterDef {
            body: hex("#3a2226"),
            body_d: hex("#1c1214"),
            body_l: hex("#6a3830"),
            limb: hex("#241a1c"),
            eye: hex("#ffb04a"),
            len: 8.0,
            wid: 4.5,
            hgt: 5.5,
            legs: 2,
            leg_len: 7.5,
            tail: 3,
            glow: Some(hex("#e0561f")),
            ..Default::default()
        },
        _ => CritterDef::default(),
    }
}

/// One frame of a critter, facing `(fx, fy)` in screen space.
fn draw_critter_frame(
    g: &mut Canvas,
    ax: f32,
    ay: f32,
    fx: f32,
    fy: f32,
    d: &CritterDef,
    anim: AnimId,
    t: f32,
    f: usize,
) {
    let (px, py) = (-fy, fx); // across the body
    let ph = t * TAU;
    // what the animation does to the whole animal
    let (lunge, rear, bob, legswing) = match anim {
        AnimId::Run => (0.0, 0.0, (ph * 2.0).sin().abs() * 1.2, ph),
        AnimId::Attack => {
            let l = [-1.5, -2.5, 4.0, 3.0, 0.5][f.min(4)];
            (l, [0.0, 0.6, -0.4, 0.0, 0.0][f.min(4)], 0.0, 0.0)
        }
        AnimId::Cast => (0.0, [0.4, 0.9, 1.4, 1.0, 0.3][f.min(4)], 0.0, 0.0),
        _ => (0.0, 0.0, ph.sin() * 0.6, 0.0),
    };
    let float_bob = if d.float { (ph).sin() * 2.2 } else { 0.0 };
    let cx = ax + fx * lunge;
    let cy = ay - d.hgt - bob - float_bob - rear * 2.0 + fy * lunge * 0.5;

    // --- tail, behind and rising ---
    if d.tail > 0 {
        let curl = match anim {
            AnimId::Attack => [0.5, 0.9, 1.6, 1.2, 0.6][f.min(4)],
            AnimId::Cast => 1.0 + rear * 0.4,
            _ => 0.55 + (ph).sin() * 0.12,
        };
        let mut tx = cx - fx * d.len * 0.8;
        let mut ty = cy - fy * d.len * 0.4;
        for i in 0..d.tail {
            let k = (i + 1) as f32 / d.tail as f32;
            tx -= fx * 2.1;
            ty -= fy * 1.05;
            let rise = if d.float {
                k * 4.0 + (ph + k * 3.0).sin() * 1.5
            } else {
                k * k * 11.0 * curl
            };
            let r = (d.wid * 0.75) * (1.0 - k * 0.65) + 0.6;
            g.fill_ellipse(tx, ty - rise, r, r * 0.85, d.body);
            g.fill_ellipse(tx - 0.5, ty - rise - 0.5, r * 0.6, r * 0.5, d.body_l);
            if i == d.tail - 1 {
                if let Some(st) = d.stinger {
                    // the barb, hooked over the back
                    g.fill_ellipse(tx, ty - rise - 2.0, 1.6, 2.2, st);
                    g.px1(tx, ty - rise - 4.0, hex("#ffffff"));
                }
            }
        }
    }

    // --- legs ---
    if d.legs > 0 {
        for i in 0..d.legs {
            let along = (i as f32 / (d.legs.max(1) - 1).max(1) as f32 - 0.5) * d.len * 1.5;
            for side in [-1.0f32, 1.0] {
                let sw = (legswing + i as f32 * 0.9 + if side > 0.0 { PI } else { 0.0 }).sin();
                let hipx = cx + fx * along + px * side * d.wid * 0.7;
                let hipy = cy + fy * along * 0.5 + py * side * d.wid * 0.7;
                let kneex = hipx + px * side * d.leg_len * 0.55 + fx * sw * 1.6;
                let kneey = hipy + py * side * d.leg_len * 0.55 - 2.0;
                let footx = kneex + px * side * d.leg_len * 0.45 + fx * sw * 2.0;
                let footy = ay + d.hgt * 0.15 + py * side * d.leg_len * 0.25;
                g.pline(hipx, hipy, kneex, kneey, d.limb, 1);
                g.pline(kneex, kneey, footx, footy, d.limb, 1);
            }
        }
    }

    // --- the hood of a serpent, flared behind the head ---
    if d.hood {
        let hx = cx + fx * d.len * 0.55;
        let hy = cy + fy * d.len * 0.28;
        let flare = 1.0 + rear * 0.5;
        g.fill_ellipse(hx, hy, d.wid * 2.1 * flare, d.wid * 1.35 * flare, d.body_d);
        g.fill_ellipse(hx, hy, d.wid * 1.6 * flare, d.wid * 1.0 * flare, d.body);
        g.fill_ellipse(hx - fx, hy - fy - 1.0, d.wid * 0.7, d.wid * 0.45, d.body_l);
    }

    // --- the body, drawn as a spine of shrinking discs ---
    let segs = 5;
    for i in 0..=segs {
        let k = i as f32 / segs as f32;
        let along = (k - 0.35) * d.len * 2.0;
        let bx = cx + fx * along;
        let by = cy + fy * along * 0.5;
        let taper = 1.0 - (k - 0.4).abs() * 0.9;
        let r = d.wid * taper.max(0.35);
        g.fill_ellipse(bx, by, r, r * 0.78, d.body_d);
        g.fill_ellipse(bx, by - 0.6, r * 0.85, r * 0.6, d.body);
        g.fill_ellipse(bx - 0.6, by - 1.2, r * 0.5, r * 0.32, d.body_l);
    }
    if d.shell {
        // the seam down a beetle's back, and the sheen either side of it
        let sx = cx + fx * 1.0;
        let sy = cy + fy * 0.5 - 1.6;
        g.fill_ellipse(sx, sy, d.wid * 0.95, d.wid * 0.7, d.body_l);
        g.pline(
            sx - fx * d.len * 0.7,
            sy - fy * d.len * 0.35,
            sx + fx * d.len * 0.7,
            sy + fy * d.len * 0.35,
            d.body_d,
            1,
        );
    }

    // --- the head ---
    let hx = cx + fx * d.len * 1.0;
    let hy = cy + fy * d.len * 0.5;
    g.fill_ellipse(hx, hy, d.wid * 0.78, d.wid * 0.62, d.body);
    g.fill_ellipse(hx - 0.4, hy - 0.7, d.wid * 0.45, d.wid * 0.32, d.body_l);
    for side in [-1.0f32, 1.0] {
        g.px1(
            hx + fx * 0.8 + px * side * d.wid * 0.35,
            hy + fy * 0.4 + py * side * d.wid * 0.35 - 0.5,
            d.eye,
        );
    }

    // --- pincers, out in front ---
    if d.pincers {
        let snap = match anim {
            AnimId::Attack => [0.3, 0.1, 1.0, 0.7, 0.3][f.min(4)],
            _ => 0.35 + (ph).sin() * 0.12,
        };
        for side in [-1.0f32, 1.0] {
            let ex = cx + fx * d.len * 1.1 + px * side * d.wid * 0.9;
            let ey = cy + fy * d.len * 0.55 + py * side * d.wid * 0.9;
            let tipx = ex + fx * 4.5 + px * side * 2.0 * (1.0 - snap);
            let tipy = ey + fy * 2.2 + py * side * 2.0 * (1.0 - snap);
            g.pline(cx + fx * 2.0, cy + fy * 1.0, ex, ey, d.limb, 2);
            g.fill_ellipse(tipx, tipy, 2.2, 1.6, d.body);
            g.fill_ellipse(tipx, tipy, 1.3, 0.9, d.body_l);
            g.pline(tipx, tipy - 1.0, tipx + fx * 2.2, tipy + fy * 1.1 - 1.2, d.body_d, 1);
            g.pline(tipx, tipy + 1.0, tipx + fx * 2.2, tipy + fy * 1.1 + 0.8, d.body_d, 1);
        }
    }

    // --- whatever is burning inside it ---
    if let Some(glow) = d.glow {
        let n = if d.float { 5 } else { 4 };
        for i in 0..n {
            let k = i as f32 / n as f32;
            let a = ph + k * TAU;
            let gx = cx + a.cos() * d.wid * 0.9;
            let gy = cy + a.sin() * d.wid * 0.5 - 1.0;
            g.px1(gx, gy, glow);
        }
        if d.float {
            g.fill_ellipse(cx, cy, d.wid * 0.5, d.wid * 0.4, glow);
        }
    }
}

pub fn bake_critter(kind: ActorKind) -> Sheet {
    let d = critter_def(kind);
    let (fw, fh, axr, ayr) = (46, 42, 23.0f32, 34.0f32);
    let max_frames = MONSTER_ANIMS.iter().map(|a| a.1).max().unwrap();
    let mut img = Canvas::new(fw * max_frames as i32, fh * MONSTER_ANIMS.len() as i32 * 8);
    let mut metas = Vec::new();
    let mut row_base = 0usize;
    for (name, frames, fps, looping) in MONSTER_ANIMS.iter().copied() {
        metas.push((
            name,
            Anim {
                row: row_base,
                frames,
                fps,
                looping,
            },
        ));
        for dir in 0..8 {
            let (fx, fy) = dir_vec(dir);
            for f in 0..frames {
                let mut fc = Canvas::new(fw, fh);
                draw_critter_frame(
                    &mut fc,
                    axr,
                    ayr,
                    fx,
                    fy,
                    &d,
                    name,
                    f as f32 / frames as f32,
                    f,
                );
                fc.outline(OUTLINE_COL);
                img.blit(&fc, f as i32 * fw, (row_base + dir) as i32 * fh);
            }
        }
        row_base += 8;
    }
    Sheet {
        img,
        fw,
        fh,
        ax: axr,
        ay: ayr,
        dirs: 8,
        anims: metas,
    }
}

// ============================================================================
// the whole baked set
// ============================================================================

pub struct Sheets {
    pub zombie: Sheet,
    pub skeleton: Sheet,
    pub archer: Sheet,
    pub cultist: Sheet,
    pub bloater: Sheet,
    pub scorpion: Sheet,
    pub serpent: Sheet,
    pub beetle: Sheet,
    pub frostwisp: Sheet,
    pub magmahound: Sheet,
    pub stalker: Sheet,
    pub fx: HashMap<FxKindKey, Sheet>,
    pub proj: HashMap<ProjKindKey, Sheet>,
    pub decals_crack: Vec<Art>,
    pub decals_scorch: Art,
    pub decals_blood: Vec<Art>,
    /// ground, liquid and wall art, one set per biome
    pub tiles: Vec<Vec<Canvas>>,
    pub liquids: Vec<Vec<Canvas>>,
    pub walls: Vec<Art>,
    pub props: Vec<PropDef>,
    pub icons: Vec<(&'static str, Canvas)>,
    pub gems: Vec<Sheet>,
    pub item_icons: Vec<Art>,
    pub orb_hp: Art,
    pub orb_mp: Art,
    // the player's sheet depends on what they are wearing, so it is baked per
    // gear combination and cached (LRU, like the JS PLAYER_SHEETS map)
    pub player_sheets: HashMap<(ItemId, ItemId, ItemId), Sheet>,
    player_lru: Vec<(ItemId, ItemId, ItemId)>,
    /// Edited art from the active sprite pack, kept so that player sheets baked
    /// later (on a gear swap) can be overridden the moment they come out of the
    /// baker. See sprite_assets.rs.
    pub overrides: crate::sprite_assets::Overrides,
}

pub type FxKindKey = u8;
pub type ProjKindKey = u8;

pub fn fx_key(f: FxKind) -> FxKindKey {
    f as u8
}
pub fn proj_key(p: ProjKind) -> ProjKindKey {
    p as u8
}

impl Sheets {
    pub fn build(gem_colors: &[Rgba]) -> Sheets {
        let mut fx = HashMap::new();
        fx.insert(fx_key(FxKind::Explosion), bake_explosion(48, 9));
        fx.insert(fx_key(FxKind::ExplosionBig), bake_explosion(72, 10));
        fx.insert(fx_key(FxKind::FrostNova), bake_frost_nova());
        fx.insert(fx_key(FxKind::SlamDust), bake_slam_dust());
        fx.insert(
            fx_key(FxKind::Spark),
            bake_spark([hex("#fff7d0"), hex("#ffe66a"), hex("#e8a03c")]),
        );
        fx.insert(
            fx_key(FxKind::FrostSpark),
            bake_spark([hex("#eafcff"), hex("#9be8ff"), hex("#5ac8f0")]),
        );
        fx.insert(
            fx_key(FxKind::ShockSpark),
            bake_spark([hex("#ffffff"), hex("#ffe66a"), hex("#c8b03c")]),
        );
        fx.insert(fx_key(FxKind::Blood), bake_blood());
        fx.insert(fx_key(FxKind::Flame), bake_flame());

        let mut proj = HashMap::new();
        for k in PROJ_KINDS {
            proj.insert(proj_key(k), bake_projectile(k));
        }

        // one icon per gem in the library, active and aura alike
        let icon_ids: Vec<&'static str> = crate::skills::gems()
            .iter()
            .map(|g| g.key)
            .chain(crate::skills::AURA_ORDER.iter().map(|a| crate::skills::aura(*a).key))
            .collect();

        let mut sheets = Sheets {
            zombie: bake_actor(&actor_def(ActorKind::Zombie)),
            skeleton: bake_actor(&actor_def(ActorKind::Skeleton)),
            archer: bake_actor(&actor_def(ActorKind::Archer)),
            cultist: bake_actor(&actor_def(ActorKind::Cultist)),
            bloater: bake_bloater(),
            scorpion: bake_critter(ActorKind::Scorpion),
            serpent: bake_critter(ActorKind::Serpent),
            beetle: bake_critter(ActorKind::Beetle),
            frostwisp: bake_critter(ActorKind::FrostWisp),
            magmahound: bake_critter(ActorKind::MagmaHound),
            stalker: bake_actor(&actor_def(ActorKind::Stalker)),
            fx,
            proj,
            decals_crack: bake_crack_decal(),
            decals_scorch: bake_scorch_decal(),
            decals_blood: bake_blood_decal(),
            tiles: BIOMES.iter().map(|b| bake_biome_tiles(biome(*b))).collect(),
            liquids: BIOMES
                .iter()
                .map(|b| bake_liquid_tiles(biome(*b).liquid))
                .collect(),
            walls: BIOMES.iter().map(|b| bake_wall_block(biome(*b))).collect(),
            props: PROP_KINDS.iter().map(|k| bake_prop(*k)).collect(),
            icons: icon_ids.iter().map(|id| (*id, bake_icon(id))).collect(),
            gems: gem_colors.iter().map(|c| bake_gem_sprite(*c)).collect(),
            item_icons: items().iter().map(bake_item_icon).collect(),
            orb_hp: bake_orb_pickup(hex("#c83a3a")),
            orb_mp: bake_orb_pickup(hex("#3a6ac8")),
            player_sheets: HashMap::new(),
            player_lru: Vec::new(),
            overrides: Default::default(),
        };
        sheets.ensure_player_sheet(&Equipment::starter());
        sheets
    }

    /// Bake (or reuse) the sheet for a gear combination. Equipping re-bakes a
    /// few hundred frames once; every later swap back to that loadout is free.
    pub fn ensure_player_sheet(&mut self, eq: &Equipment) {
        let key = eq.key();
        if self.player_sheets.contains_key(&key) {
            return;
        }
        let mut def = player_actor_def(eq);
        // a repainted item icon re-tints the gear it belongs to, and a painted
        // weapon replaces the drawn one outright
        crate::sprite_assets::apply_icon_palettes(&mut def, eq, &self.overrides);
        let weapon = item(eq.weapon);
        let wname = format!("weapon_{}", weapon.id);
        let def = def.with_weapon_sprite(crate::sprite_assets::weapon_sprite(
            &self.overrides,
            &wname,
            &weapon.art,
        ));
        let mut sheet = bake_actor(&def);
        crate::sprite_assets::apply_player_override(&mut sheet, eq, &self.overrides);
        self.player_sheets.insert(key, sheet);
        self.player_lru.push(key);
        if self.player_lru.len() > 10 {
            let old = self.player_lru.remove(0);
            self.player_sheets.remove(&old);
        }
    }

    pub fn player(&self, eq: &Equipment) -> &Sheet {
        self.player_sheets
            .get(&eq.key())
            .expect("player sheet baked before draw")
    }

    pub fn prop(&self, kind: PropKind) -> &PropDef {
        &self.props[PROP_KINDS.iter().position(|k| *k == kind).unwrap()]
    }

    fn biome_index(b: crate::atlas::Biome) -> usize {
        BIOMES.iter().position(|k| *k == b).unwrap()
    }

    pub fn ground(&self, b: crate::atlas::Biome) -> &Vec<Canvas> {
        &self.tiles[Self::biome_index(b)]
    }

    pub fn liquid(&self, b: crate::atlas::Biome) -> &Vec<Canvas> {
        &self.liquids[Self::biome_index(b)]
    }

    pub fn wall(&self, b: crate::atlas::Biome) -> &Art {
        &self.walls[Self::biome_index(b)]
    }

    pub fn fx(&self, kind: FxKind) -> &Sheet {
        &self.fx[&fx_key(kind)]
    }

    pub fn proj(&self, kind: ProjKind) -> &Sheet {
        &self.proj[&proj_key(kind)]
    }

    pub fn icon(&self, id: &str) -> &Canvas {
        &self.icons.iter().find(|(k, _)| *k == id).unwrap().1
    }

    pub fn actor(&self, kind: ActorKind) -> &Sheet {
        match kind {
            ActorKind::Zombie => &self.zombie,
            ActorKind::Skeleton => &self.skeleton,
            ActorKind::Archer => &self.archer,
            ActorKind::Cultist => &self.cultist,
            ActorKind::Bloater => &self.bloater,
            ActorKind::Scorpion => &self.scorpion,
            ActorKind::Serpent => &self.serpent,
            ActorKind::Beetle => &self.beetle,
            ActorKind::FrostWisp => &self.frostwisp,
            ActorKind::MagmaHound => &self.magmahound,
            ActorKind::Stalker => &self.stalker,
        }
    }
}

// ============================================================================
// runtime blitting helpers
// ============================================================================

#[derive(Clone, Copy, Default)]
pub struct BlitOpts {
    pub scale: f32,
    pub alpha: f32,
    pub rot: f32,
}

impl BlitOpts {
    pub fn new() -> BlitOpts {
        BlitOpts {
            scale: 1.0,
            alpha: 1.0,
            rot: 0.0,
        }
    }
}

/// `blit(g, sheet, anim, dir, fi, x, y, opts)`
pub fn blit(
    g: &mut Canvas,
    sheet: &Sheet,
    anim: AnimId,
    dir: usize,
    fi: usize,
    x: f32,
    y: f32,
    opts: BlitOpts,
) {
    let Some(a) = sheet.anim(anim) else { return };
    let row = a.row + if sheet.dirs > 1 { dir } else { 0 };
    let sx2 = fi as i32 * sheet.fw;
    let sy2 = row as i32 * sheet.fh;
    let sc = if opts.scale == 0.0 { 1.0 } else { opts.scale };
    let prev = g.alpha;
    if opts.alpha != 0.0 {
        g.alpha = opts.alpha;
    }
    if opts.rot != 0.0 {
        g.blit_transform(
            &sheet.img,
            sx2,
            sy2,
            sheet.fw,
            sheet.fh,
            x.round(),
            y.round(),
            opts.rot,
            sc,
            sc,
            sheet.ax * sc,
            sheet.ay * sc,
        );
    } else {
        g.blit_scaled(
            &sheet.img,
            sx2,
            sy2,
            sheet.fw,
            sheet.fh,
            (x - sheet.ax * sc).round() as i32,
            (y - sheet.ay * sc).round() as i32,
            sheet.fw as f32 * sc,
            sheet.fh as f32 * sc,
        );
    }
    g.alpha = prev;
}

/// tint helper (hit flash / chill / shock)
pub fn blit_tinted(
    g: &mut Canvas,
    sheet: &Sheet,
    anim: AnimId,
    dir: usize,
    fi: usize,
    x: f32,
    y: f32,
    tint: Rgba,
    alpha: f32,
    scale: f32,
) {
    let Some(a) = sheet.anim(anim) else { return };
    let sc = if scale == 0.0 { 1.0 } else { scale };
    let row = a.row + if sheet.dirs > 1 { dir } else { 0 };
    g.blit_tinted(
        &sheet.img,
        fi as i32 * sheet.fw,
        row as i32 * sheet.fh,
        sheet.fw,
        sheet.fh,
        (x - sheet.ax * sc).round() as i32,
        (y - sheet.ay * sc).round() as i32,
        sheet.fw as f32 * sc,
        sheet.fh as f32 * sc,
        tint,
        alpha,
    );
}
