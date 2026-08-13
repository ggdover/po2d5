// ---------------------------------------------------------------------------
// ASHEN EXILE — a dark isometric action RPG in the spirit of Path of Exile
// and Diablo. Everything — characters, animations, effects, tiles, props,
// UI, sound — is procedurally baked at load time. Rust port of the original
// JavaScript version (kept in js/).
//
// Debug flags:
//   --auto        skip the title screen
//   --demo        self-playing demo (grants all gems, spawns packs, auto-fights)
//   --warp N      simulate N seconds instantly before rendering
//   --sheets      spritesheet inspector
//   --shot PATH   save a screenshot to PATH after a couple of frames and exit
//   --export-sprites  write all baked sprites as PNGs + manifest to
//                     assets/sprites/generated/ (for tools/sprite-editor), exit
//
// Any assets/sprites/<name>.png (saved by tools/sprite-editor) overrides the
// baked sprite of the same name at boot.
// ---------------------------------------------------------------------------

mod canvas;
mod entities;
mod game;
mod sfx;
mod skills;
mod sprite_assets;
mod sprites;
mod state;
mod util;
mod world;

use game::*;
use macroquad::prelude::*;
use skills::{gem_def, ALL_GEMS};
use state::GameState;
use util::*;

fn conf() -> Conf {
    Conf {
        window_title: "ASHEN EXILE".to_string(),
        window_width: (VIEW_W as i32) * 3,
        window_height: (VIEW_H as i32) * 3,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(conf)]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    let arg_val = |f: &str| {
        args.iter()
            .position(|a| a == f)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let auto = has("--auto");
    let demo = has("--demo");
    let sheets_debug = has("--sheets");
    let warp: f64 = arg_val("--warp")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    let shot: Option<String> = arg_val("--shot");

    let gem_colors: Vec<&'static str> = ALL_GEMS.iter().map(|&id| gem_def(id).color).collect();
    let mut sheets = sprites::build_sprites(&gem_colors);
    if has("--export-sprites") {
        sprite_assets::export_sprites(&mut sheets);
        return;
    }
    sprite_assets::apply_overrides(&mut sheets);
    let sfx = sfx::Sfx::build().await;
    let assets = build_assets(sheets, sfx);

    let mut g = new_game(&assets.sheets, demo);
    assets.sfx.start_ambient();
    show_mouse(false);

    if auto || demo {
        start_run(&mut g, &assets);
    }
    // --warp N — synchronously simulate N seconds (headless QA)
    if warp > 0.0 && g.state == GameState::Play {
        let steps = (warp * 60.0) as usize;
        let mut input = Input::default();
        for _ in 0..steps {
            if g.state != GameState::Play {
                break;
            }
            if demo {
                demo_drive(&mut g, &mut input);
            }
            update(&mut g, &assets, &input, 1.0 / 60.0);
        }
    }

    let mut frame_count: u64 = 0;
    loop {
        let dt = get_frame_time().min(0.05);

        // integer pixel scaling to the window
        let scale = (screen_width() / VIEW_W)
            .min(screen_height() / VIEW_H)
            .floor()
            .max(1.0);
        let off_x = ((screen_width() - VIEW_W * scale) / 2.0).floor();
        let off_y = ((screen_height() - VIEW_H * scale) / 2.0).floor();

        let mut input = read_input(scale, off_x, off_y);

        if is_key_pressed(KeyCode::M) {
            let muted = assets.sfx.toggle_mute();
            g.msg(
                if muted { "MUTED" } else { "SOUND ON" },
                col(hex("#c8b98a")),
            );
        }

        if g.state == GameState::Dead && is_key_pressed(KeyCode::Enter) {
            start_run(&mut g, &assets);
        }
        if g.state == GameState::Title && is_mouse_button_pressed(MouseButton::Left) {
            start_run(&mut g, &assets);
        }

        if sheets_debug {
            g.time += dt as f64;
            set_camera(&scene_camera(&assets.scene_rt));
            draw_sheet_debug(&g, &assets.sheets);
        } else {
            if demo && g.state == GameState::Play {
                demo_drive(&mut g, &mut input);
            }
            match g.state {
                GameState::Play => {
                    update(&mut g, &assets, &input, dt);
                    render(&mut g, &assets, &input);
                }
                GameState::Dead => {
                    g.time += dt as f64;
                    render(&mut g, &assets, &input);
                }
                GameState::Title => {
                    // title: slow ambient pan over the world
                    g.time += dt as f64;
                    g.cam.x = w2sx(g.player.x, g.player.y) + ((g.time * 0.1) as f32).sin() * 40.0;
                    g.cam.y = w2sy(g.player.x, g.player.y) + ((g.time * 0.13) as f32).cos() * 20.0;
                    render(&mut g, &assets, &input);
                    set_camera(&scene_camera(&assets.scene_rt));
                    draw_title(&g, &input);
                }
            }
        }

        // present the 480x270 scene, integer-scaled and centered
        set_default_camera();
        clear_background(col(hex("#050409")));
        draw_texture_ex(
            if has("--lightmap") {
                &assets.light_rt.texture
            } else {
                &assets.scene_rt.texture
            },
            off_x,
            off_y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(VIEW_W * scale, VIEW_H * scale)),
                flip_y: true,
                ..Default::default()
            },
        );

        frame_count += 1;
        if let Some(path) = &shot {
            if frame_count >= 5 {
                get_screen_data().export_png(path);
                println!("screenshot saved to {path}");
                return;
            }
        }

        next_frame().await;
    }
}
