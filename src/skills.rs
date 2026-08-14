// ---------------------------------------------------------------------------
// skills.rs — skill gems (Path of Exile inspired), projectiles, damage,
// status ailments (ignite / chill / shock) and the loot drop pool.
// ---------------------------------------------------------------------------

use crate::entities::kill_monster;
use crate::items::*;
use crate::sfx::SfxId;
use crate::sprites::{AnimId, DecalKind, FxKind};
use crate::state::*;
use crate::util::*;
use crate::world::blocked;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GemId {
    Strike,
    Fireball,
    Frostbolt,
    IceNova,
    Arc,
    GroundSlam,
    Knives,
    Firestorm,
    BladeVortex,
}

pub const NGEMS: usize = 9;

pub const GEM_ORDER: [GemId; NGEMS] = [
    GemId::Strike,
    GemId::Fireball,
    GemId::Frostbolt,
    GemId::IceNova,
    GemId::Arc,
    GemId::GroundSlam,
    GemId::Knives,
    GemId::Firestorm,
    GemId::BladeVortex,
];

pub struct GemDef {
    pub key: &'static str,
    pub name: &'static str,
    pub color: Rgba,
    pub mana: f32,
    pub ct: f32,
    pub cd: f32,
    pub anim: AnimId,
    pub hit_frac: f32,
    pub no_drop: bool,
    /// flavour text, carried over from the JS gem table
    #[allow(dead_code)]
    pub desc: &'static str,
}

static GEMS: [GemDef; NGEMS] = [
    GemDef {
        key: "strike",
        name: "DEFAULT ATTACK",
        color: hex("#c8cdd6"),
        mana: 0.0,
        ct: 0.34,
        cd: 0.05,
        anim: AnimId::Melee,
        hit_frac: 0.5,
        no_drop: true,
        desc: "A RELIABLE SWING OF STEEL",
    },
    GemDef {
        key: "fireball",
        name: "FIREBALL",
        color: hex("#ff6a3c"),
        mana: 12.0,
        ct: 0.42,
        cd: 0.1,
        anim: AnimId::Cast,
        hit_frac: 0.6,
        no_drop: false,
        desc: "HURLS AN EXPLODING ORB OF FLAME",
    },
    GemDef {
        key: "frostbolt",
        name: "FROSTBOLT",
        color: hex("#6ad8ff"),
        mana: 9.0,
        ct: 0.38,
        cd: 0.12,
        anim: AnimId::Cast,
        hit_frac: 0.6,
        no_drop: false,
        desc: "A SLOW SHARD OF ICE THAT PIERCES AND CHILLS",
    },
    GemDef {
        key: "icenova",
        name: "ICE NOVA",
        color: hex("#8ae8ff"),
        mana: 15.0,
        ct: 0.5,
        cd: 1.1,
        anim: AnimId::Cast,
        hit_frac: 0.55,
        no_drop: false,
        desc: "A RING OF FROST ERUPTS AROUND YOU",
    },
    GemDef {
        key: "arc",
        name: "ARC",
        color: hex("#ffe66a"),
        mana: 11.0,
        ct: 0.4,
        cd: 0.15,
        anim: AnimId::Cast,
        hit_frac: 0.55,
        no_drop: false,
        desc: "LIGHTNING CHAINS BETWEEN YOUR FOES",
    },
    GemDef {
        key: "groundslam",
        name: "GROUND SLAM",
        color: hex("#e0784a"),
        mana: 10.0,
        ct: 0.55,
        cd: 0.55,
        anim: AnimId::Slam,
        hit_frac: 0.58,
        no_drop: false,
        desc: "SHATTER THE EARTH AROUND YOU",
    },
    GemDef {
        key: "knives",
        name: "ETHEREAL KNIVES",
        color: hex("#8ae06a"),
        mana: 11.0,
        ct: 0.36,
        cd: 0.3,
        anim: AnimId::Cast,
        hit_frac: 0.55,
        no_drop: false,
        desc: "FIRES A FAN OF SPECTRAL BLADES",
    },
    GemDef {
        key: "firestorm",
        name: "FIRESTORM",
        color: hex("#ff8a2a"),
        mana: 22.0,
        ct: 0.6,
        cd: 3.6,
        anim: AnimId::Cast,
        hit_frac: 0.6,
        no_drop: false,
        desc: "CALLS A RAIN OF METEORS FROM THE SKY",
    },
    GemDef {
        key: "bladevortex",
        name: "BLADE VORTEX",
        color: hex("#b0e07a"),
        mana: 16.0,
        ct: 0.4,
        cd: 0.7,
        anim: AnimId::Cast,
        hit_frac: 0.5,
        no_drop: false,
        desc: "BLADES ORBIT YOU, SHREDDING ALL NEARBY",
    },
];

pub fn gem(id: GemId) -> &'static GemDef {
    &GEMS[gem_index(id)]
}

pub fn gem_index(id: GemId) -> usize {
    GEM_ORDER.iter().position(|g| *g == id).unwrap()
}

pub fn gem_drop_pool() -> Vec<GemId> {
    GEM_ORDER
        .iter()
        .copied()
        .filter(|g| !gem(*g).no_drop)
        .collect()
}

pub fn gem_colors() -> Vec<Rgba> {
    GEM_ORDER.iter().map(|g| gem(*g).color).collect()
}

// --- damage scaling ----------------------------------------------------------

pub fn gem_dmg(game: &Game, base: f32, lvl: u32) -> f32 {
    let spell = game.player.eq_mods.spell;
    base * (1.0 + 0.18 * (lvl as f32 - 1.0))
        * (1.0 + 0.07 * (game.player.level as f32 - 1.0))
        * spell
}

/// weapon attacks scale off the weapon, not the spell modifier
pub fn wpn_dmg(game: &Game, w: &Item, lvl: u32) -> f32 {
    let m = game.player.eq_mods.dmg;
    w.dmg * (1.0 + 0.18 * (lvl as f32 - 1.0)) * (1.0 + 0.07 * (game.player.level as f32 - 1.0)) * m
}

// ---------------------------------------------------------------------------
// combat helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
pub struct HitOpts {
    pub chill: f32,
    pub shock: f32,
    pub ignite: f32,
    pub stun: f32,
    pub knock: f32,
    pub knock_vec: Option<(f32, f32)>,
    pub hit_fx: Option<FxKind>,
}

pub fn melee_cone(
    game: &mut Game,
    ax: f32,
    ay: f32,
    range: f32,
    half_arc: f32,
    dmg: f32,
    opts: HitOpts,
) {
    let (px, py) = (game.player.x, game.player.y);
    let a0 = (ay - py).atan2(ax - px);
    let mut hit_any = false;
    for mi in 0..game.monsters.len() {
        let m = &game.monsters[mi];
        if m.dying >= 0.0 {
            continue;
        }
        let d = dist(px, py, m.x, m.y);
        if d > range + m.size {
            continue;
        }
        let am = (m.y - py).atan2(m.x - px);
        if ang_diff(am, a0).abs() > half_arc {
            continue;
        }
        hit_monster(game, mi, dmg, opts);
        hit_any = true;
    }
    if hit_any {
        game.sfx(SfxId::Hit);
    }
}

pub fn aoe_monsters(game: &mut Game, x: f32, y: f32, r: f32, dmg: f32, opts: HitOpts) {
    for mi in 0..game.monsters.len() {
        let m = &game.monsters[mi];
        if m.dying >= 0.0 {
            continue;
        }
        if dist(x, y, m.x, m.y) <= r + m.size {
            let mut o = opts;
            if opts.knock != 0.0 {
                let nv = norm(m.x - x, m.y - y);
                o.knock_vec = Some((nv.0 * opts.knock, nv.1 * opts.knock));
            }
            hit_monster(game, mi, dmg, o);
        }
    }
}

pub fn fireball_boom(game: &mut Game, x: f32, y: f32, dmg: f32, r: f32) {
    game.sfx(SfxId::Explosion);
    game.add_fx(FxKind::Explosion, x, y, 4.0);
    game.add_decal(DecalKind::Scorch, x, y, 20.0);
    aoe_monsters(
        game,
        x,
        y,
        r,
        dmg,
        HitOpts {
            ignite: dmg * 0.25,
            ..Default::default()
        },
    );
    game.fx_light(x, y, 60.0, rgba(255, 150, 60, 0.8), 0.35);
    game.shake(2.5);
}

pub fn hit_monster(game: &mut Game, mi: usize, mut dmg: f32, opts: HitOpts) {
    if game.monsters[mi].dying >= 0.0 {
        return;
    }
    let crit = game.rng.chance(0.1);
    if game.monsters[mi].shock > 0.0 {
        dmg *= 1.35;
    }
    if crit {
        dmg *= 1.8;
    }
    let dmg = dmg.round().max(1.0);
    let (mx, my) = {
        let m = &mut game.monsters[mi];
        m.hp -= dmg;
        m.flash = 0.13;
        m.aggroed = true;
        if opts.chill > 0.0 {
            m.chill = m.chill.max(opts.chill);
        }
        if opts.shock > 0.0 {
            m.shock = m.shock.max(opts.shock);
        }
        if opts.ignite > 0.0 {
            m.ignite = 2.5;
            m.ignite_dps = opts.ignite;
        }
        if opts.stun > 0.0 {
            m.stun = m.stun.max(opts.stun);
        }
        (m.x, m.y)
    };
    game.add_text(
        mx,
        my,
        format!("{}", dmg as i32),
        if crit { hex("#ffd24a") } else { hex("#e8e0c8") },
        crit,
    );
    let jx = game.rng.range(-0.15, 0.15);
    let jy = game.rng.range(-0.15, 0.15);
    game.add_fx(opts.hit_fx.unwrap_or(FxKind::Blood), mx + jx, my + jy, 12.0);
    if let Some(kv) = opts.knock_vec {
        let m = &mut game.monsters[mi];
        m.kx += kv.0 * 3.0;
        m.ky += kv.1 * 3.0;
    } else if opts.knock != 0.0 {
        let nv = norm(mx - game.player.x, my - game.player.y);
        let m = &mut game.monsters[mi];
        m.kx += nv.0 * opts.knock * 3.0;
        m.ky += nv.1 * opts.knock * 3.0;
    }
    if game.monsters[mi].hp <= 0.0 {
        kill_monster(game, mi);
    }
}

// ---------------------------------------------------------------------------
// projectiles
// ---------------------------------------------------------------------------

pub struct ProjSpawn {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
    pub ttl: f32,
    pub dmg: f32,
    pub pierce: i32,
    pub friendly: bool,
    pub kind: ProjKind,
    pub light: Option<Rgba>,
    pub chill: f32,
    pub hit_fx: Option<FxKind>,
    pub boom: Option<(f32, f32)>,
}

impl Default for ProjSpawn {
    fn default() -> Self {
        ProjSpawn {
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            r: 0.25,
            ttl: 1.5,
            dmg: 0.0,
            pierce: 0,
            friendly: true,
            kind: ProjKind::Arrow,
            light: None,
            chill: 0.0,
            hit_fx: None,
            boom: None,
        }
    }
}

pub fn spawn_proj(game: &mut Game, o: ProjSpawn) {
    game.projectiles.push(Projectile {
        x: o.x,
        y: o.y,
        vx: o.vx,
        vy: o.vy,
        r: o.r,
        t: 0.0,
        ttl: o.ttl,
        dmg: o.dmg,
        pierce: o.pierce,
        friendly: o.friendly,
        kind: o.kind,
        light: o.light,
        chill: o.chill,
        hit_fx: o.hit_fx,
        boom: o.boom,
        hit_set: Vec::new(),
    });
}

pub fn update_projectiles(game: &mut Game, dt: f32) {
    let mut i = game.projectiles.len();
    while i > 0 {
        i -= 1;
        let (px, py, pt, pttl, pr, pdmg, friendly, chill, hit_fx, boom) = {
            let p = &mut game.projectiles[i];
            p.t += dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            (
                p.x, p.y, p.t, p.ttl, p.r, p.dmg, p.friendly, p.chill, p.hit_fx, p.boom,
            )
        };
        let mut dead = false;
        // expired, or buried in a prop: either way a fireball goes off
        if pt >= pttl || blocked(&game.world, px, py, 0.05) {
            if let Some((d, r)) = boom {
                fireball_boom(game, px, py, d, r);
            }
            dead = true;
        } else if friendly {
            for mi in 0..game.monsters.len() {
                let (m_dying, m_id, m_x, m_y, m_size) = {
                    let m = &game.monsters[mi];
                    (m.dying, m.id, m.x, m.y, m.size)
                };
                if m_dying >= 0.0 || game.projectiles[i].hit_set.contains(&m_id) {
                    continue;
                }
                if dist(px, py, m_x, m_y) < pr + m_size {
                    game.projectiles[i].hit_set.push(m_id);
                    hit_monster(
                        game,
                        mi,
                        pdmg,
                        HitOpts {
                            chill,
                            hit_fx,
                            ..Default::default()
                        },
                    );
                    if let Some((d, r)) = boom {
                        fireball_boom(game, px, py, d, r);
                        dead = true;
                        break;
                    }
                    if game.projectiles[i].pierce > 0 {
                        game.projectiles[i].pierce -= 1;
                    } else {
                        dead = true;
                        break;
                    }
                }
            }
        } else {
            let pl = &game.player;
            if pl.hp > 0.0 && dist(px, py, pl.x, pl.y) < pr + pl.r {
                crate::entities::damage_player(game, pdmg);
                dead = true;
            }
        }
        if dead {
            game.projectiles.remove(i);
        }
    }
}

// ---------------------------------------------------------------------------
// effects list
// ---------------------------------------------------------------------------

pub fn update_effects(game: &mut Game, dt: f32, fx_frames: &dyn Fn(FxKind) -> (usize, f32)) {
    let mut i = game.effects.len();
    while i > 0 {
        i -= 1;
        let done = match &mut game.effects[i] {
            Effect::Sheet { fx, t, .. } => {
                *t += dt;
                let (frames, fps) = fx_frames(*fx);
                *t * fps >= frames as f32
            }
            Effect::Arc { t, ttl, .. }
            | Effect::Meteor { t, ttl, .. }
            | Effect::LevelUp { t, ttl, .. } => {
                *t += dt;
                *t >= *ttl
            }
        };
        if done {
            game.effects.remove(i);
        }
    }
}

// ---------------------------------------------------------------------------
// casting — what each gem actually does
// ---------------------------------------------------------------------------

pub fn fire_gem(game: &mut Game, id: GemId, lvl: u32, ax: f32, ay: f32) {
    let (px, py) = (game.player.x, game.player.y);
    match id {
        GemId::Strike => {
            // the equipped weapon decides what this actually does
            let w = item(game.player.eq.weapon);
            if let Some(proj) = w.proj {
                game.sfx(if w.class() == WClass::Crossbow {
                    SfxId::XBow
                } else {
                    SfxId::BowShot
                });
                let a = (ay - py).atan2(ax - px);
                let dmg = wpn_dmg(game, w, lvl);
                spawn_proj(
                    game,
                    ProjSpawn {
                        x: px + a.cos() * 0.5,
                        y: py + a.sin() * 0.5,
                        vx: a.cos() * w.pspd,
                        vy: a.sin() * w.pspd,
                        r: 0.26,
                        ttl: 1.5,
                        dmg,
                        pierce: w.pierce,
                        friendly: true,
                        kind: proj,
                        hit_fx: Some(FxKind::Spark),
                        light: if w.art.glow.is_some() {
                            Some(rgba(180, 140, 255, 0.4))
                        } else {
                            None
                        },
                        ..Default::default()
                    },
                );
                if w.ammo > 0 {
                    game.player.ammo = (game.player.ammo - 1).max(0);
                }
                if w.class() == WClass::Crossbow {
                    game.shake(1.2);
                }
            } else {
                game.sfx(SfxId::Swing);
                let dmg = wpn_dmg(game, w, lvl);
                melee_cone(
                    game,
                    ax,
                    ay,
                    w.range,
                    w.arc,
                    dmg,
                    HitOpts {
                        knock: w.knock,
                        stun: w.stun,
                        ..Default::default()
                    },
                );
            }
        }
        GemId::Fireball => {
            game.sfx(SfxId::Fireball);
            let a = (ay - py).atan2(ax - px);
            let dmg = gem_dmg(game, 20.0, lvl);
            let boom = gem_dmg(game, 16.0, lvl);
            spawn_proj(
                game,
                ProjSpawn {
                    x: px + a.cos() * 0.5,
                    y: py + a.sin() * 0.5,
                    vx: a.cos() * 8.5,
                    vy: a.sin() * 8.5,
                    r: 0.3,
                    ttl: 1.6,
                    dmg,
                    pierce: 0,
                    friendly: true,
                    kind: ProjKind::Fireball,
                    light: Some(rgba(255, 150, 60, 0.6)),
                    boom: Some((boom, 1.4)),
                    ..Default::default()
                },
            );
        }
        GemId::Frostbolt => {
            game.sfx(SfxId::Frost);
            let a = (ay - py).atan2(ax - px);
            let dmg = gem_dmg(game, 15.0, lvl);
            spawn_proj(
                game,
                ProjSpawn {
                    x: px + a.cos() * 0.5,
                    y: py + a.sin() * 0.5,
                    vx: a.cos() * 5.2,
                    vy: a.sin() * 5.2,
                    r: 0.32,
                    ttl: 2.2,
                    dmg,
                    pierce: 99,
                    friendly: true,
                    kind: ProjKind::Frostbolt,
                    light: Some(rgba(100, 200, 255, 0.5)),
                    chill: 2.2,
                    hit_fx: Some(FxKind::FrostSpark),
                    ..Default::default()
                },
            );
        }
        GemId::IceNova => {
            game.sfx(SfxId::Frost);
            game.sfx(SfxId::Explosion);
            game.add_fx(FxKind::FrostNova, px, py, 0.0);
            game.fx_light(px, py, 80.0, rgba(120, 210, 255, 0.7), 0.4);
            let dmg = gem_dmg(game, 19.0, lvl);
            aoe_monsters(
                game,
                px,
                py,
                3.4,
                dmg,
                HitOpts {
                    chill: 2.6,
                    hit_fx: Some(FxKind::FrostSpark),
                    ..Default::default()
                },
            );
            game.shake(3.0);
        }
        GemId::Arc => {
            game.sfx(SfxId::Arc);
            let mut target: Option<usize> = None;
            let mut best = 1e9f32;
            for (mi, m) in game.monsters.iter().enumerate() {
                if m.dying >= 0.0 {
                    continue;
                }
                if dist(px, py, m.x, m.y) > 9.0 {
                    continue;
                }
                let d = dist(ax, ay, m.x, m.y);
                if d < best {
                    best = d;
                    target = Some(mi);
                }
            }
            let mut pts = vec![(px, py)];
            if let Some(t0) = target {
                let mut hitset: Vec<usize> = Vec::new();
                let mut cur = Some(t0);
                let dmg = gem_dmg(game, 13.0, lvl);
                for _ in 0..5 {
                    let Some(ci) = cur else { break };
                    let (cx, cy) = (game.monsters[ci].x, game.monsters[ci].y);
                    pts.push((cx, cy));
                    hitset.push(ci);
                    hit_monster(
                        game,
                        ci,
                        dmg,
                        HitOpts {
                            shock: 3.0,
                            hit_fx: Some(FxKind::ShockSpark),
                            ..Default::default()
                        },
                    );
                    let mut nxt = None;
                    let mut nb = 1e9f32;
                    for (mi, m) in game.monsters.iter().enumerate() {
                        if m.dying >= 0.0 || hitset.contains(&mi) {
                            continue;
                        }
                        let d = dist(cx, cy, m.x, m.y);
                        if d < 3.6 && d < nb {
                            nb = d;
                            nxt = Some(mi);
                        }
                    }
                    cur = nxt;
                }
            } else {
                pts.push((ax, ay));
                game.add_fx(FxKind::ShockSpark, ax, ay, 6.0);
            }
            let seed = (game.rng.f() * 1e9) as u32;
            game.effects.push(Effect::Arc {
                pts,
                t: 0.0,
                ttl: 0.22,
                seed,
            });
            game.fx_light(px, py, 60.0, rgba(255, 235, 130, 0.6), 0.2);
        }
        GemId::GroundSlam => {
            game.sfx(SfxId::Slam);
            game.add_fx(FxKind::SlamDust, px, py, 0.0);
            game.add_decal(DecalKind::Crack, px, py, 25.0);
            let dmg = gem_dmg(game, 30.0, lvl);
            aoe_monsters(
                game,
                px,
                py,
                2.9,
                dmg,
                HitOpts {
                    knock: 2.6,
                    stun: 0.55,
                    ..Default::default()
                },
            );
            game.shake(6.0);
            game.fx_light(px, py, 50.0, rgba(230, 170, 90, 0.4), 0.25);
        }
        GemId::Knives => {
            game.sfx(SfxId::Knives);
            let a0 = (ay - py).atan2(ax - px);
            let dmg = gem_dmg(game, 9.0, lvl);
            for i in -3..=3 {
                let a = a0 + i as f32 * 0.155;
                spawn_proj(
                    game,
                    ProjSpawn {
                        x: px + a.cos() * 0.5,
                        y: py + a.sin() * 0.5,
                        vx: a.cos() * 11.0,
                        vy: a.sin() * 11.0,
                        r: 0.22,
                        ttl: 0.62,
                        dmg,
                        pierce: 2,
                        friendly: true,
                        kind: ProjKind::Knife,
                        hit_fx: Some(FxKind::Spark),
                        ..Default::default()
                    },
                );
            }
        }
        GemId::Firestorm => {
            game.sfx(SfxId::Cast);
            for i in 0..12 {
                let jitter = game.rng.range(0.0, 0.08);
                game.add_timer(
                    i as f32 * 0.18 + jitter,
                    TimerEvent::FirestormMeteor { x: ax, y: ay, lvl },
                );
            }
        }
        GemId::BladeVortex => {
            game.sfx(SfxId::Knives);
            let ang = game.player.bv.as_ref().map(|b| b.ang).unwrap_or(0.0);
            let now = game.time;
            game.player.bv = Some(Bv {
                until: now + 6.0,
                lvl,
                tick_at: now,
                ang,
            });
            game.msg("BLADE VORTEX SURROUNDS YOU", hex("#b0e07a"));
        }
    }
}

/// The two deferred halves of firestorm: a meteor is announced, then lands.
pub fn run_timer(game: &mut Game, ev: TimerEvent) {
    match ev {
        TimerEvent::FirestormMeteor { x, y, lvl } => {
            let mx = x + game.rng.range(-1.8, 1.8);
            let my = y + game.rng.range(-1.8, 1.8);
            game.effects.push(Effect::Meteor {
                x: mx,
                y: my,
                t: 0.0,
                ttl: 0.38,
            });
            game.add_timer(0.38, TimerEvent::MeteorImpact { x: mx, y: my, lvl });
        }
        TimerEvent::MeteorImpact { x, y, lvl } => {
            game.sfx(SfxId::Meteor);
            game.add_fx(FxKind::Explosion, x, y, 0.0);
            game.add_decal(DecalKind::Scorch, x, y, 18.0);
            let dmg = gem_dmg(game, 13.0, lvl);
            let ign = gem_dmg(game, 4.0, lvl);
            aoe_monsters(
                game,
                x,
                y,
                1.1,
                dmg,
                HitOpts {
                    ignite: ign,
                    ..Default::default()
                },
            );
            game.fx_light(x, y, 46.0, rgba(255, 150, 60, 0.7), 0.3);
            game.shake(1.5);
        }
    }
}
