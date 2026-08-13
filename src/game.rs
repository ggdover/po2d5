// ---------------------------------------------------------------------------
// game.rs — main loop glue, input, isometric rendering, dynamic lighting, UI
// ---------------------------------------------------------------------------

use crate::entities::*;
use crate::sfx::Sfx;
use crate::skills::*;
use crate::sprites::*;
use crate::state::*;
use crate::util::*;
use crate::world::{gen_world, MAP_H, MAP_W};
use macroquad::prelude::*;

// --- assets bag ---------------------------------------------------------------

pub struct Assets {
    pub sheets: Sheets,
    pub sfx: Sfx,
    pub light_tex: Texture2D,
    pub vignette_tex: Texture2D,
    pub mat_add: Material,
    pub mat_mul: Material,
    pub scene_rt: RenderTarget,
    pub light_rt: RenderTarget,
}

const VS: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    uv = texcoord;
    color = color0 / 255.0;
}"#;

const FS_ADD: &str = r#"#version 100
varying lowp vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
void main() {
    lowp vec4 t = texture2D(Texture, uv);
    gl_FragColor = vec4(t.rgb * color.rgb * t.a * color.a, 1.0);
}"#;

const FS_MUL: &str = r#"#version 100
varying lowp vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
void main() {
    lowp vec4 t = texture2D(Texture, uv);
    gl_FragColor = vec4(t.rgb, 1.0);
}"#;

fn bake_light_tex() -> Texture2D {
    let size = 128usize;
    let mut c = crate::canvas::Canvas::new(size as i32, size as i32);
    let half = size as f32 / 2.0;
    for y in 0..size {
        for x in 0..size {
            let d = dist(x as f32 + 0.5, y as f32 + 0.5, half, half) / half;
            // canvas radial gradients fade rgb and alpha together; squared
            // alpha reproduces that premultiplied falloff with one channel
            let a = (1.0 - d).clamp(0.0, 1.0).powi(2);
            let i = (y * size + x) * 4;
            c.px[i] = 255;
            c.px[i + 1] = 255;
            c.px[i + 2] = 255;
            c.px[i + 3] = (a * 255.0) as u8;
        }
    }
    let t = c.to_texture();
    t.set_filter(FilterMode::Linear);
    t
}

fn bake_vignette() -> Texture2D {
    let (w, h) = (VIEW_W as usize, VIEW_H as usize);
    let mut c = crate::canvas::Canvas::new(w as i32, h as i32);
    let r0 = VIEW_H * 0.45;
    let r1 = VIEW_W * 0.62;
    for y in 0..h {
        for x in 0..w {
            let d = dist(x as f32, y as f32, VIEW_W / 2.0, VIEW_H / 2.0);
            let t = ((d - r0) / (r1 - r0)).clamp(0.0, 1.0);
            let i = (y * w + x) * 4;
            c.px[i] = 5;
            c.px[i + 1] = 4;
            c.px[i + 2] = 10;
            c.px[i + 3] = (t * 0.75 * 255.0) as u8;
        }
    }
    c.to_texture()
}

pub fn build_assets(sheets: Sheets, sfx: Sfx) -> Assets {
    use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation, PipelineParams};
    let mat_add = load_material(
        ShaderSource::Glsl {
            vertex: VS,
            fragment: FS_ADD,
        },
        MaterialParams {
            pipeline_params: PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::One,
                    BlendFactor::One,
                )),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .expect("additive material");
    let mat_mul = load_material(
        ShaderSource::Glsl {
            vertex: VS,
            fragment: FS_MUL,
        },
        MaterialParams {
            pipeline_params: PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(BlendValue::DestinationColor),
                    BlendFactor::Zero,
                )),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .expect("multiply material");

    let scene_rt = render_target(VIEW_W as u32, VIEW_H as u32);
    scene_rt.texture.set_filter(FilterMode::Nearest);
    let light_rt = render_target(VIEW_W as u32, VIEW_H as u32);
    light_rt.texture.set_filter(FilterMode::Linear);

    Assets {
        sheets,
        sfx,
        light_tex: bake_light_tex(),
        vignette_tex: bake_vignette(),
        mat_add,
        mat_mul,
        scene_rt,
        light_rt,
    }
}

// --- input ---------------------------------------------------------------------

#[derive(Default)]
pub struct Input {
    pub mx: f32, // view-space mouse
    pub my: f32,
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub dash: bool,
    pub lmb: bool,
    pub rmb: bool,
    pub slot_keys: [bool; 7], // Q E R F 1 2 3
}

pub fn read_input(scale: f32, off_x: f32, off_y: f32) -> Input {
    let (mx, my) = mouse_position();
    Input {
        mx: ((mx - off_x) / scale).clamp(0.0, VIEW_W),
        my: ((my - off_y) / scale).clamp(0.0, VIEW_H),
        up: is_key_down(KeyCode::W),
        down: is_key_down(KeyCode::S),
        left: is_key_down(KeyCode::A),
        right: is_key_down(KeyCode::D),
        dash: is_key_down(KeyCode::Space),
        lmb: is_mouse_button_down(MouseButton::Left),
        rmb: is_mouse_button_down(MouseButton::Right),
        slot_keys: [
            is_key_down(KeyCode::Q),
            is_key_down(KeyCode::E),
            is_key_down(KeyCode::R),
            is_key_down(KeyCode::F),
            is_key_down(KeyCode::Key1),
            is_key_down(KeyCode::Key2),
            is_key_down(KeyCode::Key3),
        ],
    }
}

fn mouse_world(g: &Game, input: &Input) -> (f32, f32) {
    let sx = input.mx + g.cam.x - VIEW_W / 2.0;
    let sy = input.my + g.cam.y - VIEW_H / 2.0;
    (s2wx(sx, sy), s2wy(sx, sy))
}

// --- game setup ------------------------------------------------------------------

pub fn new_game(sheets: &Sheets, demo: bool) -> Game {
    let mut rng = Rng::new();
    let world = gen_world(sheets, &mut rng);
    let player = new_player();
    let cam = Cam {
        x: w2sx(player.x, player.y),
        y: w2sy(player.x, player.y),
        shake: 0.0,
    };
    let mut g = Game {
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
        next_wave: 0.0,
        shx: 0.0,
        shy: 0.0,
        rng,
        next_monster_id: 0,
        demo,
        demo_next: 0.0,
    };
    for _ in 0..10 {
        let x = g.rng.range(10.0, MAP_W as f32 - 10.0);
        let y = g.rng.range(10.0, MAP_H as f32 - 10.0);
        spawn_pack(&mut g, x, y, false);
    }
    g
}

pub fn start_run(g: &mut Game, assets: &Assets) {
    g.monsters.clear();
    g.projectiles.clear();
    g.effects.clear();
    g.decals.clear();
    g.texts.clear();
    g.drops.clear();
    g.particles.clear();
    g.timers.clear();
    g.fx_lights.clear();
    g.kills = 0;
    g.msgs.clear();
    g.time = 0.0;
    g.world = gen_world(&assets.sheets, &mut g.rng);
    g.player = new_player();
    let pool = gem_drop_pool();
    let start = *g.rng.pick(&pool);
    add_gem(g, &assets.sfx, start);
    // initial packs scattered away from spawn
    for _ in 0..16 {
        let mut x = g.rng.range(6.0, MAP_W as f32 - 6.0);
        let mut y = g.rng.range(6.0, MAP_H as f32 - 6.0);
        let mut tries = 0;
        while dist(x, y, g.player.x, g.player.y) < 12.0 && tries < 40 {
            tries += 1;
            x = g.rng.range(6.0, MAP_W as f32 - 6.0);
            y = g.rng.range(6.0, MAP_H as f32 - 6.0);
        }
        spawn_pack(g, x, y, false);
    }
    g.next_wave = 18.0;
    g.state = GameState::Play;
    g.msg("THE ASHEN MOOR HUNGERS. SURVIVE.", col(hex("#9a8f7a")));
    if g.demo {
        for id in gem_drop_pool() {
            if g.player.gems[id as usize] == 0 {
                add_gem(g, &assets.sfx, id);
            }
        }
        for _ in 0..3 {
            let x = g.player.x + g.rng.range(-7.0, 7.0);
            let y = g.player.y + g.rng.range(-7.0, 7.0);
            spawn_pack(g, x, y, true);
        }
    }
}

// --- player update ----------------------------------------------------------------

fn try_cast_slot(g: &mut Game, i: usize, mw: (f32, f32)) {
    let slot = match g.player.slots[i] {
        Some(s) => s,
        None => return,
    };
    let gem = gem_def(slot.id);
    if g.player.lock > 0.0 || g.player.dash > 0.0 {
        return;
    }
    if g.player.cds[slot.id as usize] > 0.0 {
        return;
    }
    if g.player.mana < gem.mana {
        return;
    }
    g.player.mana -= gem.mana;
    g.player.cds[slot.id as usize] = gem.cd;
    g.player.lock = gem.ct;
    g.player.anim = gem.anim;
    g.player.anim_t = 0.0;
    g.player.anim_dur = gem.ct;
    g.player.cast = Some(PendingCast {
        gem: slot.id,
        lvl: slot.lvl,
        ax: mw.0,
        ay: mw.1,
        fire_at: g.time + (gem.ct * gem.hit_frac) as f64,
        done: false,
    });
}

fn update_player(g: &mut Game, assets: &Assets, input: &Input, dt: f32) {
    if g.player.hp <= 0.0 {
        return;
    }

    {
        let p = &mut g.player;
        p.hp = (p.hp + 2.2 * dt).min(p.hp_max);
        p.mana = (p.mana + 9.0 * dt).min(p.mana_max);
        p.iframes = (p.iframes - dt).max(0.0);
        p.hurt_t = (p.hurt_t - dt).max(0.0);
        p.dash_cd = (p.dash_cd - dt).max(0.0);
        p.lock = (p.lock - dt).max(0.0);
        for cd in p.cds.iter_mut() {
            *cd = (*cd - dt).max(0.0);
        }
        p.anim_t += dt;
    }

    // aim
    let mw = mouse_world(g, input);
    g.player.aim = (mw.1 - g.player.y).atan2(mw.0 - g.player.x);
    g.player.dir = dir_index(g.player.aim);

    // pending cast release
    if let Some(cast) = &g.player.cast {
        if !cast.done && g.time >= cast.fire_at {
            let (gem, lvl, ax, ay) = (cast.gem, cast.lvl, cast.ax, cast.ay);
            if let Some(c) = g.player.cast.as_mut() {
                c.done = true;
            }
            fire_gem(g, &assets.sfx, gem, lvl, ax, ay);
        }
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
    if input.dash && g.player.dash_cd <= 0.0 && g.player.dash <= 0.0 {
        let dv = if wv.0 == 0.0 && wv.1 == 0.0 {
            (g.player.aim.cos(), g.player.aim.sin())
        } else {
            wv
        };
        let p = &mut g.player;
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
        assets.sfx.dash();
    }

    if g.player.dash > 0.0 {
        g.player.dash -= dt;
        let (mut x, mut y) = (g.player.x, g.player.y);
        let (dvx, dvy, r) = (g.player.dvx, g.player.dvy, g.player.r);
        g.world.try_move(&mut x, &mut y, r, dvx * 15.0 * dt, dvy * 15.0 * dt);
        g.player.x = x;
        g.player.y = y;
        let tp = TrailPt { x, y, ttl: 0.25 };
        g.player.trail.push(tp);
    } else if g.player.lock <= 0.0 {
        if wv.0 != 0.0 || wv.1 != 0.0 {
            let (mut x, mut y) = (g.player.x, g.player.y);
            let (spd, r) = (g.player.speed, g.player.r);
            g.world
                .try_move(&mut x, &mut y, r, wv.0 * spd * dt, wv.1 * spd * dt);
            g.player.x = x;
            g.player.y = y;
            g.player.run_t += dt;
            g.player.anim = AnimId::Run;
        } else {
            g.player.anim = AnimId::Idle;
        }
    }
    g.player.trail.retain_mut(|t| {
        t.ttl -= dt;
        t.ttl > 0.0
    });

    // skill slots
    if input.lmb {
        try_cast_slot(g, 0, mw);
    }
    if input.rmb {
        try_cast_slot(g, 1, mw);
    }
    for k in 0..7 {
        if input.slot_keys[k] {
            try_cast_slot(g, k + 2, mw);
        }
    }

    // blade vortex ticks
    if let Some(bv) = &mut g.player.bv {
        if g.time > bv.until {
            g.player.bv = None;
        } else {
            bv.ang += dt * 7.0;
            if g.time >= bv.tick_at {
                bv.tick_at = g.time + 0.35;
                let lvl = bv.lvl;
                let (px, py) = (g.player.x, g.player.y);
                let dmg = gem_dmg(g, 8.0, lvl);
                aoe_monsters(
                    g,
                    &assets.sfx,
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
    let mut i = 0;
    while i < g.drops.len() {
        g.drops[i].t += dt;
        let d = &g.drops[i];
        if dist(d.x, d.y, g.player.x, g.player.y) < 0.8 {
            let kind = d.kind;
            g.drops.remove(i);
            match kind {
                DropKind::Gem(id) => add_gem(g, &assets.sfx, id),
                DropKind::HpOrb => {
                    g.player.hp = (g.player.hp + g.player.hp_max * 0.25).min(g.player.hp_max);
                    assets.sfx.pickup();
                    let (px, py) = (g.player.x, g.player.y);
                    g.add_text(px, py, "LIFE", col(hex("#e05a5a")), false);
                }
                DropKind::MpOrb => {
                    g.player.mana = (g.player.mana + g.player.mana_max * 0.4).min(g.player.mana_max);
                    assets.sfx.pickup();
                    let (px, py) = (g.player.x, g.player.y);
                    g.add_text(px, py, "MANA", col(hex("#5a8ae0")), false);
                }
            }
        } else {
            i += 1;
        }
    }
}

// --- world update ------------------------------------------------------------------

pub fn update(g: &mut Game, assets: &Assets, input: &Input, dt: f32) {
    g.time += dt as f64;

    let mut i = 0;
    while i < g.timers.len() {
        if g.time >= g.timers[i].at {
            let ev = g.timers.remove(i).ev;
            fire_timer(g, &assets.sfx, ev);
            i = 0;
        } else {
            i += 1;
        }
    }

    update_player(g, assets, input, dt);
    update_monsters(g, &assets.sheets, &assets.sfx, dt);
    update_projectiles(g, &assets.sfx, dt);
    update_effects(g, &assets.sheets, dt);

    // wave director
    if g.time > g.next_wave && g.monsters.len() < 60 && g.player.hp > 0.0 {
        g.next_wave = g.time + g.rng.range(14.0, 20.0) as f64;
        let a = g.rng.range(0.0, TAU32);
        let r = g.rng.range(13.0, 17.0);
        let x = (g.player.x + a.cos() * r).clamp(4.0, MAP_W as f32 - 4.0);
        let y = (g.player.y + a.sin() * r).clamp(4.0, MAP_H as f32 - 4.0);
        let deep = g.player.level >= 5;
        spawn_pack(g, x, y, deep);
    }

    g.texts.retain_mut(|t| {
        t.t += dt;
        t.t <= 0.9
    });
    g.decals.retain_mut(|d| {
        d.ttl -= dt;
        d.ttl > 0.0
    });
    g.msgs.retain_mut(|m| {
        m.ttl -= dt;
        m.ttl > 0.0
    });
    g.fx_lights.retain_mut(|l| {
        l.ttl -= dt;
        l.ttl > 0.0
    });
    g.particles.retain_mut(|pt| {
        pt.ttl -= dt;
        pt.x += pt.vx * dt;
        pt.y += pt.vy * dt;
        pt.z += pt.vz * dt;
        pt.vz -= pt.grav * dt;
        if pt.z < 0.0 {
            pt.z = 0.0;
        }
        pt.ttl > 0.0
    });
    // drifting embers
    if g.rng.chance(dt * 5.0) {
        let x = g.player.x + g.rng.range(-8.0, 8.0);
        let y = g.player.y + g.rng.range(-8.0, 8.0);
        let z = g.rng.range(0.0, 6.0);
        let vx = g.rng.range(-0.3, 0.3);
        let vy = g.rng.range(-0.3, 0.3);
        let vz = g.rng.range(2.0, 5.0);
        let c = col(hex(*g.rng.pick(&["#ff9a3c", "#e0561f", "#ffd27a"])));
        let ttl = g.rng.range(1.5, 3.0);
        g.particles.push(Particle {
            x,
            y,
            z,
            vx,
            vy,
            vz,
            grav: -1.0,
            col: c,
            ttl,
            size: 1.0,
            glow: true,
        });
    }

    // camera
    let tx = w2sx(g.player.x, g.player.y);
    let ty = w2sy(g.player.x, g.player.y);
    g.cam.x = lerp(g.cam.x, tx, (dt * 8.0).min(1.0));
    g.cam.y = lerp(g.cam.y, ty, (dt * 8.0).min(1.0));
    g.cam.shake = (g.cam.shake - dt * 18.0).max(0.0);
    let _ = input;
}

// --- rendering ------------------------------------------------------------------

struct View {
    ox: f32,
    oy: f32,
}

impl View {
    fn sx(&self, wx: f32, wy: f32) -> f32 {
        w2sx(wx, wy) + self.ox
    }
    fn sy(&self, wx: f32, wy: f32) -> f32 {
        w2sy(wx, wy) + self.oy
    }
}

fn fill_ellipse_px(sx: f32, sy: f32, rx: f32, ry: f32, color: Color) {
    let n = ry.ceil() as i32;
    for yy in -n..=n {
        let t = yy as f32 / ry;
        if t.abs() > 1.0 {
            continue;
        }
        let hw = rx * (1.0 - t * t).sqrt();
        draw_rectangle(sx - hw, sy + yy as f32, hw * 2.0, 1.0, color);
    }
}

fn ellipse_lines(cx: f32, cy: f32, rx: f32, ry: f32, thickness: f32, color: Color) {
    let segs = 20;
    for i in 0..segs {
        let a0 = i as f32 / segs as f32 * TAU32;
        let a1 = (i + 1) as f32 / segs as f32 * TAU32;
        draw_line(
            cx + a0.cos() * rx,
            cy + a0.sin() * ry,
            cx + a1.cos() * rx,
            cy + a1.sin() * ry,
            thickness,
            color,
        );
    }
}

fn draw_shadow(sx: f32, sy: f32, rx: f32, ry: f32) {
    fill_ellipse_px(sx.round(), sy.round(), rx, ry, col_a(hex("#08070e"), 0.35));
}

fn player_frame(g: &Game, sheets: &Sheets) -> (AnimId, u16) {
    let sheet = &sheets.player;
    let (anim, a) = sheet.anim_or_idle(g.player.anim);
    let tv = if a.looped {
        if anim == AnimId::Run {
            g.player.run_t
        } else {
            g.time as f32
        }
    } else {
        (g.player.anim_t / g.player.anim_dur).clamp(0.0, 0.999)
    };
    (anim, frame_of(sheet, anim, tv))
}

fn draw_player_at(g: &Game, sheets: &Sheets, sx: f32, sy: f32, alpha: f32) {
    let sheet = &sheets.player;
    let (anim, fi) = player_frame(g, sheets);
    blit(
        sheet,
        anim,
        g.player.dir,
        fi,
        sx,
        sy,
        BlitOpts {
            alpha,
            ..Default::default()
        },
    );
    if g.player.iframes > 0.25 && g.player.hurt_t > 0.0 {
        blit_tinted(
            sheet,
            anim,
            g.player.dir,
            fi,
            sx,
            sy,
            Color::from_rgba(255, 80, 60, 153),
            0.6,
            1.0,
        );
    }
}

fn draw_monster(g: &Game, sheets: &Sheets, m: &Monster, sx: f32, sy: f32) {
    let sheet = monster_sheet(sheets, m.kind);
    draw_shadow(sx, sy - 1.0, 6.0 * m.scale, 3.0 * m.scale);
    let (anim, a_def) = sheet.anim_or_idle(m.anim);
    let fi = if a_def.looped {
        frame_of(sheet, anim, m.anim_t)
    } else {
        let dur = a_def.frames as f32 / a_def.fps;
        let f = ((m.atk_t / dur) * a_def.frames as f32) as i64;
        f.clamp(0, a_def.frames as i64 - 1) as u16
    };

    if m.dying >= 0.0 {
        // collapse: rotate & squash & fade
        let t = m.dying / 0.5;
        let rot = t * 1.4 * if m.dir % 2 == 0 { 1.0 } else { -1.0 };
        let squash = 1.0 - t * 0.5;
        let src = Rect::new(
            fi as f32 * sheet.fw,
            (a_def.row as usize + m.dir) as f32 * sheet.fh,
            sheet.fw,
            sheet.fh,
        );
        draw_texture_ex(
            &sheet.tex,
            sx.round() - sheet.ax * m.scale,
            sy.round() - sheet.ay * m.scale * squash,
            Color::new(1.0, 1.0, 1.0, (1.0 - t * 0.9).max(0.0)),
            DrawTextureParams {
                source: Some(src),
                dest_size: Some(vec2(sheet.fw * m.scale, sheet.fh * m.scale * squash)),
                rotation: rot,
                pivot: Some(vec2(sx.round(), sy.round())),
                ..Default::default()
            },
        );
        return;
    }

    blit(
        sheet,
        anim,
        m.dir,
        fi,
        sx,
        sy,
        BlitOpts {
            scale: m.scale,
            ..Default::default()
        },
    );
    if m.flash > 0.0 {
        blit_tinted(
            sheet,
            anim,
            m.dir,
            fi,
            sx,
            sy,
            Color::from_rgba(255, 255, 255, 230),
            0.8,
            m.scale,
        );
    } else if m.chill > 0.0 {
        blit_tinted(
            sheet,
            anim,
            m.dir,
            fi,
            sx,
            sy,
            Color::from_rgba(120, 200, 255, 179),
            0.4,
            m.scale,
        );
    } else if m.shock > 0.0 && (g.time * 14.0) as i64 % 3 == 0 {
        blit_tinted(
            sheet,
            anim,
            m.dir,
            fi,
            sx,
            sy,
            Color::from_rgba(255, 235, 130, 204),
            0.5,
            m.scale,
        );
    }
    if m.ignite > 0.0 {
        let fl = sheets.fx(FxKind::Flame);
        let fi2 = frame_of(fl, AnimId::A, g.time as f32 * 2.0 + m.x);
        blit(
            fl,
            AnimId::A,
            0,
            fi2,
            sx,
            sy - 14.0 * m.scale,
            BlitOpts {
                alpha: 0.85,
                ..Default::default()
            },
        );
    }
}

enum Item {
    Prop(usize),
    Drop(usize),
    Monster(usize),
    Player,
    Proj(usize),
    GroundFx(usize),
}

pub fn render(g: &mut Game, assets: &Assets, input: &Input) {
    let sheets = &assets.sheets;
    let shake = g.cam.shake;
    g.shx = if shake > 0.0 {
        g.rng.range(-shake, shake)
    } else {
        0.0
    };
    g.shy = if shake > 0.0 {
        g.rng.range(-shake, shake) * 0.6
    } else {
        0.0
    };
    let view = View {
        ox: -g.cam.x + VIEW_W / 2.0 + g.shx,
        oy: -g.cam.y + VIEW_H / 2.0 + g.shy,
    };

    // ---- scene render target ----
    set_camera(&scene_camera(&assets.scene_rt));
    clear_background(col(hex("#07060c")));

    // ---- ground tiles ----
    for ty in 0..MAP_H {
        for tx in 0..MAP_W {
            let sx = view.sx(tx as f32, ty as f32);
            let sy = view.sy(tx as f32, ty as f32);
            if sx < -34.0 || sx > VIEW_W + 2.0 || sy < -18.0 || sy > VIEW_H + 2.0 {
                continue;
            }
            let ti = g.world.tiles[ty * MAP_W + tx] as f32;
            draw_texture_ex(
                &sheets.tiles,
                (sx - 16.0).round(),
                sy.round(),
                WHITE,
                DrawTextureParams {
                    source: Some(Rect::new(ti * 32.0, 0.0, 32.0, 16.0)),
                    ..Default::default()
                },
            );
        }
    }

    // ---- decals ----
    for d in &g.decals {
        let sx = view.sx(d.x, d.y);
        let sy = view.sy(d.x, d.y);
        if sx < -40.0 || sx > VIEW_W + 40.0 || sy < -30.0 || sy > VIEW_H + 30.0 {
            continue;
        }
        let spr = match d.kind {
            DecalKind::Crack => &sheets.decal_crack[d.variant % sheets.decal_crack.len()],
            DecalKind::Scorch => &sheets.decal_scorch,
            DecalKind::Blood => &sheets.decal_blood[d.variant % sheets.decal_blood.len()],
        };
        let alpha = (d.ttl / 6.0).clamp(0.0, 1.0) * 0.9;
        draw_texture(
            &spr.tex,
            (sx - spr.ax).round(),
            (sy - spr.ay).round(),
            Color::new(1.0, 1.0, 1.0, alpha),
        );
    }

    // ---- build depth-sorted draw list ----
    let mut list: Vec<(f32, Item)> = Vec::new();

    for (i, pr) in g.world.props.iter().enumerate() {
        let sx = view.sx(pr.x, pr.y);
        let sy = view.sy(pr.x, pr.y);
        if sx < -40.0 || sx > VIEW_W + 40.0 || sy < -60.0 || sy > VIEW_H + 40.0 {
            continue;
        }
        list.push((sy, Item::Prop(i)));
    }
    for (i, d) in g.drops.iter().enumerate() {
        let sx = view.sx(d.x, d.y);
        let sy = view.sy(d.x, d.y);
        if sx < -20.0 || sx > VIEW_W + 20.0 || sy < -20.0 || sy > VIEW_H + 20.0 {
            continue;
        }
        list.push((sy, Item::Drop(i)));
    }
    for (i, m) in g.monsters.iter().enumerate() {
        let sx = view.sx(m.x, m.y);
        let sy = view.sy(m.x, m.y);
        if sx < -40.0 || sx > VIEW_W + 40.0 || sy < -50.0 || sy > VIEW_H + 40.0 {
            continue;
        }
        list.push((sy, Item::Monster(i)));
    }
    list.push((view.sy(g.player.x, g.player.y), Item::Player));
    for (i, pr) in g.projectiles.iter().enumerate() {
        let sx = view.sx(pr.x, pr.y);
        let sy = view.sy(pr.x, pr.y);
        if sx < -20.0 || sx > VIEW_W + 20.0 || sy < -20.0 || sy > VIEW_H + 20.0 {
            continue;
        }
        list.push((sy, Item::Proj(i)));
    }
    // ground-level effect sheets (dust, novas) go under the sort too
    for (i, e) in g.effects.iter().enumerate() {
        if let Effect::Sheet { fx, x, y, .. } = e {
            if *fx == FxKind::SlamDust || *fx == FxKind::FrostNova {
                let sy = view.sy(*x, *y);
                list.push((sy - 900.0, Item::GroundFx(i)));
            }
        }
    }

    list.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    for (_, item) in &list {
        match item {
            Item::Prop(i) => {
                let pr = &g.world.props[*i];
                let sx = view.sx(pr.x, pr.y);
                let sy = view.sy(pr.x, pr.y);
                let def = sheets.prop(pr.kind);
                if pr.r > 0.0 {
                    draw_shadow(sx, sy - 1.0, 7.0, 3.0);
                }
                draw_texture(&def.tex, (sx - def.ax).round(), (sy - def.ay).round(), WHITE);
                if def.torch {
                    let fl = sheets.fx(FxKind::Flame);
                    let fi = frame_of(fl, AnimId::A, g.time as f32 + pr.flick);
                    blit(fl, AnimId::A, 0, fi, sx, sy - 17.0, BlitOpts::default());
                }
            }
            Item::Drop(i) => {
                let d = &g.drops[*i];
                let sx = view.sx(d.x, d.y);
                let sy = view.sy(d.x, d.y);
                let bob = (d.t * 3.0).sin() * 1.5;
                draw_shadow(sx, sy, 4.0, 2.0);
                match d.kind {
                    DropKind::Gem(id) => {
                        let gs = sheets.gem_sheet(gem_def(id).color);
                        let fi = frame_of(gs, AnimId::A, d.t);
                        blit(gs, AnimId::A, 0, fi, sx, sy - 3.0 - bob, BlitOpts::default());
                    }
                    DropKind::HpOrb | DropKind::MpOrb => {
                        let o = if d.kind == DropKind::HpOrb {
                            &sheets.orb_hp
                        } else {
                            &sheets.orb_mp
                        };
                        draw_texture(
                            &o.tex,
                            (sx - o.ax).round(),
                            (sy - o.ay - 2.0 - bob).round(),
                            WHITE,
                        );
                    }
                }
            }
            Item::Monster(i) => {
                let m = &g.monsters[*i];
                draw_monster(g, sheets, m, view.sx(m.x, m.y), view.sy(m.x, m.y));
            }
            Item::Player => {
                let sx = view.sx(g.player.x, g.player.y);
                let sy = view.sy(g.player.x, g.player.y);
                for tr in &g.player.trail {
                    draw_player_at(
                        g,
                        sheets,
                        view.sx(tr.x, tr.y),
                        view.sy(tr.x, tr.y),
                        (tr.ttl * 1.6).min(1.0),
                    );
                }
                draw_shadow(sx, sy - 1.0, 6.0, 3.0);
                draw_player_at(g, sheets, sx, sy, 1.0);
                if let Some(bv) = &g.player.bv {
                    for i in 0..4 {
                        let a = bv.ang + i as f32 * TAU32 / 4.0;
                        let bx = sx + a.cos() * 20.0;
                        let by = sy - 10.0 + a.sin() * 10.0;
                        blit(
                            sheets.proj(ProjKind::Knife),
                            AnimId::A,
                            0,
                            (i % 4) as u16,
                            bx,
                            by,
                            BlitOpts {
                                rot: Some(a + std::f32::consts::PI / 2.0),
                                ..Default::default()
                            },
                        );
                    }
                }
            }
            Item::Proj(i) => {
                let pr = &g.projectiles[*i];
                let sx = view.sx(pr.x, pr.y);
                let sy = view.sy(pr.x, pr.y);
                draw_shadow(sx, sy, 3.0, 1.5);
                let sd = screen_dir(pr.vx, pr.vy);
                let rot = sd.1.atan2(sd.0);
                let sheet = sheets.proj(pr.kind);
                let fi = frame_of(sheet, AnimId::A, pr.t);
                blit(
                    sheet,
                    AnimId::A,
                    0,
                    fi,
                    sx,
                    sy - 10.0,
                    BlitOpts {
                        rot: Some(rot),
                        ..Default::default()
                    },
                );
            }
            Item::GroundFx(i) => {
                if let Effect::Sheet { fx, x, y, t, .. } = &g.effects[*i] {
                    let sheet = sheets.fx(*fx);
                    let a = sheet.anim(AnimId::A).unwrap();
                    let fi = ((*t * a.fps) as i64).clamp(0, a.frames as i64 - 1) as u16;
                    blit(
                        sheet,
                        AnimId::A,
                        0,
                        fi,
                        view.sx(*x, *y),
                        view.sy(*x, *y),
                        BlitOpts::default(),
                    );
                }
            }
        }
    }

    // ---- lighting ----
    set_camera(&scene_camera(&assets.light_rt));
    clear_background(col(hex("#5b5880")));
    gl_use_material(&assets.mat_add);
    let add_light = |sx: f32, sy: f32, r: f32, c: Color| {
        if sx < -r || sx > VIEW_W + r || sy < -r || sy > VIEW_H + r {
            return;
        }
        draw_texture_ex(
            &assets.light_tex,
            sx - r,
            sy - r,
            c,
            DrawTextureParams {
                dest_size: Some(vec2(r * 2.0, r * 2.0)),
                ..Default::default()
            },
        );
    };

    let psx = view.sx(g.player.x, g.player.y);
    let psy = view.sy(g.player.x, g.player.y);
    add_light(psx, psy - 8.0, 135.0, Color::from_rgba(255, 225, 185, 230));
    for pr in &g.world.props {
        let def = sheets.prop(pr.kind);
        if let Some((lr, lc)) = def.light {
            let flick = if def.torch {
                0.85 + ((g.time * 9.0) as f32 + pr.flick * 7.0).sin() * 0.12
            } else {
                1.0
            };
            add_light(
                view.sx(pr.x, pr.y),
                view.sy(pr.x, pr.y) - if def.torch { 18.0 } else { 2.0 },
                lr * flick,
                lc,
            );
        }
    }
    for d in &g.drops {
        if let DropKind::Gem(_) = d.kind {
            add_light(
                view.sx(d.x, d.y),
                view.sy(d.x, d.y) - 4.0,
                26.0,
                Color::from_rgba(190, 190, 255, 115),
            );
        }
    }
    for fl in &g.fx_lights {
        add_light(view.sx(fl.x, fl.y), view.sy(fl.x, fl.y), fl.r, fl.col);
    }
    for pr in &g.projectiles {
        if let Some(lc) = pr.light {
            add_light(view.sx(pr.x, pr.y), view.sy(pr.x, pr.y) - 10.0, 34.0, lc);
        }
    }
    for m in &g.monsters {
        if m.rare {
            add_light(
                view.sx(m.x, m.y),
                view.sy(m.x, m.y) - 8.0,
                34.0,
                Color::from_rgba(160, 140, 220, 115),
            );
        }
    }
    gl_use_default_material();

    // multiply the light map over the scene
    set_camera(&scene_camera(&assets.scene_rt));
    gl_use_material(&assets.mat_mul);
    draw_texture_ex(
        &assets.light_rt.texture,
        0.0,
        0.0,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(VIEW_W, VIEW_H)),
            flip_y: true,
            ..Default::default()
        },
    );
    gl_use_default_material();

    // ---- emissive / overlay effects (after lighting) ----
    draw_overlay_effects(g, sheets, &view);
    draw_particles(g, &view);
    draw_loot_beams(g, &view);
    draw_floating_text(g, &view);
    draw_vignette(g, assets);
    if g.state != GameState::Title {
        draw_ui(g, assets);
        draw_cursor(g, input);
    }
}

pub fn scene_camera(rt: &RenderTarget) -> Camera2D {
    Camera2D {
        zoom: vec2(2.0 / VIEW_W, -2.0 / VIEW_H),
        target: vec2(VIEW_W / 2.0, VIEW_H / 2.0),
        render_target: Some(rt.clone()),
        ..Default::default()
    }
}

fn draw_overlay_effects(g: &Game, sheets: &Sheets, view: &View) {
    for e in &g.effects {
        match e {
            Effect::Sheet { fx, x, y, z, t, scale } => {
                if *fx == FxKind::SlamDust || *fx == FxKind::FrostNova {
                    continue; // drawn in sorted pass
                }
                let sheet = sheets.fx(*fx);
                let a = sheet.anim(AnimId::A).unwrap();
                let fi = ((*t * a.fps) as i64).clamp(0, a.frames as i64 - 1) as u16;
                blit(
                    sheet,
                    AnimId::A,
                    0,
                    fi,
                    view.sx(*x, *y),
                    view.sy(*x, *y) - z,
                    BlitOpts {
                        scale: *scale,
                        ..Default::default()
                    },
                );
            }
            Effect::Arc { pts, t, seed, .. } => {
                let flick = (*t * 40.0) as u32;
                let mut rnd = Mulberry32::new(seed.wrapping_add(flick));
                for pass in 0..2 {
                    let (color, width) = if pass == 0 {
                        (Color::from_rgba(255, 240, 160, 230), 2.0)
                    } else {
                        (Color::from_rgba(255, 255, 255, 230), 1.0)
                    };
                    for i in 0..pts.len().saturating_sub(1) {
                        let x0 = view.sx(pts[i].0, pts[i].1);
                        let y0 = view.sy(pts[i].0, pts[i].1) - 10.0;
                        let x1 = view.sx(pts[i + 1].0, pts[i + 1].1);
                        let y1 = view.sy(pts[i + 1].0, pts[i + 1].1) - 10.0;
                        let segs = 4;
                        let (mut lx, mut ly) = (x0, y0);
                        for s2 in 1..=segs {
                            let t2 = s2 as f32 / segs as f32;
                            let jx = if s2 == segs { 0.0 } else { (rnd.next() - 0.5) * 10.0 };
                            let jy = if s2 == segs { 0.0 } else { (rnd.next() - 0.5) * 8.0 };
                            let nx = lerp(x0, x1, t2) + jx;
                            let ny = lerp(y0, y1, t2) + jy;
                            draw_line(lx, ly, nx, ny, width, color);
                            lx = nx;
                            ly = ny;
                        }
                    }
                }
            }
            Effect::Meteor { x, y, t, ttl } => {
                // falling meteor streak
                let tt = t / ttl;
                let sx = view.sx(*x, *y);
                let sy = view.sy(*x, *y);
                let fall = (1.0 - tt) * 90.0;
                let sheet = sheets.proj(ProjKind::Fireball);
                blit(
                    sheet,
                    AnimId::A,
                    0,
                    ((*t * 20.0) as u16) % 4,
                    sx + fall * 0.4,
                    sy - fall,
                    BlitOpts {
                        rot: Some(1.9),
                        scale: 1.3,
                        ..Default::default()
                    },
                );
                // target marker
                let alpha = 0.5 + ((g.time * 20.0) as f32).sin() * 0.2;
                ellipse_lines(
                    sx.round(),
                    sy.round(),
                    10.0 * (1.0 - tt * 0.4),
                    5.0 * (1.0 - tt * 0.4),
                    1.0,
                    col_a(hex("#e0561f"), alpha),
                );
            }
            Effect::LevelUp { x, y, t, ttl } => {
                let tt = t / ttl;
                ellipse_lines(
                    view.sx(*x, *y),
                    view.sy(*x, *y),
                    tt * 40.0,
                    tt * 20.0,
                    2.0,
                    col_a(hex("#ffd24a"), 1.0 - tt),
                );
            }
        }
    }
}

fn draw_particles(g: &Game, view: &View) {
    for pt in &g.particles {
        let sx = view.sx(pt.x, pt.y);
        let sy = view.sy(pt.x, pt.y) - pt.z;
        if sx < -4.0 || sx > VIEW_W + 4.0 || sy < -4.0 || sy > VIEW_H + 4.0 {
            continue;
        }
        let alpha = (pt.ttl * 2.0).clamp(0.0, 1.0) * if pt.glow { 0.9 } else { 0.8 };
        draw_rectangle(
            sx.round(),
            sy.round(),
            pt.size,
            pt.size,
            Color::new(pt.col.r, pt.col.g, pt.col.b, alpha),
        );
    }
}

fn draw_loot_beams(g: &Game, view: &View) {
    for d in &g.drops {
        let id = match d.kind {
            DropKind::Gem(id) => id,
            _ => continue,
        };
        let sx = view.sx(d.x, d.y);
        let sy = view.sy(d.x, d.y);
        if sx < -20.0 || sx > VIEW_W + 20.0 {
            continue;
        }
        let c = hex(gem_def(id).color);
        let global = 0.4 + (d.t * 4.0).sin() * 0.1;
        for i in 0..44 {
            let a = i as f32 / 44.0 * global;
            draw_rectangle(
                (sx - 1.0).round(),
                (sy - 46.0).round() + i as f32,
                2.0,
                1.0,
                col_a(c, a),
            );
        }
        if dist(d.x, d.y, g.player.x, g.player.y) < 3.5 {
            draw_text_s(gem_def(id).name, sx, sy - 28.0, col(c), 1.0, Align::Center);
        }
    }
}

fn draw_floating_text(g: &Game, view: &View) {
    for t in &g.texts {
        let sx = view.sx(t.x, t.y);
        let sy = view.sy(t.x, t.y) - 22.0 - t.t * 26.0;
        let alpha = (1.4 - t.t * 1.5).clamp(0.0, 1.0);
        draw_text_s(
            &t.txt,
            sx,
            sy,
            Color::new(t.col.r, t.col.g, t.col.b, alpha),
            if t.big { 2.0 } else { 1.0 },
            Align::Center,
        );
    }
    // monster hp bars & rare names
    for m in &g.monsters {
        if m.dying >= 0.0 || (m.hp >= m.hp_max && !m.rare) || !m.aggroed {
            continue;
        }
        let sx = view.sx(m.x, m.y);
        let sy = view.sy(m.x, m.y) - 30.0 * m.scale;
        if sx < 0.0 || sx > VIEW_W || sy < 0.0 || sy > VIEW_H {
            continue;
        }
        let wd = if m.rare { 22.0 } else { 14.0 };
        draw_rectangle(
            (sx - wd / 2.0).round() - 1.0,
            sy.round() - 1.0,
            wd + 2.0,
            4.0,
            col(hex("#0a0810")),
        );
        draw_rectangle(
            (sx - wd / 2.0).round(),
            sy.round(),
            wd,
            2.0,
            col(hex("#3a0f12")),
        );
        draw_rectangle(
            (sx - wd / 2.0).round(),
            sy.round(),
            (wd * (m.hp / m.hp_max).clamp(0.0, 1.0)).round(),
            2.0,
            if m.rare {
                col(hex("#ffd24a"))
            } else {
                col(hex("#c22a2a"))
            },
        );
        if m.rare {
            if let Some(name) = &m.name {
                draw_text_s(name, sx, sy - 8.0, m.rare_col, 1.0, Align::Center);
            }
        }
    }
}

fn draw_vignette(g: &Game, assets: &Assets) {
    draw_texture(&assets.vignette_tex, 0.0, 0.0, WHITE);
    if g.player.hurt_t > 0.0 {
        draw_rectangle_lines(
            3.0,
            3.0,
            VIEW_W - 6.0,
            VIEW_H - 6.0,
            6.0,
            col_a(hex("#a01818"), g.player.hurt_t * 0.9),
        );
    }
}

// --- UI ------------------------------------------------------------------------

fn draw_orb(cx: f32, cy: f32, r: f32, pct: f32, col_top: Rgba, col_bottom: Rgba, label: &str) {
    // glass back
    draw_circle(cx, cy, r, col(hex("#0c0a14")));
    // liquid (clipped into the glass circle, drawn as scanline strips)
    let top = cy + r - pct * r * 2.0;
    let ri = r - 1.0;
    let mut yy = (cy - ri).floor().max(top.floor());
    let mut first = true;
    while yy <= cy + ri {
        let dy = (yy - cy) / ri;
        if dy.abs() <= 1.0 {
            let hw = ri * (1.0 - dy * dy).sqrt();
            let t = ((yy - top) / (cy + r - top).max(1.0)).clamp(0.0, 1.0);
            let c = [
                (lerp(col_top[0] as f32, col_bottom[0] as f32, t)) as u8,
                (lerp(col_top[1] as f32, col_bottom[1] as f32, t)) as u8,
                (lerp(col_top[2] as f32, col_bottom[2] as f32, t)) as u8,
                255,
            ];
            draw_rectangle(cx - hw, yy, hw * 2.0, 1.0, col(c));
            if first {
                draw_rectangle(cx - hw, yy, hw * 2.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.25));
                first = false;
            }
        }
        yy += 1.0;
    }
    // glass shine + gold rim
    draw_circle_lines(cx, cy, r, 2.0, col(hex("#8a6a3a")));
    draw_circle_lines(cx, cy, r, 1.0, col(hex("#c8a05a")));
    draw_rectangle(
        cx - r * 0.4,
        cy - r * 0.6,
        3.0,
        2.0,
        Color::new(1.0, 1.0, 1.0, 0.18),
    );
    draw_text_s(label, cx, cy - 2.0, col(hex("#f0e8d8")), 1.0, Align::Center);
}

fn draw_ui(g: &Game, assets: &Assets) {
    let p = &g.player;

    // message log
    let mut my2 = VIEW_H - 66.0;
    for m2 in g.msgs.iter().rev() {
        let alpha = m2.ttl.clamp(0.0, 1.0);
        draw_text_s(
            &m2.t,
            VIEW_W / 2.0,
            my2,
            Color::new(m2.col.r, m2.col.g, m2.col.b, alpha),
            1.0,
            Align::Center,
        );
        my2 -= 8.0;
    }

    // orbs
    draw_orb(
        26.0,
        VIEW_H - 26.0,
        17.0,
        (p.hp / p.hp_max).clamp(0.0, 1.0),
        hex("#e04a3a"),
        hex("#7a1616"),
        &format!("{}", p.hp.ceil() as i64),
    );
    draw_orb(
        VIEW_W - 26.0,
        VIEW_H - 26.0,
        17.0,
        (p.mana / p.mana_max).clamp(0.0, 1.0),
        hex("#4a7ae0"),
        hex("#16267a"),
        &format!("{}", p.mana.ceil() as i64),
    );

    // xp bar
    let xw = 170.0;
    let xx = VIEW_W / 2.0 - xw / 2.0;
    let xy = VIEW_H - 8.0;
    draw_rectangle(xx - 1.0, xy - 1.0, xw + 2.0, 5.0, col(hex("#0a0810")));
    draw_rectangle(xx, xy, xw, 3.0, col(hex("#2a2438")));
    draw_rectangle(
        xx,
        xy,
        (xw * (p.xp / xp_for(p.level)).clamp(0.0, 1.0)).round(),
        3.0,
        col(hex("#c8a05a")),
    );
    draw_text_s(
        &format!("LV {}", p.level),
        xx - 8.0,
        xy - 1.0,
        col(hex("#c8b98a")),
        1.0,
        Align::Right,
    );
    draw_text_s(
        &format!("{} KILLS", g.kills),
        xx + xw + 8.0,
        xy - 1.0,
        col(hex("#8a806c")),
        1.0,
        Align::Left,
    );

    // skill bar
    let n = 9;
    let sw = 19.0;
    let bx = VIEW_W / 2.0 - (n as f32 * sw) / 2.0;
    let by = VIEW_H - 34.0;
    for i in 0..n {
        let x = bx + i as f32 * sw;
        // socket
        draw_rectangle(x, by, 17.0, 17.0, col(hex("#0c0a14")));
        draw_rectangle_lines(x, by, 17.0, 17.0, 1.0, col(hex("#3a3446")));
        if let Some(slot) = &p.slots[i] {
            let gem = gem_def(slot.id);
            draw_texture(&assets.sheets.icon(gem.icon), x + 2.0, by + 2.0, WHITE);
            // cooldown sweep
            let cd = p.cds[slot.id as usize];
            if cd > 0.0 {
                draw_rectangle(
                    x + 1.0,
                    by + 1.0,
                    15.0,
                    (15.0 * (cd / gem.cd).clamp(0.0, 1.0)).round(),
                    Color::from_rgba(8, 6, 14, 191),
                );
            }
            if p.mana < gem.mana {
                draw_rectangle(x + 1.0, by + 1.0, 15.0, 15.0, Color::from_rgba(30, 40, 120, 128));
            }
            if slot.lvl > 1 {
                draw_text_s(
                    &format!("{}", slot.lvl),
                    x + 15.0,
                    by + 11.0,
                    col(hex("#ffd24a")),
                    1.0,
                    Align::Right,
                );
            }
            draw_rectangle_lines(x, by, 17.0, 17.0, 1.0, col_a(hex(gem.color), 0.6));
        }
        draw_text_s(
            SLOT_LABELS[i],
            x + 8.0,
            by + 19.0,
            col(hex("#8a806c")),
            1.0,
            Align::Center,
        );
    }

    // dash indicator
    let dc = (1.0 - p.dash_cd / 0.9).clamp(0.0, 1.0);
    draw_text_s(
        "SPACE",
        40.0,
        VIEW_H - 52.0,
        if dc >= 1.0 {
            col(hex("#c8b98a"))
        } else {
            col(hex("#4a4456"))
        },
        1.0,
        Align::Center,
    );
    draw_rectangle(24.0, VIEW_H - 45.0, 32.0, 3.0, col(hex("#0a0810")));
    draw_rectangle(
        24.0,
        VIEW_H - 45.0,
        (32.0 * dc).round(),
        3.0,
        if dc >= 1.0 {
            col(hex("#c8a05a"))
        } else {
            col(hex("#5a5468"))
        },
    );

    if g.state == GameState::Dead {
        draw_dead_screen(g);
    }
}

pub fn draw_cursor(g: &Game, input: &Input) {
    let x = input.mx.round();
    let y = input.my.round();
    let bg = col(hex("#0a0810"));
    draw_rectangle(x - 4.0, y - 1.0, 9.0, 3.0, bg);
    draw_rectangle(x - 1.0, y - 4.0, 3.0, 9.0, bg);
    let fg = if g.state == GameState::Play {
        col(hex("#e8d8a0"))
    } else {
        col(hex("#c8c8c8"))
    };
    draw_rectangle(x - 3.0, y, 7.0, 1.0, fg);
    draw_rectangle(x, y - 3.0, 1.0, 7.0, fg);
}

pub fn draw_title(g: &Game, input: &Input) {
    draw_rectangle(0.0, 0.0, VIEW_W, VIEW_H, Color::from_rgba(5, 4, 9, 140));
    let cx = VIEW_W / 2.0;
    draw_text_s("ASHEN EXILE", cx + 2.0, 52.0, col(hex("#3a1414")), 5.0, Align::Center);
    draw_text_s("ASHEN EXILE", cx, 50.0, col(hex("#e05a3a")), 5.0, Align::Center);
    draw_text_s(
        "A GRIM TALE OF GEMS AND GRAVES",
        cx,
        86.0,
        col(hex("#9a8f7a")),
        1.0,
        Align::Center,
    );
    draw_text_s("WASD - MOVE", cx, 120.0, col(hex("#c8b98a")), 1.0, Align::Center);
    draw_text_s(
        "MOUSE - AIM AND ATTACK",
        cx,
        130.0,
        col(hex("#c8b98a")),
        1.0,
        Align::Center,
    );
    draw_text_s(
        "Q E R F 1 2 3 - SKILL GEMS",
        cx,
        140.0,
        col(hex("#c8b98a")),
        1.0,
        Align::Center,
    );
    draw_text_s(
        "SPACE - DASH      M - MUTE",
        cx,
        150.0,
        col(hex("#c8b98a")),
        1.0,
        Align::Center,
    );
    draw_text_s(
        "SLAY THE DAMNED. CLAIM THEIR SKILL GEMS.",
        cx,
        172.0,
        col(hex("#8a806c")),
        1.0,
        Align::Center,
    );
    if (g.time * 2.0) as i64 % 2 == 0 {
        draw_text_s("CLICK TO BEGIN", cx, 200.0, col(hex("#ffd24a")), 2.0, Align::Center);
    }
    draw_cursor(g, input);
}

fn draw_dead_screen(g: &Game) {
    draw_rectangle(0.0, 0.0, VIEW_W, VIEW_H, Color::from_rgba(10, 4, 6, 153));
    let cx = VIEW_W / 2.0;
    draw_text_s("YOU HAVE DIED", cx + 2.0, 92.0, col(hex("#2a0808")), 4.0, Align::Center);
    draw_text_s("YOU HAVE DIED", cx, 90.0, col(hex("#c22a2a")), 4.0, Align::Center);
    draw_text_s(
        &format!("LEVEL {}  -  {} KILLS", g.player.level, g.kills),
        cx,
        126.0,
        col(hex("#c8b98a")),
        1.0,
        Align::Center,
    );
    if (g.time * 2.0) as i64 % 2 == 0 {
        draw_text_s(
            "PRESS ENTER TO RESURRECT",
            cx,
            150.0,
            col(hex("#ffd24a")),
            1.0,
            Align::Center,
        );
    }
}

// --- debug helpers (--demo auto-plays for headless QA, --sheets shows sprites) ---

pub fn demo_drive(g: &mut Game, input: &mut Input) {
    if g.player.hp <= 0.0 {
        return;
    }
    // aim at nearest monster
    let view = View {
        ox: -g.cam.x + VIEW_W / 2.0,
        oy: -g.cam.y + VIEW_H / 2.0,
    };
    let mut best: Option<usize> = None;
    let mut bd = 1e9f32;
    for (i, m) in g.monsters.iter().enumerate() {
        if m.dying >= 0.0 {
            continue;
        }
        let d = dist(g.player.x, g.player.y, m.x, m.y);
        if d < bd {
            bd = d;
            best = Some(i);
        }
    }
    if let Some(bi) = best {
        let m = &g.monsters[bi];
        input.mx = view.sx(m.x, m.y);
        input.my = view.sy(m.x, m.y) - 10.0;
    }
    // wander in a slow circle, cast a rotating skill slot
    let t = g.time as f32;
    input.up = (t * 0.7).sin() > 0.0;
    input.right = (t * 0.7).cos() > 0.0;
    input.down = (t * 0.7).sin() <= 0.0;
    input.left = (t * 0.7).cos() <= 0.0;
    if g.time > g.demo_next {
        g.demo_next = g.time + 0.7;
        let filled: Vec<usize> = (0..9).filter(|&i| g.player.slots[i].is_some()).collect();
        if !filled.is_empty() {
            let i = *g.rng.pick(&filled);
            let mw = mouse_world(g, input);
            try_cast_slot(g, i, mw);
        }
    }
}

pub fn draw_sheet_debug(g: &Game, sheets: &Sheets) {
    draw_rectangle(0.0, 0.0, VIEW_W, VIEW_H, col(hex("#181622")));
    let which = [&sheets.player, &sheets.zombie, &sheets.skeleton];
    let mut x = 2.0;
    for s in which {
        let scroll = ((g.time * 30.0) as f32) % (s.tex.height() - VIEW_H).max(1.0);
        draw_texture(&s.tex, x, 2.0 - scroll.floor(), WHITE);
        x += s.tex.width() + 4.0;
    }
    draw_texture(&sheets.fx_explosion.tex, x, 4.0, WHITE);
    draw_texture(&sheets.fx_frostnova.tex, x, 60.0, WHITE);
    draw_texture(&sheets.fx_slamdust.tex, x, 140.0, WHITE);
}
