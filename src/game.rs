// ---------------------------------------------------------------------------
// game.rs — simulation step, isometric rendering, dynamic lighting and UI.
// The render half draws onto a 480x270 CPU canvas exactly the way the JS drew
// onto its 2d context; main.rs hands that buffer to Bevy as a texture.
// ---------------------------------------------------------------------------

use crate::atlas::{self, biome, gen_atlas, make_level, Biome};
use crate::canvas::Canvas;
use crate::entities::*;
use crate::items::*;
use crate::sfx::SfxId;
use crate::skills::*;
use crate::sprites::*;
use crate::state::*;
use crate::ui::{self, Ui};
use crate::util::*;
use crate::world::{
    edge_prop, gen_biome_world, gen_world, is_solid, nearest_open, try_move, Cell,
};

// --- input ------------------------------------------------------------------

#[derive(Default, Clone)]
pub struct Input {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub space: bool,
    /// q e f c 1 2 3 — the seven keyed gem slots
    pub slot_keys: [bool; 7],
    pub mx: f32,
    pub my: f32,
    pub mb: [bool; 3],
    pub click: [bool; 3],
    /// A button that was spent on the title screen or on a menu row stays
    /// spent until it is released — the JS only ever set `mb` from a fresh
    /// `mousedown`, so holding the button down does not roll into an attack.
    pub swallow: [bool; 3],
    pub g: bool,
    /// r — the inventory
    pub r_key: bool,
    /// t — the passive tree
    pub t: bool,
    /// p — the character sheet
    pub p: bool,
    pub esc: bool,
    pub enter: bool,
    /// m — the area map
    pub m: bool,
    /// n — mute
    pub n: bool,
}

impl Input {
    pub fn clear_held(&mut self) {
        self.up = false;
        self.down = false;
        self.left = false;
        self.right = false;
        self.space = false;
        self.slot_keys = [false; 7];
        self.mb = [false; 3];
        self.swallow = [true; 3];
    }

    pub fn spend(&mut self, button: usize) {
        self.mb[button] = false;
        self.swallow[button] = true;
    }
}

pub fn mouse_world(game: &Game, input: &Input) -> (f32, f32) {
    let sx = input.mx + game.cam.x - VIEW_WF / 2.0;
    let sy = input.my + game.cam.y - VIEW_HF / 2.0;
    (s2wx(sx, sy), s2wy(sx, sy))
}

// --- game setup ---------------------------------------------------------------

pub fn new_game(sheets: &Sheets, demo: bool) -> Game {
    let mut rng = Rng::from_clock();
    let world = gen_world(&mut rng, sheets);
    let mut player = new_player();
    player.x = world.w as f32 / 2.0;
    player.y = world.h as f32 / 2.0;
    let atlas = gen_atlas(&mut rng);
    let cam = Cam {
        x: w2sx(player.x, player.y),
        y: w2sy(player.x, player.y),
        shake: 0.0,
    };
    Game {
        state: GameState::Title,
        time: 0.0,
        monsters: Vec::new(),
        projectiles: Vec::new(),
        effects: Vec::new(),
        decals: Vec::new(),
        ground: Vec::new(),
        texts: Vec::new(),
        drops: Vec::new(),
        particles: Vec::new(),
        timers: Vec::new(),
        fx_lights: Vec::new(),
        cam,
        kills: 0,
        msgs: Vec::new(),
        player,
        world,
        atlas,
        level: None,
        next_wave: 18.0,
        shx: 0.0,
        shy: 0.0,
        rng,
        next_monster_id: 0,
        demo,
        demo_next: 0.0,
        start_eq: None,
        sfx_queue: Vec::new(),
        muted: false,
        quit: false,
        cleared: None,
        leveled: false,
    }
}

/// The title screen runs over a live world, so boot spawns a few packs.
pub fn boot_world(game: &mut Game) {
    for _ in 0..10 {
        let x = game.rng.range(10.0, game.world.w as f32 - 10.0);
        let y = game.rng.range(10.0, game.world.h as f32 - 10.0);
        spawn_pack(game, x, y, false);
    }
}

/// Roll a fresh exile and put them on the atlas to pick their first map.
pub fn start_run(game: &mut Game, sheets: &mut Sheets) {
    clear_field(game);
    game.kills = 0;
    game.msgs.clear();
    game.time = 0.0;
    game.level = None;
    game.cleared = None;
    game.player = new_player();
    if let Some(eq) = game.start_eq {
        game.player.eq = eq;
        recalc_player(&mut game.player);
    }
    sheets.ensure_player_sheet(&game.player.eq);
    // keep whatever biomes the atlas already has: a fresh run rerolls the
    // layout but `--biome` has already stamped its choice over the nodes
    let forced: Vec<Biome> = game.atlas.nodes.iter().map(|n| n.biome).collect();
    game.atlas = gen_atlas(&mut game.rng);
    if !forced.is_empty() && forced.iter().all(|b| *b == forced[0]) {
        for n in game.atlas.nodes.iter_mut() {
            n.biome = forced[0];
            n.name = format!("THE {}", biome(forced[0]).name);
        }
    }
    // one gem in the pack to start with, so there is a choice to make
    let pool = gem_drop_pool();
    let start = *game.rng.pick(&pool);
    game.player.bag.push(Carried::Gem(start));
    game.state = GameState::Atlas;
    game.msg("PICK A MAP. THE ATLAS IS ALL THERE IS NOW.", hex("#9a8f7a"));
    if game.demo {
        // the demo wants a full toolbox and a fight, straight away
        for (i, id) in gem_drop_pool().into_iter().enumerate() {
            game.player.gems[gem_index(id)] = 1;
            if i + 1 < 9 {
                game.player.slots[i + 1] = Some(Slot { id, lvl: 1 });
            }
        }
        for (i, id) in AURA_ORDER.into_iter().take(3).enumerate() {
            game.player.aura_gems[aura_index(id)] = 1;
            game.player.aura_slots[i] = Some(id);
            game.player.auras[aura_index(id)] = true;
        }
        recalc_player(&mut game.player);
        enter_node(game, sheets, 0);
    }
}

fn clear_field(game: &mut Game) {
    game.monsters.clear();
    game.projectiles.clear();
    game.effects.clear();
    game.decals.clear();
    game.ground.clear();
    game.texts.clear();
    game.drops.clear();
    game.particles.clear();
    game.timers.clear();
    game.fx_lights.clear();
}

/// Drop into the map behind an atlas node.
pub fn enter_node(game: &mut Game, sheets: &mut Sheets, node: usize) {
    let b: Biome = game.atlas.nodes[node].biome;
    let seed = game.atlas.nodes[node].seed;
    clear_field(game);
    game.level = Some(make_level(node, &game.atlas.nodes[node]));
    game.atlas.at = node;
    // the node's own seed, so walking back into a map finds the same ground
    let mut wrng = Rng(Mulberry32::new(seed));
    game.world = gen_biome_world(&mut wrng, sheets, b);
    let (ex, ey) = game.world.entrance;
    game.player.x = ex;
    game.player.y = ey;
    game.player.z = 0.0;
    game.player.leap = None;
    game.player.bv = None;
    game.player.cyc = None;
    game.player.lock = 0.0;
    game.player.cast = None;
    game.player.trail.clear();
    recalc_player(&mut game.player);
    game.player.hp = game.player.hp_max;
    game.player.mana = game.player.mana_max;
    game.player.es = game.player.es_max;
    sheets.ensure_player_sheet(&game.player.eq);
    game.cam.x = w2sx(game.player.x, game.player.y);
    game.cam.y = w2sy(game.player.x, game.player.y);

    // packs spread through the rooms, never in the one you walk in through
    let packs = (game.world.rooms.len() as i32 * 3 / 2).clamp(10, 26);
    for _ in 0..packs {
        let mut placed = false;
        for _ in 0..40 {
            let x = game.rng.range(2.0, game.world.w as f32 - 2.0);
            let y = game.rng.range(2.0, game.world.h as f32 - 2.0);
            if !game.world.walkable(x as i32, y as i32) {
                continue;
            }
            if dist(x, y, game.player.x, game.player.y) < 13.0 {
                continue;
            }
            spawn_pack(game, x, y, false);
            placed = true;
            break;
        }
        if !placed {
            continue;
        }
    }
    game.world.reveal(game.player.x, game.player.y, 11.0);
    game.next_wave = game.time + 14.0;
    game.state = GameState::Play;
    let (name, goal, tier) = {
        let l = game.level.as_ref().unwrap();
        (l.name.clone(), l.goal, l.tier)
    };
    game.msg(format!("{} - TIER {}", name, tier), hex("#ffd24a"));
    game.msg(format!("SLAY {} TO OPEN THE WAY BACK", goal), hex("#9a8f7a"));
    game.msg(biome(b).desc, hex("#6a6478"));
}

/// Back to the atlas. `completed` marks the node as cleared.
pub fn leave_level(game: &mut Game, completed: bool) {
    if let Some(l) = game.level.take() {
        if completed {
            game.atlas.nodes[l.node].completed = true;
            game.cleared = Some(l.name.clone());
            game.msg(format!("{} CLEARED", l.name), hex("#ffd24a"));
        } else {
            game.cleared = None;
            game.msg(format!("YOU FLED {}", l.name), hex("#8a4a4a"));
        }
    }
    clear_field(game);
    game.state = GameState::Atlas;
    game.player.hp = game.player.hp_max;
    game.player.mana = game.player.mana_max;
    game.player.es = game.player.es_max;
    game.player.lock = 0.0;
    game.player.cast = None;
    game.player.leap = None;
    game.player.bv = None;
    game.player.cyc = None;
    game.player.z = 0.0;
}

/// Death sends you back to the atlas, not to the start. The map you died in
/// stays uncleared.
pub fn resurrect(game: &mut Game) {
    game.player.hp = game.player.hp_max;
    game.player.mana = game.player.mana_max;
    game.player.es = game.player.es_max;
    game.player.iframes = 1.0;
    leave_level(game, false);
    game.msg("YOU WAKE ON THE SHORE, AGAIN", hex("#9a8f7a"));
}

// --- player update -------------------------------------------------------------

/// the default attack borrows its timing from the equipped weapon, so a
/// crossbow snaps and a greataxe winds up
fn attack_timing(p: &Player, id: GemId) -> (f32, f32) {
    let d = gem(id);
    if id != GemId::Strike {
        return (cast_time(&p.stats, d), d.hit_frac);
    }
    let w = weapon_of(p);
    ((w.ct / p.stats.atk_speed.max(0.2)).max(0.06), w.hit_frac)
}

fn start_reload(game: &mut Game) {
    let w = weapon_of(&game.player);
    if w.ammo == 0 || game.player.reload_t > 0.0 || game.player.ammo >= w.ammo {
        return;
    }
    let reload = w.reload;
    let p = &mut game.player;
    p.reload_t = reload;
    p.lock = reload;
    p.cast = None;
    p.anim = AnimId::Reload;
    p.anim_t = 0.0;
    p.anim_dur = reload;
    game.sfx(SfxId::Reload);
}

fn try_cast_slot(game: &mut Game, input: &Input, i: usize) {
    let Some(slot) = game.player.slots[i] else {
        return;
    };
    let def = gem(slot.id);
    let p = &game.player;
    if p.lock > 0.0 || p.dash > 0.0 || p.reload_t > 0.0 || p.leap.is_some() {
        return;
    }
    if p.cds[gem_index(slot.id)] > 0.0 {
        return;
    }
    if p.mana < def.mana {
        return;
    }
    let w = weapon_of(p);
    if slot.id == GemId::Strike && w.ammo > 0 && p.ammo <= 0 {
        start_reload(game);
        return;
    }
    let (ct, hit_frac) = attack_timing(p, slot.id);
    let mw = mouse_world(game, input);
    let now = game.time;
    let p = &mut game.player;
    p.mana -= def.mana;
    p.cds[gem_index(slot.id)] = def.cd;
    p.lock = ct;
    p.anim = def.anim;
    p.anim_t = 0.0;
    p.anim_dur = ct;
    p.cast = Some(PendingCast {
        gem: slot.id,
        lvl: slot.lvl,
        ax: mw.0,
        ay: mw.1,
        fire_at: now + ct * hit_frac,
        done: false,
    });
}

/// Righteous Fire, and anything else that simply runs while it is switched on.
fn update_auras(game: &mut Game, dt: f32) {
    game.player.herald_cd = (game.player.herald_cd - dt).max(0.0);
    game.player.infernal = (game.player.infernal - dt).max(0.0);

    let rf = aura_index(AuraId::RighteousFire);
    if !game.player.auras[rf] {
        game.player.rf_tick = 0.0;
        return;
    }
    // the fire burns your own life first, then everything standing in it
    let degen = game.player.stats.life_degen * dt;
    if degen > 0.0 {
        degen_player(game, degen);
    }
    game.player.rf_tick -= dt;
    let (px, py) = (game.player.x, game.player.y);
    if game.rng.chance(dt * 14.0) {
        let a = game.rng.range(0.0, TAU);
        let r = game.rng.range(0.0, 1.6);
        let col = *game
            .rng
            .pick(&[hex("#ff9a3c"), hex("#e0561f"), hex("#ffd27a")]);
        game.particles.push(Particle {
            x: px + a.cos() * r,
            y: py + a.sin() * r,
            z: game.rng.range(0.0, 6.0),
            vx: 0.0,
            vy: 0.0,
            vz: game.rng.range(4.0, 9.0),
            grav: -2.0,
            col,
            ttl: game.rng.range(0.25, 0.6),
            size: 1.0,
            glow: true,
        });
    }
    if game.player.rf_tick <= 0.0 {
        game.player.rf_tick = 0.4;
        let lv = game.player.aura_gems[rf].max(1) as f32;
        let s = &game.player.stats;
        let dmg = 11.0
            * (1.0 + 0.14 * (lv - 1.0))
            * (1.0 + 0.07 * (game.player.level as f32 - 1.0))
            * s.fire
            * s.area
            * s.aura_effect;
        aoe_monsters(
            game,
            px,
            py,
            2.4,
            dmg,
            HitOpts {
                ignite: dmg * 0.5,
                no_herald: true,
                ..Default::default()
            },
        );
        game.fx_light(px, py, 46.0, rgba(255, 140, 50, 0.4), 0.4);
    }
}


/// Which gait to play. The exile faces wherever the mouse is, so the direction
/// they are actually travelling is a separate thing: running at what you are
/// aiming at is a run, away from it is a backpedal, and across it is a
/// side-step. Only a near-square 90 degrees counts as a side-step — anything
/// more forward than that reads better as a run.
fn gait(aim: f32, mvx: f32, mvy: f32) -> AnimId {
    let rel = ang_diff(mvy.atan2(mvx), aim);
    let a = rel.abs();
    if a < 1.178 {
        // within 67.5 degrees of the way you are looking
        AnimId::Run
    } else if a > 1.963 {
        // more than 112.5 degrees off it
        AnimId::RunBack
    } else if rel > 0.0 {
        AnimId::RunSideR
    } else {
        AnimId::RunSideL
    }
}

fn update_player(game: &mut Game, input: &Input, dt: f32) {
    if game.player.hp <= 0.0 {
        return;
    }
    {
        let (lr, mr, esr) = {
            let s = &game.player.stats;
            (s.life_regen, s.mana_regen, s.es_regen)
        };
        let p = &mut game.player;
        p.hp = p.hp_max.min(p.hp + lr * dt);
        p.mana = p.mana_max.min(p.mana + mr * dt);
        p.es_wait = (p.es_wait - dt).max(0.0);
        if p.es_wait <= 0.0 && p.es < p.es_max {
            p.es = p.es_max.min(p.es + esr * dt);
        }
        p.iframes = (p.iframes - dt).max(0.0);
        p.hurt_t = (p.hurt_t - dt).max(0.0);
        p.dash_cd = (p.dash_cd - dt).max(0.0);
        p.lock = (p.lock - dt).max(0.0);
        p.pickup_cd = (p.pickup_cd - dt).max(0.0);
        for c in p.cds.iter_mut() {
            *c = (*c - dt).max(0.0);
        }
        p.anim_t += dt;
    }

    update_auras(game, dt);

    // aim
    let mw = mouse_world(game, input);
    {
        let p = &mut game.player;
        p.aim = (mw.1 - p.y).atan2(mw.0 - p.x);
        p.dir = dir_index(p.aim);
    }

    // pending cast release
    let fire = match &game.player.cast {
        Some(c) if !c.done && game.time >= c.fire_at => Some((c.gem, c.lvl, c.ax, c.ay)),
        _ => None,
    };
    if let Some((id, lvl, ax, ay)) = fire {
        if let Some(c) = game.player.cast.as_mut() {
            c.done = true;
        }
        fire_gem(game, id, lvl, ax, ay);
    }

    // a leap owns the exile's position until it lands
    if game.player.leap.is_some() {
        let done = {
            let l = game.player.leap.as_mut().unwrap();
            l.t += dt;
            let k = clamp01(l.t / l.dur);
            let x = lerp(l.x0, l.x1, k);
            let y = lerp(l.y0, l.y1, k);
            (x, y, (k * PI).sin() * 22.0, k >= 1.0, l.lvl)
        };
        let p = &mut game.player;
        p.x = done.0;
        p.y = done.1;
        p.z = done.2;
        p.anim = AnimId::Leap;
        if done.3 {
            p.z = 0.0;
            p.leap = None;
            leap_slam_impact(game, done.4);
        }
        return;
    }

    // crossbow: crank a fresh bolt in once the magazine runs dry
    if game.player.reload_t > 0.0 {
        game.player.reload_t -= dt;
        if game.player.reload_t <= 0.0 {
            game.player.ammo = weapon_of(&game.player).ammo;
            game.player.reload_t = 0.0;
        }
    } else if weapon_of(&game.player).ammo > 0
        && game.player.ammo <= 0
        && game.player.lock <= 0.0
        && game.player.dash <= 0.0
    {
        start_reload(game);
    }

    // movement input (screen-relative WASD mapped into iso world space)
    let mut sx = 0.0f32;
    let mut sy = 0.0f32;
    if input.up {
        sy -= 1.0;
    }
    if input.down {
        sy += 1.0;
    }
    if input.left {
        sx -= 1.0;
    }
    if input.right {
        sx += 1.0;
    }
    let wv = norm(sx / 2.0 + sy, sy - sx / 2.0);

    // dash
    if input.space && game.player.dash_cd <= 0.0 && game.player.dash <= 0.0 {
        let mut dv = wv;
        if dv.0 == 0.0 && dv.1 == 0.0 {
            dv = (game.player.aim.cos(), game.player.aim.sin());
        }
        let p = &mut game.player;
        p.dash = 0.16;
        p.dash_cd = 0.9;
        p.dvx = dv.0;
        p.dvy = dv.1;
        p.iframes = p.iframes.max(0.2);
        p.lock = 0.0;
        p.cast = None;
        p.anim = AnimId::Dash;
        p.anim_t = 0.0;
        p.anim_dur = 0.16;
        game.sfx(SfxId::Dash);
    }

    // cyclone lets you keep moving through the lock, faster
    let spinning = game.player.cyc.is_some();

    if game.player.dash > 0.0 {
        game.player.dash -= dt;
        let (mut x, mut y, r, dvx, dvy) = {
            let p = &game.player;
            (p.x, p.y, p.r, p.dvx, p.dvy)
        };
        try_move(
            &game.world,
            &mut x,
            &mut y,
            r,
            dvx * 15.0 * dt,
            dvy * 15.0 * dt,
        );
        let p = &mut game.player;
        p.x = x;
        p.y = y;
        p.trail.push(TrailPt { x, y, ttl: 0.25 });
    } else if game.player.lock <= 0.0 || spinning {
        if wv.0 != 0.0 || wv.1 != 0.0 {
            let (mut x, mut y, r, spd) = {
                let p = &game.player;
                (p.x, p.y, p.r, p.speed * if spinning { 1.25 } else { 1.0 })
            };
            try_move(
                &game.world,
                &mut x,
                &mut y,
                r,
                wv.0 * spd * dt,
                wv.1 * spd * dt,
            );
            let p = &mut game.player;
            p.x = x;
            p.y = y;
            p.run_t += dt;
            if p.lock <= 0.0 {
                p.anim = gait(p.aim, wv.0, wv.1);
            }
        } else if game.player.lock <= 0.0 {
            game.player.anim = AnimId::Idle;
        }
    }
    {
        let mut i = game.player.trail.len();
        while i > 0 {
            i -= 1;
            game.player.trail[i].ttl -= dt;
            if game.player.trail[i].ttl <= 0.0 {
                game.player.trail.remove(i);
            }
        }
    }

    // skill slots
    if input.mb[0] {
        try_cast_slot(game, input, 0);
    }
    if input.mb[2] {
        try_cast_slot(game, input, 1);
    }
    for i in 2..SLOT_KEYS.len() {
        if input.slot_keys[i - 2] {
            try_cast_slot(game, input, i);
        }
    }

    // blade vortex ticks
    if let Some(bv) = game.player.bv.as_ref() {
        if game.time > bv.until {
            game.player.bv = None;
        } else {
            let tick = game.time >= bv.tick_at;
            let lvl = bv.lvl;
            {
                let bv = game.player.bv.as_mut().unwrap();
                bv.ang += dt * 7.0;
                if tick {
                    bv.tick_at = game.time + 0.35;
                }
            }
            if tick {
                let (px, py) = (game.player.x, game.player.y);
                let dmg = gem_dmg(game, GemId::BladeVortex, 8.0, lvl);
                aoe_monsters(
                    game,
                    px,
                    py,
                    1.5,
                    dmg,
                    HitOpts {
                        hit_fx: Some(FxKind::Spark),
                        ..Default::default()
                    },
                );
            }
        }
    }

    // cyclone ticks
    if let Some(cy) = game.player.cyc.as_ref() {
        if game.time > cy.until {
            game.player.cyc = None;
        } else {
            let tick = game.time >= cy.tick_at;
            let lvl = cy.lvl;
            if tick {
                game.player.cyc.as_mut().unwrap().tick_at = game.time + 0.16;
                let (px, py) = (game.player.x, game.player.y);
                let w = item(game.player.eq.weapon);
                let dmg = gem_dmg(game, GemId::Cyclone, 9.0 + w.dmg * 0.25, lvl);
                aoe_monsters(
                    game,
                    px,
                    py,
                    w.range + 0.5,
                    dmg,
                    HitOpts {
                        knock: 0.5,
                        ..Default::default()
                    },
                );
                game.player.anim = AnimId::Melee;
                game.player.anim_t = 0.0;
                game.player.anim_dur = 0.16;
            }
        }
    }

    // pickups
    let mut i = game.drops.len();
    while i > 0 {
        i -= 1;
        if i >= game.drops.len() {
            continue;
        }
        game.drops[i].t += dt;
        if game.drops[i].grace > 0.0 {
            game.drops[i].grace -= dt;
            continue; // don't re-grab what you just dropped
        }
        let (dx, dy, kind) = {
            let d = &game.drops[i];
            (d.x, d.y, d.kind)
        };
        if dist(dx, dy, game.player.x, game.player.y) >= 0.8 {
            continue;
        }
        let taken = match kind {
            DropKind::Item(id) => {
                if game.player.pickup_cd > 0.0 {
                    continue;
                }
                game.player.pickup_cd = 0.25;
                take_item(game, id)
            }
            DropKind::Gem(id) => add_gem(game, id),
            DropKind::Aura(id) => add_aura_gem(game, id),
            DropKind::HpOrb => {
                let p = &mut game.player;
                p.hp = p.hp_max.min(p.hp + p.hp_max * 0.25);
                game.sfx(SfxId::Pickup);
                let (px, py) = (game.player.x, game.player.y);
                game.add_text(px, py, "LIFE", hex("#e05a5a"), false);
                true
            }
            DropKind::MpOrb => {
                let p = &mut game.player;
                p.mana = p.mana_max.min(p.mana + p.mana_max * 0.4);
                game.sfx(SfxId::Pickup);
                let (px, py) = (game.player.x, game.player.y);
                game.add_text(px, py, "MANA", hex("#5a8ae0"), false);
                true
            }
        };
        if taken {
            game.drops.remove(i);
        } else {
            // no room: leave it where it is and stop nagging for a while
            game.drops[i].grace = 3.0;
        }
    }

    // the way home
    if let Some((portx, porty)) = game.level.as_ref().and_then(|l| l.portal) {
        if dist(portx, porty, game.player.x, game.player.y) < 0.9 {
            leave_level(game, true);
        }
    }
}

// --- world update ---------------------------------------------------------------

pub fn update(game: &mut Game, input: &Input, dt: f32, sheets: &Sheets) {
    game.time += dt;

    let mut fired: Vec<TimerEvent> = Vec::new();
    let mut i = game.timers.len();
    while i > 0 {
        i -= 1;
        if game.time >= game.timers[i].at {
            fired.push(game.timers.remove(i).ev);
        }
    }
    for ev in fired {
        run_timer(game, ev);
    }

    update_player(game, input, dt);
    if game.state != GameState::Play {
        return; // a portal or a death ended the level mid-frame
    }
    let (px, py) = (game.player.x, game.player.y);
    game.world.reveal(px, py, 11.0);
    update_monsters(game, dt, sheets);
    update_projectiles(game, dt);
    update_ground(game, dt);
    update_effects(game, dt, &|fx: FxKind| {
        let a = sheets.fx(fx).anim(AnimId::A).unwrap();
        (a.frames, a.fps)
    });

    // --- the quota, and the way back ---
    let open_portal = match game.level.as_ref() {
        Some(l) => l.portal.is_none() && l.kills >= l.goal,
        None => false,
    };
    if open_portal {
        // at the far end of the map, so clearing it means crossing it
        let (x, y) = nearest_open(&game.world, game.world.exit.0, game.world.exit.1);
        if let Some(l) = game.level.as_mut() {
            l.portal = Some((x, y));
        }
        game.sfx(SfxId::LevelUp);
        game.msg("THE WAY BACK HAS OPENED - FIND IT", hex("#c86bff"));
        game.fx_light(x, y, 110.0, rgba(180, 110, 255, 0.8), 1.2);
        game.shake(4.0);
    }

    // wave director — keeps the map populated until the quota is met
    let want_waves = game
        .level
        .as_ref()
        .map(|l| l.portal.is_none())
        .unwrap_or(true);
    if want_waves && game.time > game.next_wave && game.monsters.len() < 60 && game.player.hp > 0.0
    {
        game.next_wave = game.time + game.rng.range(11.0, 17.0);
        // in a maze most of what is near you is solid rock, so keep looking
        for _ in 0..30 {
            let a = game.rng.range(0.0, TAU);
            let d = game.rng.range(11.0, 18.0);
            let x = clamp(game.player.x + a.cos() * d, 3.0, game.world.w as f32 - 3.0);
            let y = clamp(game.player.y + a.sin() * d, 3.0, game.world.h as f32 - 3.0);
            if !game.world.walkable(x as i32, y as i32) {
                continue;
            }
            let deep = game.player.level >= 5;
            spawn_pack(game, x, y, deep);
            break;
        }
    }

    let mut i = game.texts.len();
    while i > 0 {
        i -= 1;
        game.texts[i].t += dt;
        if game.texts[i].t > 0.9 {
            game.texts.remove(i);
        }
    }
    let mut i = game.decals.len();
    while i > 0 {
        i -= 1;
        game.decals[i].ttl -= dt;
        if game.decals[i].ttl <= 0.0 {
            game.decals.remove(i);
        }
    }
    let mut i = game.msgs.len();
    while i > 0 {
        i -= 1;
        game.msgs[i].ttl -= dt;
        if game.msgs[i].ttl <= 0.0 {
            game.msgs.remove(i);
        }
    }
    let mut i = game.fx_lights.len();
    while i > 0 {
        i -= 1;
        game.fx_lights[i].ttl -= dt;
        if game.fx_lights[i].ttl <= 0.0 {
            game.fx_lights.remove(i);
        }
    }
    let mut i = game.particles.len();
    while i > 0 {
        i -= 1;
        let pt = &mut game.particles[i];
        pt.ttl -= dt;
        pt.x += pt.vx * dt;
        pt.y += pt.vy * dt;
        pt.z += pt.vz * dt;
        pt.vz -= pt.grav * dt;
        if pt.z < 0.0 {
            pt.z = 0.0;
        }
        if pt.ttl <= 0.0 {
            game.particles.remove(i);
        }
    }
    // whatever is in the air here: embers, snow, spores, fireflies
    let bd = biome(game.world.biome);
    if game.rng.chance(dt * bd.mote_rate) {
        let x = game.player.x + game.rng.range(-9.0, 9.0);
        let y = game.player.y + game.rng.range(-9.0, 9.0);
        let z = game.rng.range(0.0, 9.0);
        let vx = game.rng.range(-0.3, 0.3);
        let vy = game.rng.range(-0.3, 0.3);
        // a positive rise floats up (embers, spores); a negative one falls (snow)
        let vz = if bd.mote_rise >= 0.0 {
            game.rng.range(bd.mote_rise * 0.5, bd.mote_rise * 1.5)
        } else {
            game.rng.range(bd.mote_rise * 1.5, bd.mote_rise * 0.5)
        };
        let col = *game
            .rng
            .pick(&[bd.motes, shade(bd.motes, 0.72), shade(bd.motes, 1.25)]);
        let ttl = game.rng.range(1.5, 3.4);
        game.particles.push(Particle {
            x,
            y,
            z,
            vx,
            vy,
            vz,
            grav: if bd.mote_rise >= 0.0 { -1.0 } else { 0.0 },
            col,
            ttl,
            size: 1.0,
            glow: true,
        });
    }

    // camera
    let tx = w2sx(game.player.x, game.player.y);
    let ty = w2sy(game.player.x, game.player.y);
    game.cam.x = lerp(game.cam.x, tx, (dt * 8.0).min(1.0));
    game.cam.y = lerp(game.cam.y, ty, (dt * 8.0).min(1.0));
    game.cam.shake = (game.cam.shake - dt * 18.0).max(0.0);
}

/// self-playing demo: aim at the nearest monster, circle-strafe, rotate skills
pub fn demo_drive(game: &mut Game, input: &mut Input) {
    if game.player.hp <= 0.0 {
        return;
    }
    // spend the points as they come, so the demo exercises the tree too
    while game.player.points > 0 {
        let t = crate::passives::tree();
        let open: Vec<usize> = (0..t.nodes.len())
            .filter(|i| t.reachable(&game.player.allocated, *i))
            .collect();
        let Some(pick) = (!open.is_empty()).then(|| *game.rng.pick(&open)) else {
            break;
        };
        game.player.allocated[pick] = true;
        game.player.points -= 1;
        recalc_player(&mut game.player);
    }
    // once the way home is open, take it
    if let Some((portx, porty)) = game.level.as_ref().and_then(|l| l.portal) {
        let a = (porty - game.player.y).atan2(portx - game.player.x);
        let sd = screen_dir(a.cos(), a.sin());
        input.right = sd.0 > 0.15;
        input.left = sd.0 < -0.15;
        input.down = sd.1 > 0.15;
        input.up = sd.1 < -0.15;
        input.mx = sx_of(game, portx, porty);
        input.my = sy_of(game, portx, porty);
        return;
    }
    let mut best: Option<(f32, f32)> = None;
    let mut bd = 1e9f32;
    for m in &game.monsters {
        if m.dying >= 0.0 {
            continue;
        }
        let d = dist(game.player.x, game.player.y, m.x, m.y);
        if d < bd {
            bd = d;
            best = Some((m.x, m.y));
        }
    }
    if let Some((bx, by)) = best {
        input.mx = sx_of(game, bx, by);
        input.my = sy_of(game, bx, by) - 10.0;
    }
    // close the distance when there is something to close it on, and wander
    // otherwise — in a maze, circle-strafing an empty room finds nothing
    match best {
        Some((bx, by)) if bd > 3.5 => {
            let a = (by - game.player.y).atan2(bx - game.player.x);
            let sd = screen_dir(a.cos(), a.sin());
            input.right = sd.0 > 0.15;
            input.left = sd.0 < -0.15;
            input.down = sd.1 > 0.15;
            input.up = sd.1 < -0.15;
        }
        _ => {
            input.up = (game.time * 0.31).sin() > 0.0;
            input.right = (game.time * 0.23).cos() > 0.0;
            input.down = !input.up;
            input.left = !input.right;
        }
    }
    if game.time > game.demo_next {
        game.demo_next = game.time + 0.7;
        let filled: Vec<usize> = (0..game.player.slots.len())
            .filter(|i| game.player.slots[*i].is_some())
            .collect();
        if !filled.is_empty() {
            let i = *game.rng.pick(&filled);
            try_cast_slot(game, &input.clone(), i);
        }
    }
}

// --- rendering -------------------------------------------------------------------

pub fn sx_of(game: &Game, wx: f32, wy: f32) -> f32 {
    w2sx(wx, wy) - game.cam.x + VIEW_WF / 2.0 + game.shx
}
pub fn sy_of(game: &Game, wx: f32, wy: f32) -> f32 {
    w2sy(wx, wy) - game.cam.y + VIEW_HF / 2.0 + game.shy
}


/// The rectangle of tiles that could possibly be on screen. Maps run to 88x88
/// now, and walking all 7,700 of them twice a frame to find the few hundred
/// that are visible is work for nothing.
///
/// It is deliberately *not* clamped to the map: everything outside the map is
/// solid ground too, and drawing it is what keeps the horizon from being a
/// black void.
fn visible_tiles(game: &Game, _w: &crate::world::World) -> (i32, i32, i32, i32) {
    let m = 48.0;
    let mut x0 = f32::MAX;
    let mut x1 = f32::MIN;
    let mut y0 = f32::MAX;
    let mut y1 = f32::MIN;
    for (cx, cy) in [
        (-m, -m),
        (VIEW_WF + m, -m),
        (-m, VIEW_HF + m),
        (VIEW_WF + m, VIEW_HF + m),
    ] {
        let sx = cx + game.cam.x - VIEW_WF / 2.0 - game.shx;
        let sy = cy + game.cam.y - VIEW_HF / 2.0 - game.shy;
        let wx = s2wx(sx, sy);
        let wy = s2wy(sx, sy);
        x0 = x0.min(wx);
        x1 = x1.max(wx);
        y0 = y0.min(wy);
        y1 = y1.max(wy);
    }
    (
        x0.floor() as i32 - 1,
        x1.ceil() as i32 + 1,
        y0.floor() as i32 - 1,
        y1.ceil() as i32 + 1,
    )
}

pub struct Renderer {
    pub frame: Canvas,
    light: Canvas,
    vignette: Canvas,
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Renderer {
    pub fn new() -> Renderer {
        Renderer {
            frame: Canvas::new(VIEW_W, VIEW_H),
            light: Canvas::new(VIEW_W, VIEW_H),
            vignette: bake_vignette(),
        }
    }
}

fn bake_vignette() -> Canvas {
    // createRadialGradient(cx, cy, H*0.45, cx, cy, W*0.62): transparent inside,
    // rgba(5,4,10,0.75) at the rim, interpolated unpremultiplied
    let mut c = Canvas::new(VIEW_W, VIEW_H);
    let (cx, cy) = (VIEW_WF / 2.0, VIEW_HF / 2.0);
    let r0 = VIEW_HF * 0.45;
    let r1 = VIEW_WF * 0.62;
    for y in 0..VIEW_H {
        for x in 0..VIEW_W {
            let d = dist(x as f32 + 0.5, y as f32 + 0.5, cx, cy);
            let t = clamp01((d - r0) / (r1 - r0));
            let a = (0.75 * t * 255.0).round() as u8;
            let i = ((y * VIEW_W + x) * 4) as usize;
            c.px[i] = 5;
            c.px[i + 1] = 4;
            c.px[i + 2] = 10;
            c.px[i + 3] = a;
        }
    }
    c
}

fn draw_shadow(g: &mut Canvas, sx: f32, sy: f32, rx: f32, ry: f32) {
    g.alpha = 0.35;
    g.fill_ellipse_solid(sx.round(), sy.round(), rx, ry, hex("#08070e"));
    g.alpha = 1.0;
}

fn draw_player_at(g: &mut Canvas, game: &Game, sheets: &Sheets, sx: f32, sy: f32, alpha: f32) {
    let p = &game.player;
    let sheet = sheets.player(&p.eq); // cached per gear combination
    let (anim, a) = sheet.anim_or_idle(p.anim);
    let tv = if a.looping {
        // every gait is driven by distance travelled, so the legs stop when the
        // exile does rather than cycling on the spot
        if matches!(
            anim,
            AnimId::Run | AnimId::RunBack | AnimId::RunSideL | AnimId::RunSideR
        ) {
            p.run_t
        } else {
            game.time
        }
    } else {
        clamp(p.anim_t / p.anim_dur, 0.0, 0.999)
    };
    let fi = sheet.frame_of(anim, tv);
    blit(
        g,
        sheet,
        anim,
        p.dir,
        fi,
        sx,
        sy,
        BlitOpts {
            alpha,
            ..BlitOpts::new()
        },
    );
    if p.iframes > 0.25 && p.hurt_t > 0.0 {
        blit_tinted(
            g,
            sheet,
            anim,
            p.dir,
            fi,
            sx,
            sy,
            rgba(255, 80, 60, 0.6),
            0.6,
            1.0,
        );
    }
}

enum Draw {
    Wall(i32, i32),
    Prop(usize),
    Drop(usize),
    Monster(usize),
    Player,
    Proj(usize),
    GroundFx(usize),
    Portal,
}

pub fn render(
    g: &mut Renderer,
    game: &mut Game,
    sheets: &mut Sheets,
    panels: &mut Ui,
    input: &Input,
) {
    // shake offsets are rolled once per frame, before anything is placed
    let shake_amt = game.cam.shake;
    game.shx = if shake_amt > 0.0 {
        game.rng.range(-shake_amt, shake_amt)
    } else {
        0.0
    };
    game.shy = if shake_amt > 0.0 {
        game.rng.range(-shake_amt, shake_amt) * 0.6
    } else {
        0.0
    };
    sheets.ensure_player_sheet(&game.player.eq);

    if game.state == GameState::Atlas {
        atlas::draw(
            &mut g.frame,
            &game.atlas,
            game.time,
            game.cleared.as_deref(),
        );
        ui::draw(&mut g.frame, panels, game, sheets, input);
        draw_cursor(&mut g.frame, game, input);
        return;
    }

    let w = &game.world;
    let bdef = biome(w.biome);
    let c = &mut g.frame;
    // the backdrop is the biome's own rock, so any sliver the terrain does not
    // cover still belongs to the place you are standing in
    c.fill(shade(bdef.wall_side, 0.55));

    // ---- ground and liquid ----
    let ground = sheets.ground(w.biome);
    let liquid = sheets.liquid(w.biome);
    let lframe = ((game.time * 5.0) as usize) % liquid.len();
    let (vx0, vx1, vy0, vy1) = visible_tiles(game, w);
    for ty in vy0.max(0)..=vy1.min(w.h - 1) {
        for tx in vx0.max(0)..=vx1.min(w.w - 1) {
            let sx = sx_of(game, tx as f32, ty as f32);
            let sy = sy_of(game, tx as f32, ty as f32);
            if sx < -34.0 || sx > VIEW_WF + 2.0 || sy < -18.0 || sy > VIEW_HF + 2.0 {
                continue;
            }
            let cell = w.cells[(ty * w.w + tx) as usize];
            let img = match cell {
                Cell::Wall => continue, // walls stand up, so they go in the sort
                Cell::Liquid | Cell::Bridge => {
                    // the shimmer drifts by tile so a lake is not one flat sheet
                    &liquid[(lframe + (tx + ty * 3) as usize) % liquid.len()]
                }
                Cell::Floor => &ground[w.tiles[(ty * w.w + tx) as usize] as usize % ground.len()],
            };
            c.blit(img, (sx - 16.0).round() as i32, sy.round() as i32);
        }
    }

    // ---- decals ----
    for d in &game.decals {
        let sx = sx_of(game, d.x, d.y);
        let sy = sy_of(game, d.x, d.y);
        if sx < -40.0 || sx > VIEW_WF + 40.0 || sy < -30.0 || sy > VIEW_HF + 30.0 {
            continue;
        }
        let art = match d.kind {
            DecalKind::Crack => &sheets.decals_crack[d.variant % sheets.decals_crack.len()],
            DecalKind::Scorch => &sheets.decals_scorch,
            DecalKind::Blood => &sheets.decals_blood[d.variant % sheets.decals_blood.len()],
        };
        c.alpha = clamp01(d.ttl / 6.0) * 0.9;
        c.blit(
            &art.img,
            (sx - art.ax).round() as i32,
            (sy - art.ay).round() as i32,
        );
    }
    c.alpha = 1.0;

    // ---- lingering ground: chilled patches left by vortex ----
    for a in &game.ground {
        let sx = sx_of(game, a.x, a.y);
        let sy = sy_of(game, a.x, a.y);
        if sx < -60.0 || sx > VIEW_WF + 60.0 {
            continue;
        }
        c.alpha = clamp01(a.ttl / 2.0) * 0.30;
        c.fill_ellipse(sx, sy, a.r * 32.0, a.r * 16.0, a.col);
        c.alpha = clamp01(a.ttl / 2.0) * 0.55;
        c.stroke_ellipse(sx, sy, a.r * 32.0, a.r * 16.0, 1.0, a.col);
        c.alpha = 1.0;
    }

    // ---- build the depth-sorted draw list ----
    let mut list: Vec<(f32, Draw)> = Vec::new();

    // Every solid tile in view, in the map or beyond it. Nothing is skipped for
    // being surrounded: all the blocks are the same height, so their top faces
    // tile into one continuous plateau, and leaving the middle out punches holes
    // of black through it.
    for ty in vy0..=vy1 {
        for tx in vx0..=vx1 {
            if !is_solid(w, tx, ty) {
                continue;
            }
            let sx = sx_of(game, tx as f32, ty as f32);
            let sy = sy_of(game, tx as f32, ty as f32);
            if sx < -40.0 || sx > VIEW_WF + 40.0 || sy < -56.0 || sy > VIEW_HF + 40.0 {
                continue;
            }
            list.push((sy_of(game, tx as f32 + 0.5, ty as f32 + 0.5), Draw::Wall(tx, ty)));
        }
    }
    for (i, pr) in w.props.iter().enumerate() {
        let sx = sx_of(game, pr.x, pr.y);
        let sy = sy_of(game, pr.x, pr.y);
        if sx < -40.0 || sx > VIEW_WF + 40.0 || sy < -60.0 || sy > VIEW_HF + 40.0 {
            continue;
        }
        // a bridge is walked over, so it lies under everything else
        let key = if pr.kind == PropKind::Bridge { sy - 900.0 } else { sy };
        list.push((key, Draw::Prop(i)));
    }
    for (i, d) in game.drops.iter().enumerate() {
        let sx = sx_of(game, d.x, d.y);
        let sy = sy_of(game, d.x, d.y);
        if sx < -20.0 || sx > VIEW_WF + 20.0 || sy < -20.0 || sy > VIEW_HF + 20.0 {
            continue;
        }
        list.push((sy, Draw::Drop(i)));
    }
    for (i, m) in game.monsters.iter().enumerate() {
        let sx = sx_of(game, m.x, m.y);
        let sy = sy_of(game, m.x, m.y);
        if sx < -40.0 || sx > VIEW_WF + 40.0 || sy < -50.0 || sy > VIEW_HF + 40.0 {
            continue;
        }
        list.push((sy, Draw::Monster(i)));
    }
    list.push((sy_of(game, game.player.x, game.player.y), Draw::Player));
    if let Some((px, py)) = game.level.as_ref().and_then(|l| l.portal) {
        list.push((sy_of(game, px, py), Draw::Portal));
    }
    for (i, pr) in game.projectiles.iter().enumerate() {
        let sx = sx_of(game, pr.x, pr.y);
        let sy = sy_of(game, pr.x, pr.y);
        if sx < -20.0 || sx > VIEW_WF + 20.0 || sy < -20.0 || sy > VIEW_HF + 20.0 {
            continue;
        }
        list.push((sy, Draw::Proj(i)));
    }
    // ground-level effect sheets (dust, novas) go under the sort too
    for (i, e) in game.effects.iter().enumerate() {
        if let Effect::Sheet { fx, x, y, .. } = e {
            if *fx != FxKind::SlamDust && *fx != FxKind::FrostNova {
                continue;
            }
            list.push((sy_of(game, *x, *y) - 900.0, Draw::GroundFx(i)));
        }
    }

    list.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    for (_, it) in &list {
        match *it {
            Draw::Wall(tx, ty) => {
                let art = sheets.wall(w.biome);
                let bx = (sx_of(game, tx as f32, ty as f32) - art.ax).round() as i32;
                let by = (sy_of(game, tx as f32, ty as f32) - art.ay).round() as i32;
                // if everything in front of this block is solid too, its two
                // faces are hidden and only the top is worth drawing
                let faces_hidden = is_solid(w, tx + 1, ty)
                    && is_solid(w, tx, ty + 1)
                    && is_solid(w, tx + 1, ty + 1);
                if faces_hidden {
                    c.blit_region(&art.img, 0, 0, 32, 16, bx, by);
                } else {
                    c.blit(&art.img, bx, by);
                }
                // and whatever grows on the high ground
                if let Some(kind) = edge_prop(w, bdef, tx, ty) {
                    let d = sheets.prop(kind);
                    let px = sx_of(game, tx as f32 + 0.5, ty as f32 + 0.5);
                    let py = sy_of(game, tx as f32 + 0.5, ty as f32 + 0.5) - WALL_H as f32;
                    c.blit(
                        &d.art.img,
                        (px - d.art.ax).round() as i32,
                        (py - d.art.ay).round() as i32,
                    );
                }
            }
            Draw::Prop(i) => {
                let pr = &w.props[i];
                let sx = sx_of(game, pr.x, pr.y);
                let sy = sy_of(game, pr.x, pr.y);
                let def = sheets.prop(pr.kind);
                if pr.r > 0.0 {
                    draw_shadow(c, sx, sy - 1.0, 7.0, 3.0);
                }
                c.blit(
                    &def.art.img,
                    (sx - def.art.ax).round() as i32,
                    (sy - def.art.ay).round() as i32,
                );
                if def.torch {
                    let fl = sheets.fx(FxKind::Flame);
                    let fi = fl.frame_of(AnimId::A, game.time + pr.flick);
                    blit(c, fl, AnimId::A, 0, fi, sx, sy - 17.0, BlitOpts::new());
                }
            }
            Draw::Drop(i) => {
                let d = &game.drops[i];
                let sx = sx_of(game, d.x, d.y);
                let sy = sy_of(game, d.x, d.y);
                let bobv = (d.t * 3.0).sin() * 1.5;
                draw_shadow(c, sx, sy, 4.0, 2.0);
                match d.kind {
                    DropKind::Item(id) => {
                        let ic = &sheets.item_icons[id];
                        let it = item(id);
                        let col = TIER_COL[it.tier];
                        if it.tier > 0 {
                            // rarity beacon
                            c.alpha = 0.16 + 0.09 * (d.t * 4.0).sin();
                            c.fill_rect(
                                (sx - 5.0).round(),
                                (sy - 24.0 - bobv).round(),
                                10.0,
                                24.0,
                                col,
                            );
                            c.alpha = 1.0;
                        }
                        c.blit(
                            &ic.img,
                            (sx - ic.ax).round() as i32,
                            (sy - ic.ay - 2.0 - bobv).round() as i32,
                        );
                    }
                    DropKind::Gem(id) => {
                        let gs = &sheets.gems[gem_index(id)];
                        let fi = gs.frame_of(AnimId::A, d.t);
                        blit(
                            c,
                            gs,
                            AnimId::A,
                            0,
                            fi,
                            sx,
                            sy - 3.0 - bobv,
                            BlitOpts::new(),
                        );
                    }
                    DropKind::Aura(id) => {
                        // aura gems get the same sprite, tinted their own colour
                        let gs = &sheets.gems[NGEMS + aura_index(id)];
                        let fi = gs.frame_of(AnimId::A, d.t);
                        blit(
                            c,
                            gs,
                            AnimId::A,
                            0,
                            fi,
                            sx,
                            sy - 3.0 - bobv,
                            BlitOpts::new(),
                        );
                    }
                    DropKind::HpOrb | DropKind::MpOrb => {
                        let o = if d.kind == DropKind::HpOrb {
                            &sheets.orb_hp
                        } else {
                            &sheets.orb_mp
                        };
                        c.blit(
                            &o.img,
                            (sx - o.ax).round() as i32,
                            (sy - o.ay - 2.0 - bobv).round() as i32,
                        );
                    }
                }
            }
            Draw::Monster(i) => {
                let sx = sx_of(game, game.monsters[i].x, game.monsters[i].y);
                let sy = sy_of(game, game.monsters[i].x, game.monsters[i].y);
                draw_monster(c, game, sheets, i, sx, sy);
            }
            Draw::Player => {
                let p = &game.player;
                let sx = sx_of(game, p.x, p.y);
                let sy = sy_of(game, p.x, p.y) - p.z;
                for ti in 0..game.player.trail.len() {
                    let (tx, ty, ttl) = {
                        let tr = &game.player.trail[ti];
                        (tr.x, tr.y, tr.ttl)
                    };
                    draw_player_at(
                        c,
                        game,
                        sheets,
                        sx_of(game, tx, ty),
                        sy_of(game, tx, ty),
                        ttl * 1.6,
                    );
                }
                // the shadow stays on the ground while the exile is in the air
                let gy = sy_of(game, p.x, p.y);
                let shrink = 1.0 - clamp01(p.z / 40.0) * 0.5;
                draw_shadow(c, sx, gy - 1.0, 6.0 * shrink, 3.0 * shrink);
                draw_aura_glow(c, game, sx, sy);
                draw_player_at(c, game, sheets, sx, sy, 1.0);
                if let Some(bv) = &game.player.bv {
                    for i in 0..4 {
                        let a = bv.ang + i as f32 * TAU / 4.0;
                        let bx = sx + a.cos() * 20.0;
                        let by = sy - 10.0 + a.sin() * 10.0;
                        blit(
                            c,
                            sheets.proj(ProjKind::Knife),
                            AnimId::A,
                            0,
                            i % 4,
                            bx,
                            by,
                            BlitOpts {
                                rot: a + PI / 2.0,
                                ..BlitOpts::new()
                            },
                        );
                    }
                }
                if game.player.cyc.is_some() {
                    // a ring of motion around a spinning exile
                    for i in 0..6 {
                        let a = game.time * 16.0 + i as f32 * TAU / 6.0;
                        c.alpha = 0.55;
                        c.fill_rect(
                            (sx + a.cos() * 22.0).round(),
                            (sy - 12.0 + a.sin() * 11.0).round(),
                            2.0,
                            1.0,
                            hex("#e8dcc0"),
                        );
                        c.alpha = 1.0;
                    }
                }
            }
            Draw::Portal => {
                if let Some((px, py)) = game.level.as_ref().and_then(|l| l.portal) {
                    draw_portal(c, game, sx_of(game, px, py), sy_of(game, px, py));
                }
            }
            Draw::Proj(i) => {
                let pr = &game.projectiles[i];
                let sx = sx_of(game, pr.x, pr.y);
                let sy = sy_of(game, pr.x, pr.y);
                draw_shadow(c, sx, sy, 3.0, 1.5);
                let sd = screen_dir(pr.vx, pr.vy);
                let rot = sd.1.atan2(sd.0);
                let sheet = sheets.proj(pr.kind);
                let fi = sheet.frame_of(AnimId::A, pr.t);
                blit(
                    c,
                    sheet,
                    AnimId::A,
                    0,
                    fi,
                    sx,
                    sy - 10.0,
                    BlitOpts {
                        rot,
                        ..BlitOpts::new()
                    },
                );
            }
            Draw::GroundFx(i) => {
                if let Effect::Sheet { fx, x, y, t, .. } = &game.effects[i] {
                    let sheet = sheets.fx(*fx);
                    let a = sheet.anim(AnimId::A).unwrap();
                    let fi = ((t * a.fps).floor() as usize).min(a.frames - 1);
                    blit(
                        c,
                        sheet,
                        AnimId::A,
                        0,
                        fi,
                        sx_of(game, *x, *y),
                        sy_of(game, *x, *y),
                        BlitOpts::new(),
                    );
                }
            }
        }
    }

    // ---- lighting ----
    let light = &mut g.light;
    light.fill(w.ambient);
    let p = &game.player;
    let bd = biome(w.biome);
    light.add_light(
        sx_of(game, p.x, p.y),
        sy_of(game, p.x, p.y) - 8.0,
        135.0,
        rgba(255, 225, 185, 0.9 * bd.light),
    );
    // lava and glowing shallows light the room they are in
    if let Some((lr, lcol)) = bd.liquid.light() {
        let (vx0, vx1, vy0, vy1) = visible_tiles(game, w);
        for ty in vy0.max(0)..=vy1.min(w.h - 1) {
            for tx in vx0.max(0)..=vx1.min(w.w - 1) {
                if w.cells[(ty * w.w + tx) as usize] != Cell::Liquid {
                    continue;
                }
                // one light per few tiles is plenty, and much cheaper
                if (tx + ty * 2) % 5 != 0 {
                    continue;
                }
                let sx = sx_of(game, tx as f32 + 0.5, ty as f32 + 0.5);
                let sy = sy_of(game, tx as f32 + 0.5, ty as f32 + 0.5);
                if sx < -40.0 || sx > VIEW_WF + 40.0 || sy < -40.0 || sy > VIEW_HF + 40.0 {
                    continue;
                }
                light.add_light(sx, sy, lr, lcol);
            }
        }
    }
    for &li in &w.lights {
        let l = &w.props[li];
        let def = sheets.prop(l.kind);
        let (lr, lcol) = def.light.unwrap();
        let flick = if def.torch {
            0.85 + (game.time * 9.0 + l.flick * 7.0).sin() * 0.12
        } else {
            1.0
        };
        light.add_light(
            sx_of(game, l.x, l.y),
            sy_of(game, l.x, l.y) - if def.torch { 18.0 } else { 2.0 },
            lr * flick,
            lcol,
        );
    }
    for d in &game.drops {
        if matches!(d.kind, DropKind::Gem(_) | DropKind::Aura(_)) {
            light.add_light(
                sx_of(game, d.x, d.y),
                sy_of(game, d.x, d.y) - 4.0,
                26.0,
                rgba(190, 190, 255, 0.45),
            );
        }
    }
    for fl in &game.fx_lights {
        light.add_light(
            sx_of(game, fl.x, fl.y),
            sy_of(game, fl.x, fl.y),
            fl.r,
            fl.col,
        );
    }
    for pr in &game.projectiles {
        if let Some(col) = pr.light {
            light.add_light(
                sx_of(game, pr.x, pr.y),
                sy_of(game, pr.x, pr.y) - 10.0,
                34.0,
                col,
            );
        }
    }
    for m in &game.monsters {
        if m.rare {
            light.add_light(
                sx_of(game, m.x, m.y),
                sy_of(game, m.x, m.y) - 8.0,
                34.0,
                rgba(160, 140, 220, 0.45),
            );
        }
    }
    if let Some((px, py)) = game.level.as_ref().and_then(|l| l.portal) {
        light.add_light(
            sx_of(game, px, py),
            sy_of(game, px, py) - 16.0,
            70.0 + (game.time * 3.0).sin() * 8.0,
            rgba(180, 110, 255, 0.75),
        );
    }
    g.frame.multiply_from(light);

    // ---- emissive / overlay effects (after lighting) ----
    let c = &mut g.frame;
    draw_overlay_effects(c, game, sheets);
    draw_particles(c, game);
    draw_loot_beams(c, game);
    draw_floating_text(c, game);
    draw_vignette(c, &g.vignette, game);
    if game.state != GameState::Title {
        if panels.modal() {
            ui::draw(c, panels, game, sheets, input);
        } else {
            draw_ui(c, game, sheets);
            if game.level.is_some() {
                let x0 = if panels.stats_open {
                    ui::stats_panel_left()
                } else {
                    VIEW_WF
                };
                crate::minimap::draw_mini(c, game, x0);
            }
            ui::draw(c, panels, game, sheets, input);
        }
        draw_cursor(c, game, input);
    } else {
        draw_title(c, game);
        draw_cursor(c, game, input);
    }
}

/// A ring of the colours of whatever auras are running, orbiting the exile.
fn draw_aura_glow(c: &mut Canvas, game: &Game, sx: f32, sy: f32) {
    let on: Vec<Rgba> = (0..NAURAS)
        .filter(|i| game.player.auras[*i])
        .map(|i| aura(AURA_ORDER[i]).color)
        .collect();
    if on.is_empty() {
        return;
    }
    for (i, col) in on.iter().enumerate() {
        let a = game.time * 1.4 + i as f32 * TAU / on.len() as f32;
        let x = sx + a.cos() * 13.0;
        let y = sy - 4.0 + a.sin() * 6.5;
        c.alpha = 0.5 + 0.25 * (game.time * 5.0 + i as f32).sin();
        c.fill_rect(x.round(), y.round(), 2.0, 2.0, *col);
        c.alpha = 1.0;
    }
}

/// The way home: a torn hole in the world with something purple behind it.
fn draw_portal(c: &mut Canvas, game: &Game, sx: f32, sy: f32) {
    let t = game.time;
    c.alpha = 0.35;
    c.fill_ellipse(sx, sy, 14.0, 6.0, hex("#3a1a5a"));
    c.alpha = 1.0;
    for i in 0..7 {
        let k = i as f32 / 7.0;
        let h = 34.0 * (1.0 - k * 0.15);
        let wob = ((t * 2.4 + k * 6.0).sin()) * 1.6;
        c.alpha = 0.20 + 0.55 * (1.0 - k);
        c.stroke_ellipse(
            sx + wob,
            sy - 16.0,
            10.0 * (1.0 - k * 0.55) + wob.abs(),
            h * 0.5 * (1.0 - k * 0.4),
            1.0,
            if i % 2 == 0 {
                hex("#c86bff")
            } else {
                hex("#8a3aa8")
            },
        );
    }
    c.alpha = 0.85;
    c.fill_ellipse(sx, sy - 16.0, 4.0, 9.0, hex("#e0b8ff"));
    c.alpha = 1.0;
    // motes rising out of it
    for i in 0..6 {
        let k = (t * 0.7 + i as f32 * 0.19) % 1.0;
        let a = i as f32 * 2.1 + t;
        c.alpha = (1.0 - k) * 0.8;
        c.fill_rect(
            (sx + a.cos() * 8.0 * (1.0 - k)).round(),
            (sy - k * 34.0).round(),
            1.0,
            1.0,
            hex("#e0b8ff"),
        );
        c.alpha = 1.0;
    }
    c.text_s(
        "RETURN",
        sx,
        sy - 42.0,
        hex("#c86bff"),
        1.0,
        Align::Center,
    );
}

fn draw_monster(c: &mut Canvas, game: &Game, sheets: &Sheets, mi: usize, sx: f32, sy: f32) {
    let m = &game.monsters[mi];
    let def = mdef(m.kind);
    let sheet = sheets.actor(def.sheet);
    draw_shadow(c, sx, sy - 1.0, 6.0 * m.scale, 3.0 * m.scale);
    let (anim, a) = sheet.anim_or_idle(m.anim);
    let fi = if a.looping {
        sheet.frame_of(anim, m.anim_t)
    } else {
        let dur = a.frames as f32 / a.fps;
        let v = ((m.atk_t / dur) * a.frames as f32).floor();
        if v.is_nan() || v < 0.0 {
            0
        } else {
            (v as usize).min(a.frames - 1)
        }
    };

    if m.dying >= 0.0 {
        // collapse: rotate & squash & fade
        let t = m.dying / 0.5;
        c.alpha = 1.0 - t * 0.9;
        c.blit_transform(
            &sheet.img,
            fi as i32 * sheet.fw,
            (a.row + m.dir) as i32 * sheet.fh,
            sheet.fw,
            sheet.fh,
            sx.round(),
            sy.round(),
            t * 1.4 * if m.dir % 2 == 0 { 1.0 } else { -1.0 },
            m.scale,
            m.scale * (1.0 - t * 0.5),
            sheet.ax * m.scale,
            sheet.ay * m.scale,
        );
        c.alpha = 1.0;
        return;
    }

    blit(
        c,
        sheet,
        anim,
        m.dir,
        fi,
        sx,
        sy,
        BlitOpts {
            scale: m.scale,
            ..BlitOpts::new()
        },
    );
    if m.flash > 0.0 {
        blit_tinted(
            c,
            sheet,
            anim,
            m.dir,
            fi,
            sx,
            sy,
            rgba(255, 255, 255, 0.9),
            0.8,
            m.scale,
        );
    } else if m.chill > 0.0 {
        blit_tinted(
            c,
            sheet,
            anim,
            m.dir,
            fi,
            sx,
            sy,
            rgba(120, 200, 255, 0.7),
            0.4,
            m.scale,
        );
    } else if m.shock > 0.0 && ((game.time * 14.0).floor() as i64).rem_euclid(3) == 0 {
        blit_tinted(
            c,
            sheet,
            anim,
            m.dir,
            fi,
            sx,
            sy,
            rgba(255, 235, 130, 0.8),
            0.5,
            m.scale,
        );
    }
    if m.ignite > 0.0 {
        let fl = sheets.fx(FxKind::Flame);
        let fi = fl.frame_of(AnimId::A, game.time * 2.0 + m.x);
        blit(
            c,
            fl,
            AnimId::A,
            0,
            fi,
            sx,
            sy - 14.0 * m.scale,
            BlitOpts {
                alpha: 0.85,
                ..BlitOpts::new()
            },
        );
    }
}

fn draw_overlay_effects(c: &mut Canvas, game: &Game, sheets: &Sheets) {
    for e in &game.effects {
        match e {
            Effect::Sheet {
                fx,
                x,
                y,
                z,
                t,
                scale,
            } => {
                if *fx == FxKind::SlamDust || *fx == FxKind::FrostNova {
                    continue; // drawn in the sorted pass
                }
                let sheet = sheets.fx(*fx);
                let a = sheet.anim(AnimId::A).unwrap();
                let fi = ((t * a.fps).floor() as usize).min(a.frames - 1);
                blit(
                    c,
                    sheet,
                    AnimId::A,
                    0,
                    fi,
                    sx_of(game, *x, *y),
                    sy_of(game, *x, *y) - z,
                    BlitOpts {
                        scale: *scale,
                        ..BlitOpts::new()
                    },
                );
            }
            Effect::Arc { pts, t, seed, .. } => {
                let flick = (t * 40.0).floor() as u32;
                let mut rnd = Mulberry32::new(seed.wrapping_add(flick));
                for pass in 0..2 {
                    let col = if pass == 0 {
                        rgba(255, 240, 160, 0.9)
                    } else {
                        rgba(255, 255, 255, 0.9)
                    };
                    let lw = if pass == 0 { 2.0 } else { 1.0 };
                    for i in 0..pts.len().saturating_sub(1) {
                        let x0 = sx_of(game, pts[i].0, pts[i].1);
                        let y0 = sy_of(game, pts[i].0, pts[i].1) - 10.0;
                        let x1 = sx_of(game, pts[i + 1].0, pts[i + 1].1);
                        let y1 = sy_of(game, pts[i + 1].0, pts[i + 1].1) - 10.0;
                        let mut line = vec![(x0, y0)];
                        let segs = 4;
                        for s2 in 1..=segs {
                            let t2 = s2 as f32 / segs as f32;
                            let jx = if s2 == segs {
                                0.0
                            } else {
                                (rnd.next() - 0.5) * 10.0
                            };
                            let jy = if s2 == segs {
                                0.0
                            } else {
                                (rnd.next() - 0.5) * 8.0
                            };
                            line.push((lerp(x0, x1, t2) + jx, lerp(y0, y1, t2) + jy));
                        }
                        c.stroke_polyline(&line, lw, col);
                    }
                }
            }
            Effect::Meteor { x, y, t, ttl } => {
                // falling meteor streak
                let tt = t / ttl;
                let sx = sx_of(game, *x, *y);
                let sy = sy_of(game, *x, *y);
                let fall = (1.0 - tt) * 90.0;
                let sheet = sheets.proj(ProjKind::Fireball);
                let fi = ((t * 20.0).floor() as i64).rem_euclid(4) as usize;
                blit(
                    c,
                    sheet,
                    AnimId::A,
                    0,
                    fi,
                    sx + fall * 0.4,
                    sy - fall,
                    BlitOpts {
                        rot: 1.9,
                        scale: 1.3,
                        alpha: 1.0,
                    },
                );
                // target marker
                c.alpha = 0.5 + (game.time * 20.0).sin() * 0.2;
                c.stroke_ellipse(
                    sx.round(),
                    sy.round(),
                    10.0 * (1.0 - tt * 0.4),
                    5.0 * (1.0 - tt * 0.4),
                    1.0,
                    hex("#e0561f"),
                );
                c.alpha = 1.0;
            }
            Effect::LevelUp { x, y, t, ttl } => {
                let tt = t / ttl;
                c.alpha = 1.0 - tt;
                c.stroke_ellipse(
                    sx_of(game, *x, *y),
                    sy_of(game, *x, *y),
                    tt * 40.0,
                    tt * 20.0,
                    2.0,
                    hex("#ffd24a"),
                );
                c.alpha = 1.0;
            }
            // --- the shapes a slam leaves on the ground ---
            Effect::Shockwave {
                x,
                y,
                t,
                ttl,
                r0,
                r1,
                col,
            } => {
                if *t < 0.0 {
                    continue; // a staggered ring that has not started yet
                }
                let k = clamp01(t / ttl);
                let r = lerp(*r0, *r1, k.powf(0.6));
                let sx = sx_of(game, *x, *y);
                let sy = sy_of(game, *x, *y);
                c.alpha = (1.0 - k) * 0.9;
                c.stroke_ellipse(sx, sy, r * 32.0, r * 16.0, 2.0, *col);
                c.alpha = (1.0 - k) * 0.45;
                c.stroke_ellipse(sx, sy, r * 32.0 - 4.0, r * 16.0 - 2.0, 1.0, hex("#f0e8d8"));
                c.alpha = 1.0;
            }
            Effect::Spike { x, y, t, ttl, h, col } => {
                // out fast, back slow
                let k = clamp01(t / ttl);
                let up = if k < 0.3 { k / 0.3 } else { 1.0 - (k - 0.3) / 0.7 };
                let sx = sx_of(game, *x, *y).round();
                let sy = sy_of(game, *x, *y).round();
                let ht = h * up;
                if ht < 1.0 {
                    continue;
                }
                let dark = shade(*col, 0.55);
                for i in 0..(ht as i32) {
                    let f = i as f32 / ht;
                    let half = (1.0 - f) * 3.5 + 0.5;
                    c.fill_rect(sx - half, sy - i as f32, half * 2.0, 1.0, dark);
                    c.fill_rect(sx - half + 1.0, sy - i as f32, half, 1.0, *col);
                }
                c.fill_rect(sx - 1.0, sy - ht, 2.0, 1.0, hex("#f0e8d8"));
            }
            Effect::Fissure {
                x,
                y,
                ang,
                len,
                t,
                ttl,
                col,
            } => {
                let k = clamp01(t / ttl);
                let reach = len * (k * 2.5).min(1.0);
                c.alpha = (1.0 - k) * 0.9;
                let mut pts: Vec<(f32, f32)> = Vec::new();
                let steps = 8;
                for s in 0..=steps {
                    let f = s as f32 / steps as f32;
                    let d = reach * f;
                    let jitter = ((f * 9.0 + *x).sin()) * 0.22 * f;
                    let wx = x + (ang + jitter).cos() * d;
                    let wy = y + (ang + jitter).sin() * d;
                    pts.push((sx_of(game, wx, wy), sy_of(game, wx, wy)));
                }
                c.stroke_polyline(&pts, 2.0, *col);
                c.alpha = 1.0;
            }
            Effect::Bolt { x, y, t, ttl, col } => {
                let k = clamp01(t / ttl);
                let sx = sx_of(game, *x, *y);
                let sy = sy_of(game, *x, *y);
                let flick = (t * 60.0).floor() as u32;
                let mut rnd = Mulberry32::new(flick.wrapping_mul(2654435761));
                // a jagged column, brightest where it lands and thinning out
                // toward the sky it came from
                let top = sy - 132.0;
                let mut pts = vec![(sx, top)];
                for s in 1..=7 {
                    let f = s as f32 / 7.0;
                    let jx = if s == 7 { 0.0 } else { (rnd.next() - 0.5) * 13.0 };
                    pts.push((sx + jx, lerp(top, sy, f)));
                }
                for i in 0..pts.len().saturating_sub(1) {
                    let f = i as f32 / (pts.len() - 1) as f32;
                    c.alpha = (1.0 - k * 0.7) * (0.25 + f * 0.75);
                    c.stroke_polyline(&pts[i..i + 2], 3.0, *col);
                    c.stroke_polyline(&pts[i..i + 2], 1.0, hex("#ffffff"));
                }
                c.alpha = 1.0 - k * 0.7;
                c.stroke_ellipse(sx, sy, 26.0 * (1.0 + k), 13.0 * (1.0 + k), 1.0, *col);
                c.alpha = 1.0;
            }
            Effect::Ring { x, y, t, ttl, r, col } => {
                let k = clamp01(t / ttl);
                let sx = sx_of(game, *x, *y);
                let sy = sy_of(game, *x, *y);
                c.alpha = 0.4 + 0.4 * (game.time * 18.0).sin().abs();
                c.stroke_ellipse(sx, sy, r * 32.0, r * 16.0, 1.0, *col);
                c.alpha = 0.7;
                c.stroke_ellipse(
                    sx,
                    sy,
                    r * 32.0 * (1.0 - k),
                    r * 16.0 * (1.0 - k),
                    1.0,
                    *col,
                );
                c.alpha = 1.0;
            }
        }
    }
}

fn draw_particles(c: &mut Canvas, game: &Game) {
    for pt in &game.particles {
        let sx = sx_of(game, pt.x, pt.y);
        let sy = sy_of(game, pt.x, pt.y) - pt.z;
        if sx < -4.0 || sx > VIEW_WF + 4.0 || sy < -4.0 || sy > VIEW_HF + 4.0 {
            continue;
        }
        c.alpha = clamp01(pt.ttl * 2.0) * if pt.glow { 0.9 } else { 0.8 };
        c.fill_rect(sx.round(), sy.round(), pt.size, pt.size, pt.col);
    }
    c.alpha = 1.0;
}

fn draw_loot_beams(c: &mut Canvas, game: &Game) {
    let p = &game.player;
    for d in &game.drops {
        let (col, name) = match d.kind {
            DropKind::Gem(id) => (gem(id).color, gem(id).name),
            DropKind::Aura(id) => (aura(id).color, aura(id).name),
            _ => continue,
        };
        let sx = sx_of(game, d.x, d.y);
        let sy = sy_of(game, d.x, d.y);
        if sx < -20.0 || sx > VIEW_WF + 20.0 {
            continue;
        }
        c.alpha = 0.4 + (d.t * 4.0).sin() * 0.1;
        c.fill_rect_vgrad(
            (sx - 1.0).round(),
            (sy - 46.0).round(),
            2.0,
            44.0,
            sy - 46.0,
            sy,
            [0, 0, 0, 0],
            col,
        );
        c.alpha = 1.0;
        if dist(d.x, d.y, p.x, p.y) < 3.5 {
            c.text_s(name, sx, sy - 28.0, col, 1.0, Align::Center);
        }
    }
}

fn draw_floating_text(c: &mut Canvas, game: &Game) {
    for t in &game.texts {
        let sx = sx_of(game, t.x, t.y);
        let sy = sy_of(game, t.x, t.y) - 22.0 - t.t * 26.0;
        c.alpha = clamp01(1.4 - t.t * 1.5);
        c.text_s(
            &t.txt,
            sx,
            sy,
            t.col,
            if t.big { 2.0 } else { 1.0 },
            Align::Center,
        );
    }
    c.alpha = 1.0;
    // monster hp bars & rare names
    for m in &game.monsters {
        if m.dying >= 0.0 || (m.hp >= m.hp_max && !m.rare) || !m.aggroed {
            continue;
        }
        let sx = sx_of(game, m.x, m.y);
        let sy = sy_of(game, m.x, m.y) - 30.0 * m.scale;
        if sx < 0.0 || sx > VIEW_WF || sy < 0.0 || sy > VIEW_HF {
            continue;
        }
        let wd = if m.rare { 22.0 } else { 14.0 };
        c.fill_rect(
            (sx - wd / 2.0).round() - 1.0,
            sy.round() - 1.0,
            wd + 2.0,
            4.0,
            hex("#0a0810"),
        );
        c.fill_rect((sx - wd / 2.0).round(), sy.round(), wd, 2.0, hex("#3a0f12"));
        c.fill_rect(
            (sx - wd / 2.0).round(),
            sy.round(),
            (wd * clamp01(m.hp / m.hp_max)).round(),
            2.0,
            if m.rare {
                hex("#ffd24a")
            } else {
                hex("#c22a2a")
            },
        );
        if m.rare {
            c.text_s(
                m.name.as_deref().unwrap_or(""),
                sx,
                sy - 8.0,
                m.rare_col,
                1.0,
                Align::Center,
            );
        }
    }
}

fn draw_vignette(c: &mut Canvas, vignette: &Canvas, game: &Game) {
    let v = biome(game.world.biome).vignette;
    if v >= 0.99 {
        c.blit(vignette, 0, 0);
    } else if v > 0.02 {
        c.alpha = v;
        c.blit(vignette, 0, 0);
        c.alpha = 1.0;
    }
    let p = &game.player;
    if p.hurt_t > 0.0 {
        c.alpha = p.hurt_t * 0.9;
        c.stroke_rect(3.0, 3.0, VIEW_WF - 6.0, VIEW_HF - 6.0, 6.0, hex("#a01818"));
        c.alpha = 1.0;
    }
    // righteous fire tints the whole world the colour of what is burning you
    if game.player.auras[aura_index(AuraId::RighteousFire)] {
        c.alpha = 0.10 + 0.03 * (game.time * 3.0).sin();
        c.fill_rect(0.0, 0.0, VIEW_WF, VIEW_HF, hex("#e0561f"));
        c.alpha = 1.0;
    }
}

// --- UI -----------------------------------------------------------------------

fn draw_orb(
    c: &mut Canvas,
    cx: f32,
    cy: f32,
    r: f32,
    pct: f32,
    col_top: Rgba,
    col_bottom: Rgba,
    label: &str,
) {
    // glass back
    c.fill_circle(cx, cy, r, hex("#0c0a14"));
    // liquid, clipped to the glass
    let top = cy + r - pct * r * 2.0;
    c.fill_circle_vgrad(cx, cy, r - 1.0, top, top, cy + r, col_top, col_bottom);
    // the bright surface line sits on top of the liquid, still inside the glass
    c.fill_rect_in_circle(
        cx - r,
        top,
        r * 2.0,
        1.0,
        cx,
        cy,
        r - 1.0,
        rgba(255, 255, 255, 0.25),
    );
    // glass shine + gold rim
    c.stroke_circle(cx, cy, r, 2.0, hex("#8a6a3a"));
    c.stroke_circle(cx, cy, r, 1.0, hex("#c8a05a"));
    c.fill_rect(
        cx - r * 0.4,
        cy - r * 0.6,
        3.0,
        2.0,
        rgba(255, 255, 255, 0.18),
    );
    c.text_s(label, cx, cy - 2.0, hex("#f0e8d8"), 1.0, Align::Center);
}

fn draw_ui(c: &mut Canvas, game: &Game, sheets: &Sheets) {
    let p = &game.player;

    // A bright biome would swallow the HUD, so the top and bottom of the frame
    // fade to dark behind it. The middle of the screen stays untouched.
    c.fill_rect_vgrad(
        0.0,
        0.0,
        VIEW_WF,
        28.0,
        0.0,
        28.0,
        rgba(5, 4, 9, 0.55),
        [0, 0, 0, 0],
    );
    c.fill_rect_vgrad(
        0.0,
        VIEW_HF - 72.0,
        VIEW_WF,
        72.0,
        VIEW_HF - 72.0,
        VIEW_HF,
        [0, 0, 0, 0],
        rgba(5, 4, 9, 0.62),
    );

    // message log
    let mut my2 = VIEW_HF - 66.0;
    for m2 in game.msgs.iter().rev() {
        c.alpha = clamp01(m2.ttl);
        c.text_s(&m2.t, VIEW_WF / 2.0, my2, m2.col, 1.0, Align::Center);
        my2 -= 8.0;
    }
    c.alpha = 1.0;

    // orbs
    draw_orb(
        c,
        26.0,
        VIEW_HF - 26.0,
        17.0,
        clamp01(p.hp / p.hp_max),
        hex("#e04a3a"),
        hex("#7a1616"),
        &format!("{}", p.hp.ceil() as i32),
    );
    draw_orb(
        c,
        VIEW_WF - 26.0,
        VIEW_HF - 26.0,
        17.0,
        clamp01(p.mana / p.mana_max),
        hex("#4a7ae0"),
        hex("#16267a"),
        &format!("{}", p.mana.ceil() as i32),
    );
    // energy shield rides on top of the life orb as a thin arc
    if p.es_max > 0.0 {
        c.alpha = 0.85;
        c.stroke_circle(26.0, VIEW_HF - 26.0, 19.0, 1.0, hex("#1a2a4a"));
        let frac = clamp01(p.es / p.es_max);
        if frac > 0.0 {
            c.fill_rect(
                7.0,
                VIEW_HF - 48.0,
                (38.0 * frac).round(),
                2.0,
                hex("#6aa8ff"),
            );
        }
        c.alpha = 1.0;
    }

    // xp bar
    let xw = 170.0;
    let xx = VIEW_WF / 2.0 - xw / 2.0;
    let xy = VIEW_HF - 8.0;
    c.fill_rect(xx - 1.0, xy - 1.0, xw + 2.0, 5.0, hex("#0a0810"));
    c.fill_rect(xx, xy, xw, 3.0, hex("#2a2438"));
    c.fill_rect(
        xx,
        xy,
        (xw * clamp01(p.xp / xp_for(p.level))).round(),
        3.0,
        hex("#c8a05a"),
    );
    c.text_s(
        &format!("LV {}", p.level),
        xx - 8.0,
        xy - 1.0,
        hex("#c8b98a"),
        1.0,
        Align::Right,
    );
    c.text_s(
        &format!("{} KILLS", game.kills),
        xx + xw + 8.0,
        xy - 1.0,
        hex("#8a806c"),
        1.0,
        Align::Left,
    );

    // skill bar
    let n = SLOT_KEYS.len();
    let sw = 19.0;
    let bx = VIEW_WF / 2.0 - (n as f32 * sw) / 2.0;
    let by = VIEW_HF - 34.0;
    for i in 0..n {
        let x = bx + i as f32 * sw;
        // socket
        c.fill_rect(x, by, 17.0, 17.0, hex("#0c0a14"));
        c.stroke_rect(x + 0.5, by + 0.5, 16.0, 16.0, 1.0, hex("#3a3446"));
        if let Some(slot) = p.slots[i] {
            let def = gem(slot.id);
            c.blit(sheets.icon(def.key), (x + 2.0) as i32, (by + 2.0) as i32);
            // cooldown sweep
            let cd = p.cds[gem_index(slot.id)];
            if cd > 0.0 {
                c.fill_rect(
                    x + 1.0,
                    by + 1.0,
                    15.0,
                    (15.0 * clamp01(cd / def.cd.max(0.05))).round(),
                    rgba(8, 6, 14, 0.75),
                );
            }
            if p.mana < def.mana {
                c.fill_rect(x + 1.0, by + 1.0, 15.0, 15.0, rgba(30, 40, 120, 0.5));
            }
            if slot.lvl > 1 {
                c.text_s(
                    &format!("{}", slot.lvl),
                    x + 15.0,
                    by + 11.0,
                    hex("#ffd24a"),
                    1.0,
                    Align::Right,
                );
            }
            c.alpha = 0.6;
            c.stroke_rect(x + 0.5, by + 0.5, 16.0, 16.0, 1.0, def.color);
            c.alpha = 1.0;
        }
        c.text_s(
            SLOT_KEYS[i].label,
            x + 8.0,
            by + 19.0,
            hex("#8a806c"),
            1.0,
            Align::Center,
        );
    }

    // equipment panel — what you are wearing, and what it is called
    let eq_order = [SlotKind::Helm, SlotKind::Body, SlotKind::Weapon];
    for (i, slot) in eq_order.into_iter().enumerate() {
        let id = p.eq.get(slot);
        let it = item(id);
        let x = 4.0 + i as f32 * 17.0;
        let y = 4.0;
        c.fill_rect(x, y, 15.0, 15.0, hex("#0c0a14"));
        c.stroke_rect(x + 0.5, y + 0.5, 14.0, 14.0, 1.0, hex("#3a3446"));
        c.blit(
            &sheets.item_icons[id].img,
            (x - 1.0) as i32,
            (y - 1.0) as i32,
        );
        if it.tier > 0 {
            c.alpha = 0.7;
            c.stroke_rect(x + 0.5, y + 0.5, 14.0, 14.0, 1.0, TIER_COL[it.tier]);
            c.alpha = 1.0;
        }
    }
    // the auras that are running, next to the gear
    let mut ax = 4.0 + 3.0 * 17.0 + 4.0;
    for (i, id) in AURA_ORDER.iter().enumerate() {
        if !p.auras[i] {
            continue;
        }
        let d = aura(*id);
        c.alpha = 0.25;
        c.fill_rect(ax, 4.0, 15.0, 15.0, d.color);
        c.alpha = 1.0;
        c.blit(sheets.icon(d.key), (ax + 1.0) as i32, 5);
        c.alpha = 0.8;
        c.stroke_rect(ax + 0.5, 4.5, 14.0, 14.0, 1.0, d.color);
        c.alpha = 1.0;
        ax += 17.0;
    }

    let wq = weapon_of(p);
    c.text_s(wq.name, 4.0, 22.0, TIER_COL[wq.tier], 1.0, Align::Left);

    // crossbow magazine
    if wq.ammo > 0 {
        for i in 0..wq.ammo {
            let bx2 = 4.0 + i as f32 * 5.0;
            let by2 = 30.0;
            c.fill_rect(
                bx2,
                by2,
                3.0,
                5.0,
                if i < p.ammo {
                    hex("#c8d2dd")
                } else {
                    hex("#3a3446")
                },
            );
        }
        if p.reload_t > 0.0 {
            let rw = (28.0 * (1.0 - p.reload_t / wq.reload)).round();
            c.fill_rect(4.0, 38.0, 28.0, 3.0, hex("#0a0810"));
            c.fill_rect(4.0, 38.0, rw, 3.0, hex("#c8a05a"));
            c.text_s("RELOAD", 36.0, 37.0, hex("#c8a05a"), 1.0, Align::Left);
        }
    }

    // --- the map you are in, and how far through it you are ---
    if let Some(l) = &game.level {
        let bw = 128.0;
        let bx = VIEW_WF / 2.0 - bw / 2.0;
        c.text_s(
            &format!("{}  -  TIER {}  -  {}", l.name, l.tier, biome(l.biome).name),
            VIEW_WF / 2.0,
            5.0,
            hex("#c8b98a"),
            1.0,
            Align::Center,
        );
        let frac = clamp01(l.kills as f32 / l.goal as f32);
        c.fill_rect(bx - 1.0, 14.0, bw + 2.0, 5.0, hex("#0a0810"));
        c.fill_rect(bx, 15.0, bw, 3.0, hex("#2a2438"));
        c.fill_rect(
            bx,
            15.0,
            (bw * frac).round(),
            3.0,
            if l.portal.is_some() {
                hex("#c86bff")
            } else {
                hex("#a83232")
            },
        );
        c.text_s(
            &if l.portal.is_some() {
                "CLEARED - RETURN THROUGH THE PORTAL".to_string()
            } else {
                format!("{} / {} SLAIN", l.kills.min(l.goal), l.goal)
            },
            VIEW_WF / 2.0,
            21.0,
            if l.portal.is_some() {
                hex("#c86bff")
            } else {
                hex("#6a6478")
            },
            1.0,
            Align::Center,
        );
    }

    // dash indicator
    let dc = clamp01(1.0 - p.dash_cd / 0.9);
    c.text_s(
        "SPACE",
        40.0,
        VIEW_HF - 52.0,
        if dc >= 1.0 {
            hex("#c8b98a")
        } else {
            hex("#4a4456")
        },
        1.0,
        Align::Center,
    );
    c.fill_rect(24.0, VIEW_HF - 45.0, 32.0, 3.0, hex("#0a0810"));
    c.fill_rect(
        24.0,
        VIEW_HF - 45.0,
        (32.0 * dc).round(),
        3.0,
        if dc >= 1.0 {
            hex("#c8a05a")
        } else {
            hex("#5a5468")
        },
    );

    // an unspent passive point is worth nagging about
    if p.points > 0 {
        c.alpha = 0.6 + 0.4 * (game.time * 3.0).sin();
        c.text_s(
            &format!("{} PASSIVE POINT{} - PRESS T", p.points, if p.points == 1 { "" } else { "S" }),
            VIEW_WF / 2.0,
            VIEW_HF - 78.0,
            hex("#ffd24a"),
            1.0,
            Align::Center,
        );
        c.alpha = 1.0;
    }

    if game.state == GameState::Dead {
        draw_dead_screen(c, game);
    }
}

fn draw_cursor(c: &mut Canvas, game: &Game, input: &Input) {
    let x = input.mx.round();
    let y = input.my.round();
    c.fill_rect(x - 4.0, y - 1.0, 9.0, 3.0, hex("#0a0810"));
    c.fill_rect(x - 1.0, y - 4.0, 3.0, 9.0, hex("#0a0810"));
    let col = if game.state == GameState::Play {
        hex("#e8d8a0")
    } else {
        hex("#c8c8c8")
    };
    c.fill_rect(x - 3.0, y, 7.0, 1.0, col);
    c.fill_rect(x, y - 3.0, 1.0, 7.0, col);
}

fn draw_title(c: &mut Canvas, game: &Game) {
    c.fill_rect(0.0, 0.0, VIEW_WF, VIEW_HF, rgba(5, 4, 9, 0.55));
    let cx = VIEW_WF / 2.0;
    c.text_s(
        "ASHEN EXILE",
        cx + 2.0,
        42.0,
        hex("#3a1414"),
        5.0,
        Align::Center,
    );
    c.text_s("ASHEN EXILE", cx, 40.0, hex("#e05a3a"), 5.0, Align::Center);
    c.text_s(
        "A GRIM TALE OF GEMS AND GRAVES",
        cx,
        76.0,
        hex("#9a8f7a"),
        1.0,
        Align::Center,
    );
    for (i, line) in [
        "WASD - MOVE          SPACE - DASH",
        "MOUSE - AIM AND ATTACK",
        "Q E F C 1 2 3 - SKILL GEMS",
        "R - INVENTORY        G - GEM LIBRARY",
        "T - PASSIVE TREE     P - CHARACTER SHEET",
        "ESC - MENU     M - AREA MAP     N - MUTE",
    ]
    .into_iter()
    .enumerate()
    {
        c.text_s(
            line,
            cx,
            104.0 + i as f32 * 10.0,
            hex("#c8b98a"),
            1.0,
            Align::Center,
        );
    }
    c.text_s(
        "PICK A MAP OFF THE ATLAS. KILL YOUR QUOTA. TAKE THE PORTAL HOME.",
        cx,
        180.0,
        hex("#8a806c"),
        1.0,
        Align::Center,
    );
    if ((game.time * 2.0).floor() as i64).rem_euclid(2) == 0 {
        c.text_s(
            "CLICK TO BEGIN",
            cx,
            200.0,
            hex("#ffd24a"),
            2.0,
            Align::Center,
        );
    }
}

fn draw_dead_screen(c: &mut Canvas, game: &Game) {
    c.fill_rect(0.0, 0.0, VIEW_WF, VIEW_HF, rgba(10, 4, 6, 0.6));
    let cx = VIEW_WF / 2.0;
    c.text_s(
        "YOU HAVE DIED",
        cx + 2.0,
        92.0,
        hex("#2a0808"),
        4.0,
        Align::Center,
    );
    c.text_s(
        "YOU HAVE DIED",
        cx,
        90.0,
        hex("#c22a2a"),
        4.0,
        Align::Center,
    );
    c.text_s(
        &format!("LEVEL {}  -  {} KILLS", game.player.level, game.kills),
        cx,
        126.0,
        hex("#c8b98a"),
        1.0,
        Align::Center,
    );
    if ((game.time * 2.0).floor() as i64).rem_euclid(2) == 0 {
        c.text_s(
            "PRESS ENTER TO RETURN TO THE ATLAS",
            cx,
            150.0,
            hex("#ffd24a"),
            1.0,
            Align::Center,
        );
    }
}


/// `--anim-demo` — the exile's whole animation set, played through the game's
/// own blitter. Four facings across and two down, cycling through every
/// animation in turn, so a sprite that is wrong in one direction or one frame
/// has nowhere to hide.
pub fn draw_anim_demo(g: &mut Renderer, game: &Game, sheets: &Sheets) {
    let c = &mut g.frame;
    c.fill(hex("#121019"));
    let sheet = sheets.player(&game.player.eq);

    // one animation at a time, long enough to watch a cycle through
    let per = 2.6f32;
    let list = crate::player_art::ANIMS;
    let which = ((game.time / per) as usize) % list.len();
    let (id, frames, fps, looping) = list[which];
    let local = game.time % per;

    // a checkerboard behind the sprites, so their silhouette and their
    // transparent edges are both visible
    for y in 0..VIEW_H {
        for x in 0..VIEW_W {
            if ((x / 8) + (y / 8)) % 2 == 0 {
                c.fill_rect(x as f32, y as f32, 1.0, 1.0, hex("#181624"));
            }
        }
    }

    // direction 0 is world +x, which the isometric projection puts down and to
    // the right — south-east on screen, not east
    let names = ["SE", "S", "SW", "W", "NW", "N", "NE", "E"];
    let cw = 112.0;
    let ch = 96.0;
    let x0 = (VIEW_WF - cw * 4.0) / 2.0;
    let y0 = 26.0;
    for (d, name) in names.iter().enumerate() {
        let cx = x0 + (d % 4) as f32 * cw + cw / 2.0;
        let cy = y0 + (d / 4) as f32 * ch + ch - 18.0;
        c.stroke_rect(cx - cw / 2.0 + 2.0, cy - ch + 20.0, cw - 4.0, ch - 6.0, 1.0, hex("#241f30"));
        // the ground line, so the anchor can be checked by eye
        c.fill_rect(cx - 16.0, cy, 32.0, 1.0, hex("#3a3446"));
        let tv = if looping {
            local
        } else {
            clamp(local / (frames as f32 / fps).max(0.2), 0.0, 0.999)
        };
        let fi = sheet.frame_of(id, tv);
        blit(c, sheet, id, d, fi, cx, cy, BlitOpts::new());
        c.text_s(name, cx, cy + 4.0, hex("#5a5468"), 1.0, Align::Center);
    }

    let label = match id {
        AnimId::Idle => "IDLE",
        AnimId::Run => "RUN - FORWARD",
        AnimId::RunBack => "RUN - BACKWARD",
        AnimId::RunSideL => "RUN - SIDE-STEP LEFT",
        AnimId::RunSideR => "RUN - SIDE-STEP RIGHT",
        AnimId::Melee => "MELEE - GREATSWORD SLASH",
        AnimId::Cast => "CAST",
        AnimId::Slam => "SLAM - JUMP ATTACK",
        AnimId::Leap => "LEAP",
        AnimId::Dash => "DASH - SLIDE",
        AnimId::Reload => "DRAW THE GREATSWORD",
        _ => "?",
    };
    c.text_s(label, VIEW_WF / 2.0, 6.0, hex("#ffd24a"), 2.0, Align::Center);
    c.text_s(
        &format!(
            "{} OF {}   {} FRAMES AT {} FPS   {}",
            which + 1,
            list.len(),
            frames,
            fps as i32,
            if looping { "LOOPING" } else { "ONE-SHOT" }
        ),
        VIEW_WF / 2.0,
        VIEW_HF - 10.0,
        hex("#8a806c"),
        1.0,
        Align::Center,
    );
}

/// `?sheets` — the spritesheet inspector, scrolling the baked sheets past
pub fn draw_sheet_debug(g: &mut Renderer, game: &Game, sheets: &Sheets) {
    let c = &mut g.frame;
    c.fill(hex("#181622"));
    let mut x = 2;
    let player = sheets.player(&game.player.eq);
    for s in [player, &sheets.zombie, &sheets.skeleton] {
        let scroll = ((game.time * 30.0) as i32).rem_euclid((s.img.h - VIEW_H).max(1));
        c.blit(&s.img, x, 2 - scroll);
        x += s.img.w + 4;
    }
    c.blit(&sheets.fx(FxKind::Explosion).img, x, 4);
    c.blit(&sheets.fx(FxKind::FrostNova).img, x, 60);
    c.blit(&sheets.fx(FxKind::SlamDust).img, x, 140);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Aiming east, the gait should follow where the feet are actually going.
    #[test]
    fn gait_follows_movement_relative_to_aim() {
        let e = 0.0; // aiming along world +x
        let d = std::f32::consts::FRAC_1_SQRT_2;
        assert_eq!(gait(e, 1.0, 0.0), AnimId::Run, "straight at it");
        assert_eq!(gait(e, d, d), AnimId::Run, "45 degrees off still reads forward");
        assert_eq!(gait(e, d, -d), AnimId::Run);
        assert_eq!(gait(e, -1.0, 0.0), AnimId::RunBack, "straight away from it");
        assert_eq!(gait(e, -d, d), AnimId::RunBack, "135 degrees off reads backward");
        assert_eq!(gait(e, -d, -d), AnimId::RunBack);
        assert_eq!(gait(e, 0.0, 1.0), AnimId::RunSideR, "square across it");
        assert_eq!(gait(e, 0.0, -1.0), AnimId::RunSideL);
    }

    /// And the same holds whichever way the exile happens to be looking.
    #[test]
    fn gait_is_the_same_in_every_facing() {
        for i in 0..8 {
            let aim = i as f32 * TAU / 8.0;
            for (dx, dy, want) in [
                (1.0f32, 0.0f32, AnimId::Run),
                (-1.0, 0.0, AnimId::RunBack),
                (0.0, 1.0, AnimId::RunSideR),
                (0.0, -1.0, AnimId::RunSideL),
            ] {
                // rotate the movement into this facing
                let (c, s) = (aim.cos(), aim.sin());
                let (mx, my) = (dx * c - dy * s, dx * s + dy * c);
                assert_eq!(gait(aim, mx, my), want, "facing {i}");
            }
        }
    }
}
