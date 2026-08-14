// ---------------------------------------------------------------------------
// game.rs — simulation step, isometric rendering, dynamic lighting and UI.
// The render half draws onto a 480x270 CPU canvas exactly the way the JS drew
// onto its 2d context; main.rs hands that buffer to Bevy as a texture.
// ---------------------------------------------------------------------------

use crate::canvas::Canvas;
use crate::entities::*;
use crate::gearmenu::{self, GearMenu};
use crate::items::*;
use crate::sfx::SfxId;
use crate::skills::*;
use crate::sprites::*;
use crate::state::*;
use crate::util::*;
use crate::world::{gen_world, try_move, MAP_H, MAP_W};

// --- input ------------------------------------------------------------------

#[derive(Default, Clone)]
pub struct Input {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub space: bool,
    /// q e r f 1 2 3 — the seven keyed gem slots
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
    pub esc: bool,
    pub enter: bool,
    pub m: bool,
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
    let player = new_player();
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
    }
}

/// The title screen runs over a live world, so boot spawns a few packs.
pub fn boot_world(game: &mut Game) {
    for _ in 0..10 {
        let x = game.rng.range(10.0, MAP_W as f32 - 10.0);
        let y = game.rng.range(10.0, MAP_H as f32 - 10.0);
        spawn_pack(game, x, y, false);
    }
}

pub fn start_run(game: &mut Game, sheets: &mut Sheets) {
    game.monsters.clear();
    game.projectiles.clear();
    game.effects.clear();
    game.decals.clear();
    game.texts.clear();
    game.drops.clear();
    game.particles.clear();
    game.timers.clear();
    game.fx_lights.clear();
    game.kills = 0;
    game.msgs.clear();
    game.time = 0.0;
    game.world = gen_world(&mut game.rng, sheets);
    game.player = new_player();
    if let Some(eq) = game.start_eq {
        game.player.eq = eq;
        recalc_eq(&mut game.player);
    }
    sheets.ensure_player_sheet(&game.player.eq);
    let pool = gem_drop_pool();
    let start = *game.rng.pick(&pool);
    add_gem(game, start);
    // initial packs scattered away from spawn
    for _ in 0..16 {
        let mut x = game.rng.range(6.0, MAP_W as f32 - 6.0);
        let mut y = game.rng.range(6.0, MAP_H as f32 - 6.0);
        let mut tries = 0;
        while dist(x, y, game.player.x, game.player.y) < 12.0 && tries < 40 {
            tries += 1;
            x = game.rng.range(6.0, MAP_W as f32 - 6.0);
            y = game.rng.range(6.0, MAP_H as f32 - 6.0);
        }
        spawn_pack(game, x, y, false);
    }
    game.next_wave = 18.0;
    game.state = GameState::Play;
    game.msg("THE ASHEN MOOR HUNGERS. SURVIVE.", hex("#9a8f7a"));
    if game.demo {
        for id in gem_drop_pool() {
            if game.player.gems[gem_index(id)] == 0 {
                add_gem(game, id);
            }
        }
        for _ in 0..3 {
            let x = game.player.x + game.rng.range(-7.0, 7.0);
            let y = game.player.y + game.rng.range(-7.0, 7.0);
            spawn_pack(game, x, y, true);
        }
    }
}

// --- player update -------------------------------------------------------------

/// the default attack borrows its timing from the equipped weapon, so a
/// crossbow snaps and a greataxe winds up
fn attack_timing(p: &Player, id: GemId) -> (f32, f32) {
    if id != GemId::Strike {
        let g = gem(id);
        return (g.ct, g.hit_frac);
    }
    let w = weapon_of(p);
    (w.ct, w.hit_frac)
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
    if p.lock > 0.0 || p.dash > 0.0 || p.reload_t > 0.0 {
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

fn update_player(game: &mut Game, input: &Input, dt: f32) {
    if game.player.hp <= 0.0 {
        return;
    }
    {
        let p = &mut game.player;
        p.hp = p.hp_max.min(p.hp + 2.2 * dt);
        p.mana = p.mana_max.min(p.mana + 9.0 * dt);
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
    } else if game.player.lock <= 0.0 {
        if wv.0 != 0.0 || wv.1 != 0.0 {
            let (mut x, mut y, r, spd) = {
                let p = &game.player;
                (p.x, p.y, p.r, p.speed)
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
            p.anim = AnimId::Run;
        } else {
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
                let dmg = gem_dmg(game, 8.0, lvl);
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

    // pickups
    let mut i = game.drops.len();
    while i > 0 {
        i -= 1;
        game.drops[i].t += dt;
        if game.drops[i].grace > 0.0 {
            game.drops[i].grace -= dt;
            continue; // don't re-grab what you just swapped off
        }
        let (dx, dy, kind) = {
            let d = &game.drops[i];
            (d.x, d.y, d.kind)
        };
        if dist(dx, dy, game.player.x, game.player.y) >= 0.8 {
            continue;
        }
        match kind {
            DropKind::Item(id) => {
                if game.player.pickup_cd > 0.0 {
                    continue; // one swap per pass, or you ping-pong on a pile
                }
                let prev = equip_item(&mut game.player, id);
                game.player.pickup_cd = 0.8;
                game.sfx(SfxId::Equip);
                let it = item(id);
                game.msg(format!("EQUIPPED: {}", it.name), TIER_COL[it.tier]);
                let (px, py) = (game.player.x, game.player.y);
                game.add_text(px, py, it.name, TIER_COL[it.tier], false);
                if let Some(prev) = prev {
                    let x = px + game.rng.range(-0.7, 0.7);
                    let y = py + game.rng.range(-0.7, 0.7);
                    let di = drop_item(game, x, y, prev);
                    game.drops[di].grace = 3.0; // leave room to walk off it
                }
            }
            DropKind::Gem(id) => add_gem(game, id),
            DropKind::HpOrb => {
                let p = &mut game.player;
                p.hp = p.hp_max.min(p.hp + p.hp_max * 0.25);
                game.sfx(SfxId::Pickup);
                let (px, py) = (game.player.x, game.player.y);
                game.add_text(px, py, "LIFE", hex("#e05a5a"), false);
            }
            DropKind::MpOrb => {
                let p = &mut game.player;
                p.mana = p.mana_max.min(p.mana + p.mana_max * 0.4);
                game.sfx(SfxId::Pickup);
                let (px, py) = (game.player.x, game.player.y);
                game.add_text(px, py, "MANA", hex("#5a8ae0"), false);
            }
        }
        game.drops.remove(i);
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
    update_monsters(game, dt, sheets);
    update_projectiles(game, dt);
    update_effects(game, dt, &|fx: FxKind| {
        let a = sheets.fx(fx).anim(AnimId::A).unwrap();
        (a.frames, a.fps)
    });

    // wave director
    if game.time > game.next_wave && game.monsters.len() < 60 && game.player.hp > 0.0 {
        game.next_wave = game.time + game.rng.range(14.0, 20.0);
        let a = game.rng.range(0.0, TAU);
        let d1 = game.rng.range(13.0, 17.0);
        let d2 = game.rng.range(13.0, 17.0);
        let x = clamp(game.player.x + a.cos() * d1, 4.0, MAP_W as f32 - 4.0);
        let y = clamp(game.player.y + a.sin() * d2, 4.0, MAP_H as f32 - 4.0);
        let deep = game.player.level >= 5;
        spawn_pack(game, x, y, deep);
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
    // drifting embers
    if game.rng.chance(dt * 5.0) {
        let x = game.player.x + game.rng.range(-8.0, 8.0);
        let y = game.player.y + game.rng.range(-8.0, 8.0);
        let z = game.rng.range(0.0, 6.0);
        let vx = game.rng.range(-0.3, 0.3);
        let vy = game.rng.range(-0.3, 0.3);
        let vz = game.rng.range(2.0, 5.0);
        let col = *game
            .rng
            .pick(&[hex("#ff9a3c"), hex("#e0561f"), hex("#ffd27a")]);
        let ttl = game.rng.range(1.5, 3.0);
        game.particles.push(Particle {
            x,
            y,
            z,
            vx,
            vy,
            vz,
            grav: -1.0,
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
    input.up = (game.time * 0.7).sin() > 0.0;
    input.right = (game.time * 0.7).cos() > 0.0;
    input.down = !input.up;
    input.left = !input.right;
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
        if anim == AnimId::Run {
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
    Prop(usize),
    Drop(usize),
    Monster(usize),
    Player,
    Proj(usize),
    GroundFx(usize),
}

pub fn render(
    g: &mut Renderer,
    game: &mut Game,
    sheets: &mut Sheets,
    menu: &mut GearMenu,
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

    let c = &mut g.frame;
    c.fill(hex("#07060c"));

    let w = &game.world;

    // ---- ground tiles ----
    for ty in 0..w.h {
        for tx in 0..w.w {
            let sx = sx_of(game, tx as f32, ty as f32);
            let sy = sy_of(game, tx as f32, ty as f32);
            if sx < -34.0 || sx > VIEW_WF + 2.0 || sy < -18.0 || sy > VIEW_HF + 2.0 {
                continue;
            }
            let t = w.tiles[(ty * w.w + tx) as usize] as usize;
            c.blit(
                &sheets.tiles[t],
                (sx - 16.0).round() as i32,
                sy.round() as i32,
            );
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

    // ---- build the depth-sorted draw list ----
    let mut list: Vec<(f32, Draw)> = Vec::new();

    for (i, pr) in w.props.iter().enumerate() {
        let sx = sx_of(game, pr.x, pr.y);
        let sy = sy_of(game, pr.x, pr.y);
        if sx < -40.0 || sx > VIEW_WF + 40.0 || sy < -60.0 || sy > VIEW_HF + 40.0 {
            continue;
        }
        list.push((sy, Draw::Prop(i)));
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
                let sy = sy_of(game, p.x, p.y);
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
                draw_shadow(c, sx, sy - 1.0, 6.0, 3.0);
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
    light.fill(hex("#5b5880"));
    let p = &game.player;
    light.add_light(
        sx_of(game, p.x, p.y),
        sy_of(game, p.x, p.y) - 8.0,
        135.0,
        rgba(255, 225, 185, 0.9),
    );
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
        if matches!(d.kind, DropKind::Gem(_)) {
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
    g.frame.multiply_from(light);

    // ---- emissive / overlay effects (after lighting) ----
    let c = &mut g.frame;
    draw_overlay_effects(c, game, sheets);
    draw_particles(c, game);
    draw_loot_beams(c, game);
    draw_floating_text(c, game);
    draw_vignette(c, &g.vignette, game);
    if game.state != GameState::Title {
        if menu.open {
            // the menu replaces the HUD while it is up
            gearmenu::draw(c, menu, game, sheets, input.mx, input.my);
        } else {
            draw_ui(c, game, sheets);
        }
        draw_cursor(c, game, input);
    } else {
        draw_title(c, game);
        draw_cursor(c, game, input);
    }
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
        let DropKind::Gem(id) = d.kind else { continue };
        let sx = sx_of(game, d.x, d.y);
        let sy = sy_of(game, d.x, d.y);
        if sx < -20.0 || sx > VIEW_WF + 20.0 {
            continue;
        }
        let col = gem(id).color;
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
            c.text_s(gem(id).name, sx, sy - 28.0, col, 1.0, Align::Center);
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
    c.blit(vignette, 0, 0);
    let p = &game.player;
    if p.hurt_t > 0.0 {
        c.alpha = p.hurt_t * 0.9;
        c.stroke_rect(3.0, 3.0, VIEW_WF - 6.0, VIEW_HF - 6.0, 6.0, hex("#a01818"));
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
                    (15.0 * clamp01(cd / def.cd)).round(),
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
        52.0,
        hex("#3a1414"),
        5.0,
        Align::Center,
    );
    c.text_s("ASHEN EXILE", cx, 50.0, hex("#e05a3a"), 5.0, Align::Center);
    c.text_s(
        "A GRIM TALE OF GEMS AND GRAVES",
        cx,
        86.0,
        hex("#9a8f7a"),
        1.0,
        Align::Center,
    );
    for (i, line) in [
        "WASD - MOVE",
        "MOUSE - AIM AND ATTACK",
        "Q E R F 1 2 3 - SKILL GEMS",
        "SPACE - DASH      M - MUTE",
        "WALK OVER GEAR TO EQUIP IT",
        "G - GEAR TEST MENU",
    ]
    .into_iter()
    .enumerate()
    {
        c.text_s(
            line,
            cx,
            120.0 + i as f32 * 10.0,
            hex("#c8b98a"),
            1.0,
            Align::Center,
        );
    }
    c.text_s(
        "SLAY THE DAMNED. TAKE THEIR GEMS AND THEIR ARMS.",
        cx,
        184.0,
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
            "PRESS ENTER TO RESURRECT",
            cx,
            150.0,
            hex("#ffd24a"),
            1.0,
            Align::Center,
        );
    }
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
