// ---------------------------------------------------------------------------
// entities.rs — the exile (player), monsters + AI, rares, XP and loot drops
// ---------------------------------------------------------------------------

use crate::sfx::Sfx;
use crate::skills::*;
use crate::sprites::{AnimId, FxKind, ProjKind, Sheets};
use crate::state::*;
use crate::util::*;
use macroquad::prelude::Color;

pub const SLOT_LABELS: [&str; 9] = ["LMB", "RMB", "Q", "E", "R", "F", "1", "2", "3"];

pub fn xp_for(l: u32) -> f32 {
    (35.0 * (l as f32).powf(1.35)).round()
}

pub fn new_player() -> Player {
    let mut slots: [Option<Slot>; 9] = Default::default();
    slots[0] = Some(Slot {
        id: GemId::Strike,
        lvl: 1,
    });
    let mut gems = [0u32; NGEMS];
    gems[GemId::Strike as usize] = 1;
    Player {
        x: crate::world::MAP_W as f32 / 2.0,
        y: crate::world::MAP_H as f32 / 2.0,
        r: 0.35,
        hp_max: 110.0,
        hp: 110.0,
        mana_max: 70.0,
        mana: 70.0,
        level: 1,
        xp: 0.0,
        speed: 4.3,
        aim: 0.0,
        dir: 2,
        anim: AnimId::Idle,
        anim_t: 0.0,
        anim_dur: 1.0,
        lock: 0.0,
        cast: None,
        dash: 0.0,
        dash_cd: 0.0,
        dvx: 0.0,
        dvy: 0.0,
        iframes: 0.0,
        hurt_t: 0.0,
        slots,
        gems,
        cds: [0.0; NGEMS],
        bv: None,
        trail: Vec::new(),
        run_t: 0.0,
    }
}

pub fn add_gem(g: &mut Game, sfx: &Sfx, id: GemId) {
    let gem = gem_def(id);
    let gcol = col(hex(gem.color));
    if g.player.gems[id as usize] > 0 {
        g.player.gems[id as usize] += 1;
        let lvl = g.player.gems[id as usize];
        for s in g.player.slots.iter_mut().flatten() {
            if s.id == id {
                s.lvl = lvl;
            }
        }
        g.msg(&format!("{} RISES TO LEVEL {}", gem.name, lvl), gcol);
    } else {
        g.player.gems[id as usize] = 1;
        let mut placed: i32 = -1;
        for i in 1..g.player.slots.len() {
            if g.player.slots[i].is_none() {
                g.player.slots[i] = Some(Slot { id, lvl: 1 });
                placed = i as i32;
                break;
            }
        }
        let suffix = if placed >= 0 {
            format!(" ({})", SLOT_LABELS[placed as usize])
        } else {
            String::new()
        };
        g.msg(&format!("GEM ACQUIRED: {}{}", gem.name, suffix), gcol);
    }
    sfx.gem();
}

pub fn grant_xp(g: &mut Game, sfx: &Sfx, n: f32) {
    g.player.xp += n;
    while g.player.xp >= xp_for(g.player.level) {
        g.player.xp -= xp_for(g.player.level);
        g.player.level += 1;
        g.player.hp_max += 14.0;
        g.player.mana_max += 7.0;
        g.player.hp = g.player.hp_max;
        g.player.mana = g.player.mana_max;
        sfx.levelup();
        let lvl = g.player.level;
        g.msg(&format!("YOU ARE NOW LEVEL {}", lvl), col(hex("#ffd24a")));
        let (px, py) = (g.player.x, g.player.y);
        g.effects.push(Effect::LevelUp {
            x: px,
            y: py,
            t: 0.0,
            ttl: 0.9,
        });
        g.fx_light(px, py, 90.0, Color::from_rgba(255, 215, 120, 204), 0.8);
    }
}

pub fn damage_player(g: &mut Game, sfx: &Sfx, dmg: f32) {
    if g.player.iframes > 0.0 || g.player.hp <= 0.0 {
        return;
    }
    g.player.hp -= dmg;
    g.player.iframes = 0.45;
    g.player.hurt_t = 0.4;
    sfx.hurt();
    g.shake(3.0);
    let (px, py) = (g.player.x, g.player.y);
    g.add_fx(FxKind::Blood, px, py, 12.0);
    if g.player.hp <= 0.0 {
        g.player.hp = 0.0;
        sfx.die();
        g.add_decal(DecalKind::Blood, px, py, 60.0);
        g.state = GameState::Dead;
    }
}

// ---------------------------------------------------------------------------
// monsters
// ---------------------------------------------------------------------------

pub fn mdef(kind: MonsterKind) -> &'static MDef {
    match kind {
        MonsterKind::Zombie => &MDef {
            hp: 34.0,
            dmg: 9.0,
            spd: 1.15,
            aggro: 9.0,
            atk_range: 1.05,
            atk_cd: 1.5,
            xp: 9.0,
            size: 0.4,
            ranged: None,
            kite: 0.0,
            pspd: 0.0,
            caster: false,
            exploder: false,
        },
        MonsterKind::Skeleton => &MDef {
            hp: 24.0,
            dmg: 7.0,
            spd: 2.3,
            aggro: 10.0,
            atk_range: 1.1,
            atk_cd: 1.1,
            xp: 8.0,
            size: 0.38,
            ranged: None,
            kite: 0.0,
            pspd: 0.0,
            caster: false,
            exploder: false,
        },
        MonsterKind::Archer => &MDef {
            hp: 18.0,
            dmg: 6.0,
            spd: 1.9,
            aggro: 11.0,
            atk_range: 6.5,
            atk_cd: 1.9,
            xp: 8.0,
            size: 0.38,
            ranged: Some(ProjKind::Arrow),
            kite: 4.2,
            pspd: 9.0,
            caster: false,
            exploder: false,
        },
        MonsterKind::Cultist => &MDef {
            hp: 30.0,
            dmg: 11.0,
            spd: 1.5,
            aggro: 11.0,
            atk_range: 7.0,
            atk_cd: 2.5,
            xp: 12.0,
            size: 0.4,
            ranged: Some(ProjKind::Cultbolt),
            kite: 3.2,
            pspd: 5.5,
            caster: true,
            exploder: false,
        },
        MonsterKind::Bloater => &MDef {
            hp: 16.0,
            dmg: 26.0,
            spd: 2.7,
            aggro: 12.0,
            atk_range: 0.9,
            atk_cd: 9.0,
            xp: 7.0,
            size: 0.45,
            ranged: None,
            kite: 0.0,
            pspd: 0.0,
            caster: false,
            exploder: true,
        },
    }
}

const RARE_PRE: [&str; 10] = [
    "GRUK", "MOR", "VAAL", "KOR", "ASH", "THUL", "BREK", "NUL", "OROK", "ZUL",
];
const RARE_SUF: [&str; 10] = [
    "THE UNDYING",
    "FLESHRENDER",
    "OF THE ABYSS",
    "GRAVEBORN",
    "THE HOLLOW",
    "ASHBRINGER",
    "THE MAD",
    "SOULTAKER",
    "CORPSEMAKER",
    "THE WRETCHED",
];

fn monster_hp_scale(g: &Game) -> f32 {
    1.0 + 0.16 * (g.player.level - 1) as f32
}

pub fn spawn_monster(g: &mut Game, kind: MonsterKind, x: f32, y: f32, rare: bool) {
    let def = mdef(kind);
    let hp = (def.hp * monster_hp_scale(g) * if rare { 4.5 } else { 1.0 }).round();
    let name = if rare {
        Some(format!(
            "{} {}",
            g.rng.pick(&RARE_PRE),
            g.rng.pick(&RARE_SUF)
        ))
    } else {
        None
    };
    let rare_col = if rare {
        col(hex(*g.rng.pick(&["#ffd24a", "#7fb8ff", "#c86bff"])))
    } else {
        Color::from_rgba(255, 255, 255, 255)
    };
    let id = g.next_monster_id;
    g.next_monster_id += 1;
    let m = Monster {
        id,
        kind,
        x,
        y,
        r: def.size,
        hp,
        hp_max: hp,
        dmg: def.dmg * if rare { 1.6 } else { 1.0 },
        spd: def.spd * g.rng.range(0.9, 1.1),
        size: def.size * if rare { 1.35 } else { 1.0 },
        scale: if rare { 1.35 } else { 1.0 },
        rare,
        name,
        rare_col,
        anim: AnimId::Idle,
        anim_t: g.rng.range(0.0, 9.0),
        atk_t: -1.0,
        struck: false,
        cd: g.rng.range(0.0, 1.0),
        flash: 0.0,
        chill: 0.0,
        shock: 0.0,
        ignite: 0.0,
        ignite_dps: 0.0,
        ignite_tick: 0.0,
        stun: 0.0,
        kx: 0.0,
        ky: 0.0,
        dying: -1.0,
        aggroed: false,
        dir: g.rng.randi(0, 7) as usize,
        wander_a: g.rng.range(0.0, TAU32),
        wander_t: g.rng.range(1.0, 3.0),
        wander_move: false,
    };
    g.monsters.push(m);
}

pub fn spawn_pack(g: &mut Game, cx: f32, cy: f32, deep: bool) {
    let kind = *g
        .rng
        .pick(&["zombies", "skeletons", "archers", "cultist", "bloaters"]);
    let mut list: Vec<MonsterKind> = Vec::new();
    match kind {
        "zombies" => {
            for _ in 0..g.rng.randi(4, 7) {
                list.push(MonsterKind::Zombie);
            }
        }
        "skeletons" => {
            for _ in 0..g.rng.randi(3, 5) {
                list.push(MonsterKind::Skeleton);
            }
        }
        "archers" => {
            for _ in 0..g.rng.randi(2, 3) {
                list.push(MonsterKind::Archer);
            }
            for _ in 0..2 {
                list.push(MonsterKind::Skeleton);
            }
        }
        "cultist" => {
            for _ in 0..g.rng.randi(1, 2) {
                list.push(MonsterKind::Cultist);
            }
            for _ in 0..3 {
                list.push(MonsterKind::Zombie);
            }
        }
        _ => {
            for _ in 0..g.rng.randi(3, 6) {
                list.push(MonsterKind::Bloater);
            }
        }
    }
    let rare_idx: i32 = if g.rng.chance(if deep { 0.22 } else { 0.12 }) {
        g.rng.randi(0, list.len() as i32 - 1)
    } else {
        -1
    };
    for (i, &t) in list.iter().enumerate() {
        let mut x = cx + g.rng.range(-1.8, 1.8);
        let mut y = cy + g.rng.range(-1.8, 1.8);
        let mut tries = 0;
        while g.world.blocked(x, y, 0.4) && tries < 20 {
            tries += 1;
            x = cx + g.rng.range(-2.5, 2.5);
            y = cy + g.rng.range(-2.5, 2.5);
        }
        if tries >= 20 {
            continue;
        }
        spawn_monster(
            g,
            t,
            x,
            y,
            i as i32 == rare_idx && t != MonsterKind::Bloater,
        );
    }
}

pub fn kill_monster(g: &mut Game, sfx: &Sfx, idx: usize) {
    if g.monsters[idx].dying >= 0.0 {
        return;
    }
    g.monsters[idx].dying = 0.0;
    g.kills += 1;
    sfx.mdie();
    let def = mdef(g.monsters[idx].kind);
    let rare = g.monsters[idx].rare;
    let (mx, my, mdmg) = (g.monsters[idx].x, g.monsters[idx].y, g.monsters[idx].dmg);
    grant_xp(g, sfx, def.xp * if rare { 5.0 } else { 1.0 });
    g.add_decal(DecalKind::Blood, mx, my, 45.0);
    for _ in 0..7 {
        let p = Particle {
            x: mx,
            y: my,
            z: 8.0,
            vx: g.rng.range(-2.0, 2.0),
            vy: g.rng.range(-2.0, 2.0),
            vz: g.rng.range(2.0, 7.0),
            grav: 22.0,
            col: col(hex(*g.rng.pick(&["#a02828", "#6e1a1a", "#4a1212"]))),
            ttl: g.rng.range(0.4, 0.8),
            size: g.rng.randi(1, 2) as f32,
            glow: false,
        };
        g.particles.push(p);
    }
    if def.exploder {
        fireball_boom(g, sfx, mx, my, 12.0, 1.5);
        if dist(mx, my, g.player.x, g.player.y) < 1.5 + g.player.r {
            damage_player(g, sfx, mdmg);
        }
        aoe_monsters(g, sfx, mx, my, 1.5, 14.0, HitOpts::default());
    }
    drop_loot(g, idx);
    if rare {
        let name = g.monsters[idx].name.clone().unwrap_or_default();
        let rc = g.monsters[idx].rare_col;
        g.msg(&format!("{} HAS BEEN SLAIN", name), rc);
    }
}

fn drop_loot(g: &mut Game, idx: usize) {
    let (mx, my, rare) = (g.monsters[idx].x, g.monsters[idx].y, g.monsters[idx].rare);
    if rare || g.rng.chance(0.045) {
        let x = mx + g.rng.range(-0.4, 0.4);
        let y = my + g.rng.range(-0.4, 0.4);
        drop_gem(g, x, y);
    }
    if rare && g.rng.chance(0.5) {
        let x = mx + g.rng.range(-0.7, 0.7);
        let y = my + g.rng.range(-0.7, 0.7);
        drop_gem(g, x, y);
    }
    if g.rng.chance(if rare { 0.9 } else { 0.13 }) {
        let x = mx + g.rng.range(-0.5, 0.5);
        let y = my + g.rng.range(-0.5, 0.5);
        g.drops.push(DropItem {
            kind: DropKind::HpOrb,
            x,
            y,
            t: 0.0,
        });
    }
    if g.rng.chance(if rare { 0.9 } else { 0.11 }) {
        let x = mx + g.rng.range(-0.5, 0.5);
        let y = my + g.rng.range(-0.5, 0.5);
        g.drops.push(DropItem {
            kind: DropKind::MpOrb,
            x,
            y,
            t: 0.0,
        });
    }
}

fn drop_gem(g: &mut Game, x: f32, y: f32) {
    // weight unowned gems 3x so builds diversify, like finding new tech
    let mut weighted: Vec<GemId> = Vec::new();
    for id in gem_drop_pool() {
        let w = if g.player.gems[id as usize] > 0 { 1 } else { 3 };
        for _ in 0..w {
            weighted.push(id);
        }
    }
    let id = *g.rng.pick(&weighted);
    g.drops.push(DropItem {
        kind: DropKind::Gem(id),
        x,
        y,
        t: 0.0,
    });
}

// ---------------------------------------------------------------------------
// monster update
// ---------------------------------------------------------------------------

fn update_monster(g: &mut Game, sheets: &Sheets, sfx: &Sfx, idx: usize, dt: f32) {
    if g.monsters[idx].dying >= 0.0 {
        g.monsters[idx].dying += dt;
        return;
    }
    {
        let m = &mut g.monsters[idx];
        m.flash = (m.flash - dt).max(0.0);
        m.chill = (m.chill - dt).max(0.0);
        m.shock = (m.shock - dt).max(0.0);
        m.stun = (m.stun - dt).max(0.0);
        m.anim_t += dt;
    }

    // ignite damage-over-time
    if g.monsters[idx].ignite > 0.0 {
        let tick = {
            let m = &mut g.monsters[idx];
            m.ignite -= dt;
            m.ignite_tick -= dt;
            m.ignite_tick <= 0.0
        };
        if tick {
            let (mx, my, half_dps) = {
                let m = &mut g.monsters[idx];
                m.ignite_tick = 0.5;
                m.hp -= m.ignite_dps * 0.5;
                (m.x, m.y, m.ignite_dps * 0.5)
            };
            g.add_text(
                mx,
                my,
                &format!("{}", half_dps.round() as i64),
                col(hex("#ff9a3c")),
                false,
            );
            if g.monsters[idx].hp <= 0.0 {
                kill_monster(g, sfx, idx);
                return;
            }
        }
    }

    // knockback decay
    {
        let m = &mut g.monsters[idx];
        if m.kx.abs() > 0.05 || m.ky.abs() > 0.05 {
            let (mut x, mut y) = (m.x, m.y);
            let (kx, ky, r) = (m.kx, m.ky, m.r);
            g.world.try_move(&mut x, &mut y, r, kx * dt, ky * dt);
            let m = &mut g.monsters[idx];
            m.x = x;
            m.y = y;
            m.kx *= 0.002f32.powf(dt);
            m.ky *= 0.002f32.powf(dt);
        }
    }

    if g.monsters[idx].stun > 0.0 || g.player.hp <= 0.0 {
        if g.monsters[idx].atk_t < 0.0 {
            g.monsters[idx].anim = AnimId::Idle;
        }
        return;
    }

    let (px, py) = (g.player.x, g.player.y);
    let (mx, my) = (g.monsters[idx].x, g.monsters[idx].y);
    let d = dist(mx, my, px, py);
    let def = mdef(g.monsters[idx].kind);
    if !g.monsters[idx].aggroed && d < def.aggro {
        g.monsters[idx].aggroed = true;
    }

    let speed_mul = if g.monsters[idx].chill > 0.0 { 0.45 } else { 1.0 };
    let wa = (py - my).atan2(px - mx);

    // mid-attack: resolve damage/projectile at strike frame
    if g.monsters[idx].atk_t >= 0.0 {
        g.monsters[idx].atk_t += dt;
        let sheet = monster_sheet(sheets, g.monsters[idx].kind);
        let (_, a_def) = sheet.anim_or_idle(g.monsters[idx].anim);
        let dur = a_def.frames as f32 / a_def.fps;
        if !g.monsters[idx].struck && g.monsters[idx].atk_t >= dur * 0.55 {
            g.monsters[idx].struck = true;
            let mdmg = g.monsters[idx].dmg;
            if let Some(pk) = def.ranged {
                sfx.shoot();
                let aim = (py - my).atan2(px - mx);
                spawn_proj(
                    g,
                    Projectile {
                        x: mx + aim.cos() * 0.5,
                        y: my + aim.sin() * 0.5,
                        vx: aim.cos() * def.pspd,
                        vy: aim.sin() * def.pspd,
                        r: 0.25,
                        t: 0.0,
                        ttl: 2.2,
                        dmg: mdmg.round(),
                        pierce: 0,
                        friendly: false,
                        kind: pk,
                        light: if def.caster {
                            Some(Color::from_rgba(180, 100, 255, 128))
                        } else {
                            None
                        },
                        chill: 0.0,
                        hit_fx: None,
                        boom: None,
                        hit_set: Vec::new(),
                    },
                );
            } else if d < def.atk_range + 0.5 {
                damage_player(g, sfx, mdmg.round());
            }
        }
        if g.monsters[idx].atk_t >= dur {
            let m = &mut g.monsters[idx];
            m.atk_t = -1.0;
            m.struck = false;
            m.anim = AnimId::Idle;
        } else {
            return;
        }
    }

    if g.monsters[idx].aggroed {
        g.monsters[idx].dir = dir_index(wa);
        if def.exploder && d < 0.95 {
            kill_monster(g, sfx, idx);
            return;
        }

        let want_attack = if def.ranged.is_some() {
            d < def.atk_range && d > (def.kite - 1.0)
        } else {
            d < def.atk_range
        };
        g.monsters[idx].cd -= dt;
        if want_attack && g.monsters[idx].cd <= 0.0 && !def.exploder {
            let jitter = g.rng.range(0.9, 1.2);
            let m = &mut g.monsters[idx];
            m.cd = def.atk_cd * jitter;
            m.anim = if def.caster { AnimId::Cast } else { AnimId::Attack };
            m.atk_t = 0.0;
            m.struck = false;
            m.anim_t = 0.0;
            return;
        }

        // movement: chase, or kite away if ranged and too close
        let mut mvx = wa.cos();
        let mut mvy = wa.sin();
        if def.ranged.is_some() && d < def.kite {
            mvx = -mvx;
            mvy = -mvy;
        } else if def.ranged.is_some() && d < def.atk_range {
            mvx = 0.0;
            mvy = 0.0;
        }

        // separation from other monsters
        let mut sx = 0.0;
        let mut sy = 0.0;
        for oi in 0..g.monsters.len() {
            if oi == idx || g.monsters[oi].dying >= 0.0 {
                continue;
            }
            let o = &g.monsters[oi];
            let dd = dist(mx, my, o.x, o.y);
            if dd < 0.8 && dd > 0.001 {
                sx += (mx - o.x) / dd;
                sy += (my - o.y) / dd;
            }
        }
        mvx += sx * 0.5;
        mvy += sy * 0.5;
        let nv = norm(mvx, mvy);
        if nv.0 != 0.0 || nv.1 != 0.0 {
            let (spd, r) = (g.monsters[idx].spd, g.monsters[idx].r);
            let (mut x, mut y) = (mx, my);
            g.world.try_move(
                &mut x,
                &mut y,
                r,
                nv.0 * spd * speed_mul * dt,
                nv.1 * spd * speed_mul * dt,
            );
            let m = &mut g.monsters[idx];
            m.x = x;
            m.y = y;
            m.anim = AnimId::Run;
        } else {
            g.monsters[idx].anim = AnimId::Idle;
        }
    } else {
        // aimless wandering
        g.monsters[idx].wander_t -= dt;
        if g.monsters[idx].wander_t <= 0.0 {
            let wt = g.rng.range(1.5, 4.0);
            let waa = g.rng.range(0.0, TAU32);
            let mv = g.rng.chance(0.5);
            let m = &mut g.monsters[idx];
            m.wander_t = wt;
            m.wander_a = waa;
            m.wander_move = mv;
        }
        if g.monsters[idx].wander_move {
            let (spd, r, waa) = (
                g.monsters[idx].spd,
                g.monsters[idx].r,
                g.monsters[idx].wander_a,
            );
            let (mut x, mut y) = (mx, my);
            g.world
                .try_move(&mut x, &mut y, r, waa.cos() * spd * 0.3 * dt, waa.sin() * spd * 0.3 * dt);
            let m = &mut g.monsters[idx];
            m.x = x;
            m.y = y;
            m.dir = dir_index(waa);
            m.anim = AnimId::Run;
        } else {
            g.monsters[idx].anim = AnimId::Idle;
        }
    }
}

pub fn monster_sheet(sheets: &Sheets, kind: MonsterKind) -> &crate::sprites::Sheet {
    match kind {
        MonsterKind::Zombie => &sheets.zombie,
        MonsterKind::Skeleton => &sheets.skeleton,
        MonsterKind::Archer => &sheets.archer,
        MonsterKind::Cultist => &sheets.cultist,
        MonsterKind::Bloater => &sheets.bloater,
    }
}

pub fn update_monsters(g: &mut Game, sheets: &Sheets, sfx: &Sfx, dt: f32) {
    for i in 0..g.monsters.len() {
        update_monster(g, sheets, sfx, i, dt);
    }
    g.monsters.retain(|m| m.dying < 0.5);
}
