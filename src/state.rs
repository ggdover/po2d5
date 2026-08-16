// ---------------------------------------------------------------------------
// state.rs — the global game state (the `G` object of the JS version) and all
// entity/effect data types, plus the small helpers for messages, timers,
// decals and queued sound effects.
// ---------------------------------------------------------------------------

use crate::atlas::{Atlas, Level};
use crate::items::*;
use crate::sfx::SfxId;
use crate::skills::{AuraId, GemId, NAURAS, NGEMS};
use crate::sprites::{ActorKind, AnimId, DecalKind, FxKind};
use crate::stats::Stats;
use crate::util::*;
use crate::world::World;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GameState {
    Title,
    /// the atlas: picking which map to run next
    Atlas,
    Play,
    Dead,
}

pub struct Cam {
    pub x: f32,
    pub y: f32,
    pub shake: f32,
}

pub struct Msg {
    pub t: String,
    pub col: Rgba,
    pub ttl: f32,
}

pub struct FloatText {
    pub x: f32,
    pub y: f32,
    pub txt: String,
    pub col: Rgba,
    pub t: f32,
    pub big: bool,
}

/// Deferred work the JS scheduled with `addTimer(delay, closure)`.
pub enum TimerEvent {
    FirestormMeteor {
        x: f32,
        y: f32,
        dmg: f32,
        ignite: f32,
    },
    MeteorImpact {
        x: f32,
        y: f32,
        dmg: f32,
        ignite: f32,
    },
    /// sunder's fracture, one step further out each time
    SunderStep {
        x: f32,
        y: f32,
        ang: f32,
        dmg: f32,
        step: u32,
    },
    /// earthshatter: one spike of rock coming out of the ground
    EarthSpike {
        x: f32,
        y: f32,
        dmg: f32,
    },
    /// tectonic slam: one burst along a fissure
    FissureBurst {
        x: f32,
        y: f32,
        dmg: f32,
    },
    /// ice crash: one of the three rings
    IceRing {
        x: f32,
        y: f32,
        dmg: f32,
        r: f32,
    },
    StormStrike {
        x: f32,
        y: f32,
        dmg: f32,
    },
    FrostBomb {
        x: f32,
        y: f32,
        dmg: f32,
    },
    BladeWave {
        x: f32,
        y: f32,
        ang: f32,
        dmg: f32,
        wave: u32,
    },
    ArrowLand {
        x: f32,
        y: f32,
        dmg: f32,
    },
    /// herald of ash / herald of ice going off on a corpse
    HeraldBurst {
        x: f32,
        y: f32,
        dmg: f32,
        cold: bool,
    },
}

pub struct Timer {
    pub at: f32,
    pub ev: TimerEvent,
}

pub struct FxLight {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub col: Rgba,
    pub ttl: f32,
}

pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
    pub grav: f32,
    pub col: Rgba,
    pub ttl: f32,
    pub size: f32,
    pub glow: bool,
}

pub struct Decal {
    pub kind: DecalKind,
    pub variant: usize,
    pub x: f32,
    pub y: f32,
    pub ttl: f32,
}

/// A patch of ground a skill left behind — chilled ground, for now.
pub struct GroundArea {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub ttl: f32,
    pub chill: f32,
    pub col: Rgba,
}

#[derive(Clone, Copy, PartialEq)]
pub enum DropKind {
    Item(ItemId),
    Gem(GemId),
    Aura(AuraId),
    HpOrb,
    MpOrb,
}

pub struct Drop {
    pub kind: DropKind,
    pub x: f32,
    pub y: f32,
    pub t: f32,
    pub grace: f32,
}

pub enum Effect {
    Sheet {
        fx: FxKind,
        x: f32,
        y: f32,
        z: f32,
        t: f32,
        scale: f32,
    },
    Arc {
        pts: Vec<(f32, f32)>,
        t: f32,
        ttl: f32,
        seed: u32,
    },
    Meteor {
        x: f32,
        y: f32,
        t: f32,
        ttl: f32,
    },
    LevelUp {
        x: f32,
        y: f32,
        t: f32,
        ttl: f32,
    },
    /// an expanding ring on the ground — every slam throws one
    Shockwave {
        x: f32,
        y: f32,
        t: f32,
        ttl: f32,
        r0: f32,
        r1: f32,
        col: Rgba,
    },
    /// something coming up out of the ground: rock, blade
    Spike {
        x: f32,
        y: f32,
        t: f32,
        ttl: f32,
        h: f32,
        col: Rgba,
    },
    /// a crack running away from the slam point
    Fissure {
        x: f32,
        y: f32,
        ang: f32,
        len: f32,
        t: f32,
        ttl: f32,
        col: Rgba,
    },
    /// a column of lightning coming down out of the sky
    Bolt {
        x: f32,
        y: f32,
        t: f32,
        ttl: f32,
        col: Rgba,
    },
    /// a marker on the ground for something about to land there
    Ring {
        x: f32,
        y: f32,
        t: f32,
        ttl: f32,
        r: f32,
        col: Rgba,
    },
}

pub struct Projectile {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
    pub t: f32,
    pub ttl: f32,
    pub dmg: f32,
    pub pierce: i32,
    pub friendly: bool,
    pub kind: ProjKind,
    pub light: Option<Rgba>,
    pub chill: f32,
    pub shock: f32,
    pub ignite: f32,
    pub hit_fx: Option<FxKind>,
    /// fireball's explosion on hit/expiry: (damage, radius)
    pub boom: Option<(f32, f32)>,
    /// radians per second of random heading wobble — spark
    pub erratic: f32,
    /// (period, radius) for an orb that pulses instead of colliding
    pub pulse: Option<(f32, f32)>,
    pub pulse_at: f32,
    /// fraction of the damage left at the end of its flight — freezing pulse
    pub falloff: f32,
    pub hit_set: Vec<u32>,
}

// --- monsters ----------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MonsterKind {
    Zombie,
    Skeleton,
    Archer,
    Cultist,
    Bloater,
    Scorpion,
    Serpent,
    Beetle,
    FrostWisp,
    MagmaHound,
    Stalker,
}

pub struct MDef {
    pub sheet: ActorKind,
    pub hp: f32,
    pub dmg: f32,
    pub spd: f32,
    pub aggro: f32,
    pub atk_range: f32,
    pub atk_cd: f32,
    pub xp: f32,
    pub size: f32,
    pub ranged: Option<ProjKind>,
    pub kite: f32,
    pub pspd: f32,
    pub caster: bool,
    pub exploder: bool,
}

pub struct Monster {
    pub id: u32,
    pub kind: MonsterKind,
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub hp: f32,
    pub hp_max: f32,
    pub dmg: f32,
    pub spd: f32,
    pub size: f32,
    pub scale: f32,
    pub rare: bool,
    pub name: Option<String>,
    pub rare_col: Rgba,
    pub anim: AnimId,
    pub anim_t: f32,
    pub atk_t: f32, // -1 = not attacking
    pub struck: bool,
    pub cd: f32,
    pub flash: f32,
    pub chill: f32,
    pub shock: f32,
    pub ignite: f32,
    pub ignite_dps: f32,
    pub ignite_tick: f32,
    pub stun: f32,
    pub kx: f32,
    pub ky: f32,
    pub dying: f32, // -1 = alive
    pub aggroed: bool,
    pub dir: usize,
    pub wander_a: f32,
    pub wander_t: f32,
    pub wander_move: bool,
}

// --- player --------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct Slot {
    pub id: GemId,
    pub lvl: u32,
}

pub struct PendingCast {
    pub gem: GemId,
    pub lvl: u32,
    pub ax: f32,
    pub ay: f32,
    pub fire_at: f32,
    pub done: bool,
}

pub struct Bv {
    pub until: f32,
    pub lvl: u32,
    pub tick_at: f32,
    pub ang: f32,
}

/// Cyclone: the exile is spinning, moving faster and cutting everything near.
pub struct Cyc {
    pub until: f32,
    pub lvl: u32,
    pub tick_at: f32,
}

/// Leap Slam / Flicker Strike: an arc through the air that lands in a slam.
pub struct Leap {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub t: f32,
    pub dur: f32,
    pub lvl: u32,
}

pub struct TrailPt {
    pub x: f32,
    pub y: f32,
    pub ttl: f32,
}

/// One thing sitting in the backpack.
#[derive(Clone, Copy, PartialEq)]
pub enum Carried {
    Item(ItemId),
    Gem(GemId),
    Aura(AuraId),
}

pub const BAG_SLOTS: usize = 40;

pub struct Player {
    pub x: f32,
    pub y: f32,
    /// height off the ground — only a leap ever lifts it
    pub z: f32,
    pub r: f32,
    pub hp_base: f32,
    pub hp_max: f32,
    pub hp: f32,
    pub mana_base: f32,
    pub mana_max: f32,
    pub mana: f32,
    /// energy shield: soaks damage before life, and comes back on its own
    pub es: f32,
    pub es_max: f32,
    /// seconds since the last hit — energy shield only recharges after a pause
    pub es_wait: f32,
    pub level: u32,
    pub xp: f32,
    pub speed_base: f32,
    pub speed: f32,
    pub aim: f32,
    pub dir: usize,
    pub anim: AnimId,
    pub anim_t: f32,
    pub anim_dur: f32,
    pub lock: f32,
    pub cast: Option<PendingCast>,
    pub dash: f32,
    pub dash_cd: f32,
    pub dvx: f32,
    pub dvy: f32,
    pub iframes: f32,
    pub hurt_t: f32,
    pub slots: [Option<Slot>; 9],
    pub gems: [u32; NGEMS],
    pub cds: [f32; NGEMS],
    /// aura gems socketed, and whether each is currently running
    pub aura_slots: [Option<AuraId>; 5],
    pub aura_gems: [u32; NAURAS],
    pub auras: [bool; NAURAS],
    /// shared cooldown on the herald-of-thunder follow-up
    pub herald_cd: f32,
    /// seconds left of infernal blow priming corpses to detonate
    pub infernal: f32,
    /// righteous fire's burn tick
    pub rf_tick: f32,
    pub bv: Option<Bv>,
    pub cyc: Option<Cyc>,
    pub leap: Option<Leap>,
    pub trail: Vec<TrailPt>,
    pub run_t: f32,
    pub eq: Equipment,
    pub eq_mods: Mods,
    pub stats: Stats,
    /// the passive tree, one bool per node
    pub allocated: Vec<bool>,
    pub points: u32,
    pub bag: Vec<Carried>,
    pub ammo: i32,
    pub reload_t: f32,
    pub pickup_cd: f32,
}

impl Player {
    pub fn bag_full(&self) -> bool {
        self.bag.len() >= BAG_SLOTS
    }
}

// --- the world-state bag ----------------------------------------------------

pub struct Game {
    pub state: GameState,
    pub time: f32,
    pub monsters: Vec<Monster>,
    pub projectiles: Vec<Projectile>,
    pub effects: Vec<Effect>,
    pub decals: Vec<Decal>,
    pub ground: Vec<GroundArea>,
    pub texts: Vec<FloatText>,
    pub drops: Vec<Drop>,
    pub particles: Vec<Particle>,
    pub timers: Vec<Timer>,
    pub fx_lights: Vec<FxLight>,
    pub cam: Cam,
    pub kills: u32,
    pub msgs: Vec<Msg>,
    pub player: Player,
    pub world: World,
    /// the atlas of maps, and the one being run right now
    pub atlas: Atlas,
    pub level: Option<Level>,
    pub next_wave: f32,
    pub shx: f32,
    pub shy: f32,
    pub rng: Rng,
    pub next_monster_id: u32,
    pub demo: bool,
    pub demo_next: f32,
    /// gear a `--loadout` run starts in, so edited per-loadout art is visible
    pub start_eq: Option<Equipment>,
    /// effects the sim asked for; drained by the Bevy audio system each frame
    pub sfx_queue: Vec<SfxId>,
    pub muted: bool,
    /// set when the escape menu's "exit game" is clicked
    pub quit: bool,
    /// the map most recently cleared, announced once back on the atlas
    pub cleared: Option<String>,
    /// set on a level-up so the passive tree opens itself, then cleared
    pub leveled: bool,
}

impl Game {
    pub fn msg(&mut self, t: impl Into<String>, col: Rgba) {
        self.msgs.push(Msg {
            t: t.into(),
            col,
            ttl: 4.5,
        });
        if self.msgs.len() > 5 {
            self.msgs.remove(0);
        }
    }

    pub fn add_text(&mut self, wx: f32, wy: f32, txt: impl Into<String>, col: Rgba, big: bool) {
        self.texts.push(FloatText {
            x: wx,
            y: wy,
            txt: txt.into(),
            col,
            t: 0.0,
            big,
        });
    }

    pub fn add_timer(&mut self, delay: f32, ev: TimerEvent) {
        self.timers.push(Timer {
            at: self.time + delay,
            ev,
        });
    }

    pub fn shake(&mut self, amt: f32) {
        self.cam.shake = self.cam.shake.max(amt);
    }

    pub fn fx_light(&mut self, wx: f32, wy: f32, r: f32, col: Rgba, ttl: f32) {
        self.fx_lights.push(FxLight {
            x: wx,
            y: wy,
            r,
            col,
            ttl,
        });
    }

    pub fn add_decal(&mut self, kind: DecalKind, x: f32, y: f32, ttl: f32) {
        let variant = self.rng.randi(0, 2) as usize;
        self.decals.push(Decal {
            kind,
            variant,
            x,
            y,
            ttl,
        });
        if self.decals.len() > 90 {
            self.decals.remove(0);
        }
    }

    pub fn add_fx(&mut self, fx: FxKind, wx: f32, wy: f32, z: f32) {
        self.effects.push(Effect::Sheet {
            fx,
            x: wx,
            y: wy,
            z,
            t: 0.0,
            scale: 1.0,
        });
    }

    pub fn sfx(&mut self, id: SfxId) {
        if !self.muted {
            self.sfx_queue.push(id);
        }
    }
}
