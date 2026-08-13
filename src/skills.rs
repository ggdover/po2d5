// ---------------------------------------------------------------------------
// skills.rs — skill gems (Path of Exile inspired), projectiles, damage,
// status ailments (ignite / chill / shock) and the loot drop pool.
// ---------------------------------------------------------------------------

use crate::entities::kill_monster;
use crate::sfx::Sfx;
use crate::sprites::{AnimId, FxKind, ProjKind, Sheets};
use crate::state::*;
use crate::util::*;
use macroquad::prelude::Color;

pub const NGEMS: usize = 9;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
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

pub const ALL_GEMS: [GemId; NGEMS] = [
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
    pub name: &'static str,
    pub icon: &'static str,
    pub color: &'static str,
    pub mana: f32,
    pub ct: f32,
    pub cd: f32,
    pub anim: AnimId,
    pub hit_frac: f32,
    pub no_drop: bool,
    #[allow(dead_code)]
    pub desc: &'static str,
}

pub fn gem_def(id: GemId) -> &'static GemDef {
    match id {
        GemId::Strike => &GemDef {
            name: "DEFAULT ATTACK",
            icon: "strike",
            color: "#c8cdd6",
            mana: 0.0,
            ct: 0.34,
            cd: 0.05,
            anim: AnimId::Melee,
            hit_frac: 0.5,
            no_drop: true,
            desc: "A RELIABLE SWING OF STEEL",
        },
        GemId::Fireball => &GemDef {
            name: "FIREBALL",
            icon: "fireball",
            color: "#ff6a3c",
            mana: 12.0,
            ct: 0.42,
            cd: 0.1,
            anim: AnimId::Cast,
            hit_frac: 0.6,
            no_drop: false,
            desc: "HURLS AN EXPLODING ORB OF FLAME",
        },
        GemId::Frostbolt => &GemDef {
            name: "FROSTBOLT",
            icon: "frostbolt",
            color: "#6ad8ff",
            mana: 9.0,
            ct: 0.38,
            cd: 0.12,
            anim: AnimId::Cast,
            hit_frac: 0.6,
            no_drop: false,
            desc: "A SLOW SHARD OF ICE THAT PIERCES AND CHILLS",
        },
        GemId::IceNova => &GemDef {
            name: "ICE NOVA",
            icon: "icenova",
            color: "#8ae8ff",
            mana: 15.0,
            ct: 0.5,
            cd: 1.1,
            anim: AnimId::Cast,
            hit_frac: 0.55,
            no_drop: false,
            desc: "A RING OF FROST ERUPTS AROUND YOU",
        },
        GemId::Arc => &GemDef {
            name: "ARC",
            icon: "arc",
            color: "#ffe66a",
            mana: 11.0,
            ct: 0.4,
            cd: 0.15,
            anim: AnimId::Cast,
            hit_frac: 0.55,
            no_drop: false,
            desc: "LIGHTNING CHAINS BETWEEN YOUR FOES",
        },
        GemId::GroundSlam => &GemDef {
            name: "GROUND SLAM",
            icon: "groundslam",
            color: "#e0784a",
            mana: 10.0,
            ct: 0.55,
            cd: 0.55,
            anim: AnimId::Slam,
            hit_frac: 0.58,
            no_drop: false,
            desc: "SHATTER THE EARTH AROUND YOU",
        },
        GemId::Knives => &GemDef {
            name: "ETHEREAL KNIVES",
            icon: "knives",
            color: "#8ae06a",
            mana: 11.0,
            ct: 0.36,
            cd: 0.3,
            anim: AnimId::Cast,
            hit_frac: 0.55,
            no_drop: false,
            desc: "FIRES A FAN OF SPECTRAL BLADES",
        },
        GemId::Firestorm => &GemDef {
            name: "FIRESTORM",
            icon: "firestorm",
            color: "#ff8a2a",
            mana: 22.0,
            ct: 0.6,
            cd: 3.6,
            anim: AnimId::Cast,
            hit_frac: 0.6,
            no_drop: false,
            desc: "CALLS A RAIN OF METEORS FROM THE SKY",
        },
        GemId::BladeVortex => &GemDef {
            name: "BLADE VORTEX",
            icon: "bladevortex",
            color: "#b0e07a",
            mana: 16.0,
            ct: 0.4,
            cd: 0.7,
            anim: AnimId::Cast,
            hit_frac: 0.5,
            no_drop: false,
            desc: "BLADES ORBIT YOU, SHREDDING ALL NEARBY",
        },
    }
}

pub fn gem_drop_pool() -> Vec<GemId> {
    ALL_GEMS
        .iter()
        .copied()
        .filter(|&id| !gem_def(id).no_drop)
        .collect()
}

pub fn gem_dmg(g: &Game, base: f32, lvl: u32) -> f32 {
    base * (1.0 + 0.18 * (lvl - 1) as f32) * (1.0 + 0.07 * (g.player.level - 1) as f32)
}

// ---------------------------------------------------------------------------
// firing a gem (the `fire` closures of the JS version)
// ---------------------------------------------------------------------------

pub fn fire_gem(g: &mut Game, sfx: &Sfx, id: GemId, lvl: u32, ax: f32, ay: f32) {
    let (px, py) = (g.player.x, g.player.y);
    match id {
        GemId::Strike => {
            sfx.swing();
            let dmg = gem_dmg(g, 13.0, lvl);
            melee_cone(
                g,
                sfx,
                ax,
                ay,
                1.7,
                1.25,
                dmg,
                HitOpts {
                    knock: 1.2,
                    ..Default::default()
                },
            );
        }
        GemId::Fireball => {
            sfx.fireball();
            let a = (ay - py).atan2(ax - px);
            let dmg = gem_dmg(g, 20.0, lvl);
            let boom = gem_dmg(g, 16.0, lvl);
            spawn_proj(
                g,
                Projectile {
                    x: px + a.cos() * 0.5,
                    y: py + a.sin() * 0.5,
                    vx: a.cos() * 8.5,
                    vy: a.sin() * 8.5,
                    r: 0.3,
                    t: 0.0,
                    ttl: 1.6,
                    dmg,
                    pierce: 0,
                    friendly: true,
                    kind: ProjKind::Fireball,
                    light: Some(Color::from_rgba(255, 150, 60, 153)),
                    chill: 0.0,
                    hit_fx: None,
                    boom: Some((boom, 1.4)),
                    hit_set: Vec::new(),
                },
            );
        }
        GemId::Frostbolt => {
            sfx.frost();
            let a = (ay - py).atan2(ax - px);
            let dmg = gem_dmg(g, 15.0, lvl);
            spawn_proj(
                g,
                Projectile {
                    x: px + a.cos() * 0.5,
                    y: py + a.sin() * 0.5,
                    vx: a.cos() * 5.2,
                    vy: a.sin() * 5.2,
                    r: 0.32,
                    t: 0.0,
                    ttl: 2.2,
                    dmg,
                    pierce: 99,
                    friendly: true,
                    kind: ProjKind::Frostbolt,
                    light: Some(Color::from_rgba(100, 200, 255, 128)),
                    chill: 2.2,
                    hit_fx: Some(FxKind::FrostSpark),
                    boom: None,
                    hit_set: Vec::new(),
                },
            );
        }
        GemId::IceNova => {
            sfx.frost();
            sfx.explosion();
            g.add_fx(FxKind::FrostNova, px, py, 0.0);
            g.fx_light(px, py, 80.0, Color::from_rgba(120, 210, 255, 179), 0.4);
            let dmg = gem_dmg(g, 19.0, lvl);
            aoe_monsters(
                g,
                sfx,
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
            g.shake(3.0);
        }
        GemId::Arc => {
            sfx.arc();
            let mut target: Option<usize> = None;
            let mut best = 1e9f32;
            for (i, m) in g.monsters.iter().enumerate() {
                if m.dying >= 0.0 {
                    continue;
                }
                if dist(px, py, m.x, m.y) > 9.0 {
                    continue;
                }
                let d = dist(ax, ay, m.x, m.y);
                if d < best {
                    best = d;
                    target = Some(i);
                }
            }
            let mut pts = vec![(px, py)];
            if let Some(first) = target {
                let dmg = gem_dmg(g, 13.0, lvl);
                let mut hitset: Vec<usize> = Vec::new();
                let mut cur = Some(first);
                let mut j = 0;
                while let Some(ci) = cur {
                    if j >= 5 {
                        break;
                    }
                    j += 1;
                    let (cx, cy) = (g.monsters[ci].x, g.monsters[ci].y);
                    pts.push((cx, cy));
                    hitset.push(ci);
                    hit_monster(
                        g,
                        sfx,
                        ci,
                        dmg,
                        HitOpts {
                            shock: 3.0,
                            hit_fx: Some(FxKind::ShockSpark),
                            ..Default::default()
                        },
                    );
                    let mut nxt: Option<usize> = None;
                    let mut nb = 1e9f32;
                    for (i, m) in g.monsters.iter().enumerate() {
                        if m.dying >= 0.0 || hitset.contains(&i) {
                            continue;
                        }
                        let d = dist(cx, cy, m.x, m.y);
                        if d < 3.6 && d < nb {
                            nb = d;
                            nxt = Some(i);
                        }
                    }
                    cur = nxt;
                }
            } else {
                pts.push((ax, ay));
                g.add_fx(FxKind::ShockSpark, ax, ay, 6.0);
            }
            let seed = (g.rng.f() * 1e9) as u32;
            g.effects.push(Effect::Arc {
                pts,
                t: 0.0,
                ttl: 0.22,
                seed,
            });
            g.fx_light(px, py, 60.0, Color::from_rgba(255, 235, 130, 153), 0.2);
        }
        GemId::GroundSlam => {
            sfx.slam();
            g.add_fx(FxKind::SlamDust, px, py, 0.0);
            g.add_decal(DecalKind::Crack, px, py, 25.0);
            let dmg = gem_dmg(g, 30.0, lvl);
            aoe_monsters(
                g,
                sfx,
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
            g.shake(6.0);
            g.fx_light(px, py, 50.0, Color::from_rgba(230, 170, 90, 102), 0.25);
        }
        GemId::Knives => {
            sfx.knives();
            let a0 = (ay - py).atan2(ax - px);
            let dmg = gem_dmg(g, 9.0, lvl);
            for i in -3..=3 {
                let a = a0 + i as f32 * 0.155;
                spawn_proj(
                    g,
                    Projectile {
                        x: px + a.cos() * 0.5,
                        y: py + a.sin() * 0.5,
                        vx: a.cos() * 11.0,
                        vy: a.sin() * 11.0,
                        r: 0.22,
                        t: 0.0,
                        ttl: 0.62,
                        dmg,
                        pierce: 2,
                        friendly: true,
                        kind: ProjKind::Knife,
                        light: None,
                        chill: 0.0,
                        hit_fx: Some(FxKind::Spark),
                        boom: None,
                        hit_set: Vec::new(),
                    },
                );
            }
        }
        GemId::Firestorm => {
            sfx.cast();
            for i in 0..12 {
                let delay = i as f64 * 0.18 + g.rng.range(0.0, 0.08) as f64;
                g.add_timer(delay, TimerEvent::FirestormMeteor { x: ax, y: ay, lvl });
            }
        }
        GemId::BladeVortex => {
            sfx.knives();
            let ang = g.player.bv.as_ref().map(|b| b.ang).unwrap_or(0.0);
            g.player.bv = Some(Bv {
                until: g.time + 6.0,
                lvl,
                tick_at: g.time,
                ang,
            });
            g.msg("BLADE VORTEX SURROUNDS YOU", col(hex("#b0e07a")));
        }
    }
}

pub fn fire_timer(g: &mut Game, sfx: &Sfx, ev: TimerEvent) {
    match ev {
        TimerEvent::FirestormMeteor { x, y, lvl } => {
            let mx = x + g.rng.range(-1.8, 1.8);
            let my = y + g.rng.range(-1.8, 1.8);
            g.effects.push(Effect::Meteor {
                x: mx,
                y: my,
                t: 0.0,
                ttl: 0.38,
            });
            g.add_timer(0.38, TimerEvent::MeteorImpact { x: mx, y: my, lvl });
        }
        TimerEvent::MeteorImpact { x, y, lvl } => {
            sfx.meteor();
            g.add_fx(FxKind::Explosion, x, y, 0.0);
            g.add_decal(DecalKind::Scorch, x, y, 18.0);
            let dmg = gem_dmg(g, 13.0, lvl);
            let ignite = gem_dmg(g, 4.0, lvl);
            aoe_monsters(
                g,
                sfx,
                x,
                y,
                1.1,
                dmg,
                HitOpts {
                    ignite,
                    ..Default::default()
                },
            );
            g.fx_light(x, y, 46.0, Color::from_rgba(255, 150, 60, 179), 0.3);
            g.shake(1.5);
        }
    }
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
    g: &mut Game,
    sfx: &Sfx,
    ax: f32,
    ay: f32,
    range: f32,
    half_arc: f32,
    dmg: f32,
    opts: HitOpts,
) {
    let (px, py) = (g.player.x, g.player.y);
    let a0 = (ay - py).atan2(ax - px);
    let mut hit_any = false;
    for i in 0..g.monsters.len() {
        let m = &g.monsters[i];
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
        hit_monster(g, sfx, i, dmg, opts);
        hit_any = true;
    }
    if hit_any {
        sfx.hit();
    }
}

pub fn aoe_monsters(g: &mut Game, sfx: &Sfx, x: f32, y: f32, r: f32, dmg: f32, opts: HitOpts) {
    for i in 0..g.monsters.len() {
        let m = &g.monsters[i];
        if m.dying >= 0.0 {
            continue;
        }
        if dist(x, y, m.x, m.y) <= r + m.size {
            let mut o = opts;
            if opts.knock > 0.0 {
                let nv = norm(m.x - x, m.y - y);
                o.knock_vec = Some((nv.0 * opts.knock, nv.1 * opts.knock));
            }
            hit_monster(g, sfx, i, dmg, o);
        }
    }
}

pub fn fireball_boom(g: &mut Game, sfx: &Sfx, x: f32, y: f32, dmg: f32, r: f32) {
    sfx.explosion();
    g.add_fx(FxKind::Explosion, x, y, 4.0);
    g.add_decal(DecalKind::Scorch, x, y, 20.0);
    aoe_monsters(
        g,
        sfx,
        x,
        y,
        r,
        dmg,
        HitOpts {
            ignite: dmg * 0.25,
            ..Default::default()
        },
    );
    g.fx_light(x, y, 60.0, Color::from_rgba(255, 150, 60, 204), 0.35);
    g.shake(2.5);
}

pub fn hit_monster(g: &mut Game, sfx: &Sfx, idx: usize, mut dmg: f32, opts: HitOpts) {
    if g.monsters[idx].dying >= 0.0 {
        return;
    }
    let crit = g.rng.chance(0.1);
    if g.monsters[idx].shock > 0.0 {
        dmg *= 1.35;
    }
    if crit {
        dmg *= 1.8;
    }
    let dmg = dmg.round().max(1.0);
    let (mx, my) = (g.monsters[idx].x, g.monsters[idx].y);
    {
        let m = &mut g.monsters[idx];
        m.hp -= dmg;
        m.flash = 0.13;
        m.aggroed = true;
    }
    g.add_text(
        mx,
        my,
        &format!("{}", dmg as i64),
        if crit {
            col(hex("#ffd24a"))
        } else {
            col(hex("#e8e0c8"))
        },
        crit,
    );
    let fx = opts.hit_fx.unwrap_or(FxKind::Blood);
    let jx = g.rng.range(-0.15, 0.15);
    let jy = g.rng.range(-0.15, 0.15);
    g.add_fx(fx, mx + jx, my + jy, 12.0);
    {
        let m = &mut g.monsters[idx];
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
    }
    if let Some((kx, ky)) = opts.knock_vec {
        let m = &mut g.monsters[idx];
        m.kx += kx * 3.0;
        m.ky += ky * 3.0;
    } else if opts.knock > 0.0 {
        let nv = norm(mx - g.player.x, my - g.player.y);
        let m = &mut g.monsters[idx];
        m.kx += nv.0 * opts.knock * 3.0;
        m.ky += nv.1 * opts.knock * 3.0;
    }
    if g.monsters[idx].hp <= 0.0 {
        kill_monster(g, sfx, idx);
    }
}

// ---------------------------------------------------------------------------
// projectiles
// ---------------------------------------------------------------------------

pub fn spawn_proj(g: &mut Game, p: Projectile) {
    g.projectiles.push(p);
}

pub fn update_projectiles(g: &mut Game, sfx: &Sfx, dt: f32) {
    let mut i = 0;
    while i < g.projectiles.len() {
        {
            let p = &mut g.projectiles[i];
            p.t += dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
        }
        let (x, y, t, ttl, r, friendly, dmg) = {
            let p = &g.projectiles[i];
            (p.x, p.y, p.t, p.ttl, p.r, p.friendly, p.dmg)
        };
        let mut dead = false;
        if t >= ttl || g.world.blocked(x, y, 0.05) {
            if let Some((bd, br)) = g.projectiles[i].boom {
                fireball_boom(g, sfx, x, y, bd, br);
            }
            dead = true;
        } else if friendly {
            for mi in 0..g.monsters.len() {
                {
                    let m = &g.monsters[mi];
                    if m.dying >= 0.0 || g.projectiles[i].hit_set.contains(&m.id) {
                        continue;
                    }
                    if dist(x, y, m.x, m.y) >= r + m.size {
                        continue;
                    }
                }
                let (chill, hit_fx, boom, id) = {
                    let p = &g.projectiles[i];
                    (p.chill, p.hit_fx, p.boom, g.monsters[mi].id)
                };
                g.projectiles[i].hit_set.push(id);
                hit_monster(
                    g,
                    sfx,
                    mi,
                    dmg,
                    HitOpts {
                        chill,
                        hit_fx,
                        ..Default::default()
                    },
                );
                if let Some((bd, br)) = boom {
                    fireball_boom(g, sfx, x, y, bd, br);
                    dead = true;
                    break;
                }
                if g.projectiles[i].pierce > 0 {
                    g.projectiles[i].pierce -= 1;
                } else {
                    dead = true;
                    break;
                }
            }
        } else {
            let (plx, ply, plr, plhp) = (g.player.x, g.player.y, g.player.r, g.player.hp);
            if plhp > 0.0 && dist(x, y, plx, ply) < r + plr {
                crate::entities::damage_player(g, sfx, dmg);
                dead = true;
            }
        }
        if dead {
            g.projectiles.remove(i);
        } else {
            i += 1;
        }
    }
}

// ---------------------------------------------------------------------------
// effects list upkeep
// ---------------------------------------------------------------------------

pub fn update_effects(g: &mut Game, sheets: &Sheets, dt: f32) {
    let mut i = 0;
    while i < g.effects.len() {
        let done = match &mut g.effects[i] {
            Effect::Sheet { fx, t, .. } => {
                *t += dt;
                let a = sheets.fx(*fx).anim(AnimId::A).unwrap();
                *t * a.fps >= a.frames as f32
            }
            Effect::Arc { t, ttl, .. }
            | Effect::Meteor { t, ttl, .. }
            | Effect::LevelUp { t, ttl, .. } => {
                *t += dt;
                *t >= *ttl
            }
        };
        if done {
            g.effects.remove(i);
        } else {
            i += 1;
        }
    }
}
