// ---------------------------------------------------------------------------
// state.rs — the global game state (the `G` object of the JS version) and all
// entity/effect data types, plus the small helpers for messages, timers,
// decals and queued sound effects.
// ---------------------------------------------------------------------------

use crate::items::*;
use crate::sfx::SfxId;
use crate::skills::{GemId, NGEMS};
use crate::sprites::{ActorKind, AnimId, DecalKind, FxKind};
use crate::util::*;
use crate::world::World;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GameState {
    Title,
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
    FirestormMeteor { x: f32, y: f32, lvl: u32 },
    MeteorImpact { x: f32, y: f32, lvl: u32 },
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

#[derive(Clone, Copy, PartialEq)]
pub enum DropKind {
    Item(ItemId),
    Gem(GemId),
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
    pub hit_fx: Option<FxKind>,
    /// fireball's explosion on hit/expiry: (damage, radius)
    pub boom: Option<(f32, f32)>,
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

pub struct TrailPt {
    pub x: f32,
    pub y: f32,
    pub ttl: f32,
}

pub struct Player {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub hp_base: f32,
    pub hp_max: f32,
    pub hp: f32,
    pub mana_base: f32,
    pub mana_max: f32,
    pub mana: f32,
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
    pub bv: Option<Bv>,
    pub trail: Vec<TrailPt>,
    pub run_t: f32,
    pub eq: Equipment,
    pub eq_mods: Mods,
    pub ammo: i32,
    pub reload_t: f32,
    pub pickup_cd: f32,
}

// --- the world-state bag ----------------------------------------------------

pub struct Game {
    pub state: GameState,
    pub time: f32,
    pub monsters: Vec<Monster>,
    pub projectiles: Vec<Projectile>,
    pub effects: Vec<Effect>,
    pub decals: Vec<Decal>,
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
