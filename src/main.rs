// ---------------------------------------------------------------------------
// ASHEN EXILE — a dark isometric action RPG, on Bevy.
//
// main.rs wires the game into Bevy: the app, window and camera, the input
// gathering, the fixed set of systems that step the simulation and blit the
// finished 480x270 frame into a texture, and the audio mixer that plays the
// sound effects the simulation queues up.
//
// Everything the player sees is procedurally baked at boot (see sprites.rs) and
// drawn on a CPU canvas (canvas.rs) exactly the way the original JS build drew
// on its 2d context, so the port is pixel-for-pixel the same game.
// ---------------------------------------------------------------------------

// The port keeps the JS build's shape on purpose: explicit `x < lo || x > hi`
// culling reads the way the original does, and the blitters genuinely take a
// source rect, a destination rect and a tint.
#![allow(clippy::manual_range_contains)]
#![allow(clippy::too_many_arguments)]

mod atlas;
mod canvas;
mod entities;
mod game;
mod gearmenu;
mod inventory;
mod items;
mod minimap;
mod passives;
mod player_art;
mod player_palette;
mod sfx;
mod skills;
mod sprite_assets;
mod sprites;
mod state;
mod stats;
mod tree_ui;
mod ui;
mod util;
mod world;

use bevy::asset::RenderAssetUsages;
use bevy::audio::{AudioSource, GlobalVolume, Volume};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::image::ImagePlugin;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::window::{
    CursorOptions, MonitorSelection, PresentMode, PrimaryWindow, WindowMode, WindowResolution,
};
use std::collections::HashMap;
use std::sync::Arc;

use crate::game::{Input as GameInput, Renderer};
use crate::sfx::{SfxId, SFX_IDS};
use crate::sprites::Sheets;
use crate::state::{Game, GameState};
use crate::ui::Ui;
use crate::util::{w2sx, w2sy, VIEW_H, VIEW_W};

// --- command line (the JS build's ?query flags) ------------------------------

#[derive(Resource, Clone, Default)]
struct Flags {
    auto: bool,
    demo: bool,
    sheets: bool,
    warp: u32,
    shot: Option<String>,
    /// write every sprite out as an editable PNG pack, then exit
    export_sprites: bool,
    /// which art pack to load (or write); defaults to assets/sprites/active
    pack: Option<String>,
    /// start wearing this gear, e.g. `helm_iron,body_plate,axe_reaver`
    loadout: Option<String>,
    /// bake the player sheet for one gear loadout into a pack, leaving every
    /// sprite already in that pack untouched
    add_loadout: Option<String>,
    /// let `--add-loadout` re-bake a sheet the pack already has
    force: bool,
    /// rewrite weapon icons in a pack from their painted weapon sprites
    sync_icons: bool,
    /// print where each weapon's icon currently comes from
    icon_status: bool,
    /// choose where a weapon's icon comes from: `axe_carnage=hand|weapon`
    icon_mode: Option<String>,
    /// fill the monitor instead of opening a 960x540 window
    fullscreen: bool,
    /// open a panel straight away, for screenshots: inventory, library, tree,
    /// stats or menu
    ui: Option<String>,
    /// force every atlas node to one biome, so a screenshot can be aimed at it
    biome: Option<String>,
    /// render for N frames, print the frame time, and quit
    fps: u32,
    /// play the exile's whole animation set, in every facing
    anim_demo: bool,
}

fn parse_flags() -> Flags {
    let mut f = Flags::default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].trim_start_matches("--").to_string();
        let (key, inline) = match a.split_once('=') {
            Some((k, v)) => (k.to_string(), Some(v.to_string())),
            None => (a, None),
        };
        let next_value = |i: &mut usize| -> Option<String> {
            if let Some(v) = inline.clone() {
                return Some(v);
            }
            if *i + 1 < args.len() && !args[*i + 1].starts_with("--") {
                *i += 1;
                return Some(args[*i].clone());
            }
            None
        };
        match key.as_str() {
            "auto" => f.auto = true,
            "demo" => f.demo = true,
            "sheets" => f.sheets = true,
            "warp" => f.warp = next_value(&mut i).and_then(|v| v.parse().ok()).unwrap_or(0),
            "shot" => f.shot = next_value(&mut i),
            "export-sprites" => f.export_sprites = true,
            "pack" => f.pack = next_value(&mut i),
            "loadout" => f.loadout = next_value(&mut i),
            "add-loadout" => f.add_loadout = next_value(&mut i),
            "force" => f.force = true,
            "sync-icons" => f.sync_icons = true,
            "icon-status" => f.icon_status = true,
            "icon-mode" => f.icon_mode = next_value(&mut i),
            "fullscreen" => f.fullscreen = true,
            "ui" => f.ui = next_value(&mut i),
            "biome" => f.biome = next_value(&mut i),
            "fps" => f.fps = next_value(&mut i).and_then(|v| v.parse().ok()).unwrap_or(600),
            "anim-demo" => f.anim_demo = true,
            _ => {}
        }
        i += 1;
    }
    f
}

// --- resources ---------------------------------------------------------------

#[derive(Resource)]
struct Frame(Handle<Image>);

#[derive(Resource)]
struct GameRes(Game);

#[derive(Resource)]
struct SheetsRes(Sheets);

#[derive(Resource)]
struct RendererRes(Renderer);

#[derive(Resource, Default)]
struct UiRes(Ui);

#[derive(Resource, Default)]
struct InputRes(GameInput);

#[derive(Resource)]
struct Sounds {
    fx: HashMap<u8, Handle<AudioSource>>,
    ambient: Handle<AudioSource>,
    started: bool,
}

#[derive(Component)]
struct ScreenSprite;

#[derive(Component)]
struct AmbientLoop;

/// Mirrors `Game::state` so systems can be scheduled on it the Bevy way.
#[derive(States, Debug, Clone, PartialEq, Eq, Hash, Default)]
enum AppState {
    #[default]
    Title,
    Atlas,
    Play,
    Dead,
}

fn main() {
    let flags = parse_flags();
    if flags.icon_status || flags.icon_mode.is_some() {
        let pack = flags
            .pack
            .clone()
            .or_else(sprite_assets::active_pack)
            .unwrap_or_else(|| sprite_assets::BASE_PACK.to_string());
        if let Some(spec) = &flags.icon_mode {
            let (id, mode) = spec.split_once('=').unwrap_or((spec.as_str(), "weapon"));
            match sprite_assets::IconMode::parse(mode)
                .ok_or_else(|| format!("icon mode must be hand or weapon, got '{mode}'"))
                .and_then(|m| sprite_assets::set_icon_mode(&pack, id, m))
            {
                Ok(msg) => println!("{msg}"),
                Err(e) => {
                    eprintln!("icon-mode failed: {e}");
                    std::process::exit(1);
                }
            }
        } else {
            println!("{}", sprite_assets::icon_status_json(&pack));
        }
        return;
    }
    if flags.sync_icons {
        let pack = flags
            .pack
            .clone()
            .or_else(sprite_assets::active_pack)
            .unwrap_or_else(|| sprite_assets::BASE_PACK.to_string());
        match sprite_assets::sync_weapon_icons(&pack) {
            Ok(n) => println!("{n} weapon icon(s) in {pack} now match their painted weapon"),
            Err(e) => {
                eprintln!("sync-icons failed: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if flags.export_sprites || flags.add_loadout.is_some() {
        export_sprites(&flags);
        return;
    }
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "ASHEN EXILE".into(),
                        resolution: WindowResolution::new(VIEW_W as u32 * 2, VIEW_H as u32 * 2),
                        // borderless keeps the desktop resolution, so `present`
                        // just picks a bigger integer scale and letterboxes
                        mode: if flags.fullscreen {
                            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
                        } else {
                            WindowMode::Windowed
                        },
                        // the probe wants to know what a frame really costs, and
                        // vsync would only ever answer "one refresh"
                        present_mode: if flags.fps > 0 {
                            PresentMode::AutoNoVsync
                        } else {
                            PresentMode::AutoVsync
                        },
                        ..default()
                    }),
                    primary_cursor_options: Some(CursorOptions {
                        visible: false,
                        ..default()
                    }),
                    ..default()
                })
                .set(ImagePlugin::default_nearest()),
        )
        .insert_resource(ClearColor(Color::srgb_u8(5, 4, 9)))
        .insert_resource(GlobalVolume {
            volume: Volume::Linear(crate::sfx::MASTER),
        })
        .insert_resource(flags)
        .init_resource::<UiRes>()
        .init_resource::<InputRes>()
        .init_state::<AppState>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                gather_input,
                step_game,
                present,
                play_queued_sfx,
                sync_state,
                screenshot_and_exit,
                fps_probe,
            )
                .chain(),
        )
        .run();
}

/// `--export-sprites` — bake everything and write it out as an editable pack,
/// without opening a window. The pack it writes is the one the editor loads.
fn export_sprites(flags: &Flags) {
    let pack = flags
        .pack
        .clone()
        .unwrap_or_else(|| sprite_assets::BASE_PACK.to_string());
    let mut sheets = Sheets::build(&crate::skills::gem_colors());

    // --add-loadout only adds the one sheet, so art already painted survives
    if let Some(spec) = &flags.add_loadout {
        // load the pack first, so a sheet baked now picks up the palette of any
        // item icon that has been repainted in it
        sheets.overrides = sprite_assets::load_pack(&pack);
        match sprite_assets::parse_loadout(spec) {
            Some(eq) => match sprite_assets::add_loadout(&mut sheets, &pack, &eq, flags.force) {
                Ok(msg) => println!("{msg}"),
                Err(e) => {
                    eprintln!("add-loadout failed: {e}");
                    std::process::exit(1);
                }
            },
            None => {
                eprintln!("--add-loadout: unknown item in '{spec}'");
                std::process::exit(1);
            }
        }
        return;
    }

    // refresh every player loadout the pack already carries, plus any that was
    // asked for on the command line
    let mut loadouts = sprite_assets::loadouts_in_pack(&pack);
    if let Some(spec) = &flags.loadout {
        match sprite_assets::parse_loadout(spec) {
            Some(eq) if !loadouts.contains(&eq) => loadouts.push(eq),
            Some(_) => {}
            None => eprintln!("--loadout: unknown item in '{spec}', ignoring"),
        }
    }
    match sprite_assets::export_pack(
        &mut sheets,
        &pack,
        &loadouts,
        sprite_assets::ExportMode::Everything,
    ) {
        Ok(n) => println!("{}", sprite_assets::describe_pack(&pack, n)),
        Err(e) => {
            eprintln!("export failed: {e}");
            std::process::exit(1);
        }
    }
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut sounds: ResMut<Assets<AudioSource>>,
    flags: Res<Flags>,
) {
    // --- bake every sprite, swap in any edited art, then build the world ---
    let mut sheets = Sheets::build(&crate::skills::gem_colors());
    if let Some(pack) = flags.pack.clone().or_else(sprite_assets::active_pack) {
        let ov = sprite_assets::load_pack(&pack);
        let mut n = sprite_assets::apply_overrides(&mut sheets, &ov);
        // a painted weapon supplies its own icon, unless the icon was painted too
        let icons = sprite_assets::derive_weapon_icons(&mut sheets, &ov);
        sheets.overrides = ov;
        // player sheets are baked per loadout, so they take their override as
        // they come out of the baker — including the ones already cached
        n += sprite_assets::refresh_player_sheets(&mut sheets, &items::Equipment::starter());
        if icons > 0 {
            info!("sprite pack '{pack}': {icons} weapon icon(s) taken from painted weapons");
        }
        info!("sprite pack '{pack}': {n} sprites loaded");
    }
    let mut g = game::new_game(&sheets, flags.demo);
    if let Some(name) = &flags.biome {
        match atlas::BIOMES
            .iter()
            .find(|b| atlas::biome(**b).short.eq_ignore_ascii_case(name))
        {
            Some(b) => {
                for n in g.atlas.nodes.iter_mut() {
                    n.biome = *b;
                    n.name = format!("THE {}", atlas::biome(*b).name);
                }
            }
            None => eprintln!("--biome: unknown biome '{name}'"),
        }
    }
    if let Some(spec) = &flags.loadout {
        match sprite_assets::parse_loadout(spec) {
            Some(eq) => {
                g.start_eq = Some(eq);
                sheets.ensure_player_sheet(&eq);
                g.player.eq = eq;
                entities::recalc_player(&mut g.player);
            }
            None => eprintln!("--loadout: unknown item in '{spec}', ignoring"),
        }
    }
    game::boot_world(&mut g);
    if flags.auto || flags.demo {
        game::start_run(&mut g, &mut sheets);
    }

    // in the animation demo the warp is a seek, not a simulation: it picks
    // which animation the cycle is showing
    if flags.anim_demo {
        g.time = flags.warp as f32;
    }

    // --- ?warp=N: simulate N seconds instantly, for headless QA ---
    if flags.warp > 0 && g.state != GameState::Title && !flags.anim_demo {
        let mut input = GameInput::default();
        let steps = flags.warp * 60;
        for _ in 0..steps {
            match g.state {
                GameState::Play => {
                    if g.demo {
                        game::demo_drive(&mut g, &mut input);
                    }
                    game::update(&mut g, &input, 1.0 / 60.0, &sheets);
                }
                // a warp long enough to finish a map keeps going into the next
                GameState::Atlas if g.demo => {
                    let next = (0..g.atlas.nodes.len())
                        .find(|n| !g.atlas.nodes[*n].completed)
                        .unwrap_or(0);
                    game::enter_node(&mut g, &mut sheets, next);
                }
                GameState::Dead if g.demo => game::resurrect(&mut g),
                _ => break,
            }
            g.leveled = false; // no tree pop-ups during a headless warp
        }
    }

    // --- the frame buffer the game draws into, as a texture ---
    let img = Image::new(
        Extent3d {
            width: VIEW_W as u32,
            height: VIEW_H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0u8; (VIEW_W * VIEW_H * 4) as usize],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    let handle = images.add(img);

    commands.spawn((
        Camera2d,
        Tonemapping::None,
        DebandDither::Disabled,
        Msaa::Off,
    ));
    commands.spawn((
        Sprite {
            image: handle.clone(),
            custom_size: Some(Vec2::new(VIEW_W as f32 * 2.0, VIEW_H as f32 * 2.0)),
            ..default()
        },
        ScreenSprite,
    ));

    // --- synthesised audio ---
    let mut fx = HashMap::new();
    for id in SFX_IDS {
        let bytes: Arc<[u8]> = sfx::bake(id).into();
        fx.insert(id as u8, sounds.add(AudioSource { bytes }));
    }
    let ambient_bytes: Arc<[u8]> = sfx::bake_ambient().into();
    commands.insert_resource(Sounds {
        fx,
        ambient: sounds.add(AudioSource {
            bytes: ambient_bytes,
        }),
        started: false,
    });

    commands.insert_resource(Frame(handle));
    commands.insert_resource(SheetsRes(sheets));
    commands.insert_resource(GameRes(g));
    commands.insert_resource(RendererRes(Renderer::new()));
}

/// Translate Bevy input into the flat key/mouse state the game logic reads,
/// mapping the cursor from window pixels into the 480x270 view.
fn gather_input(
    mut input: ResMut<InputRes>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    sprite: Query<&Sprite, With<ScreenSprite>>,
) {
    let i = &mut input.0;
    i.up = keys.pressed(KeyCode::KeyW);
    i.down = keys.pressed(KeyCode::KeyS);
    i.left = keys.pressed(KeyCode::KeyA);
    i.right = keys.pressed(KeyCode::KeyD);
    i.space = keys.pressed(KeyCode::Space);
    // R opens the inventory now, so the sixth gem slot is on C
    let slot_codes = [
        KeyCode::KeyQ,
        KeyCode::KeyE,
        KeyCode::KeyF,
        KeyCode::KeyC,
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
    ];
    for (n, code) in slot_codes.into_iter().enumerate() {
        i.slot_keys[n] = keys.pressed(code);
    }
    i.g = keys.just_pressed(KeyCode::KeyG);
    i.r_key = keys.just_pressed(KeyCode::KeyR);
    i.t = keys.just_pressed(KeyCode::KeyT);
    i.p = keys.just_pressed(KeyCode::KeyP);
    i.esc = keys.just_pressed(KeyCode::Escape);
    i.enter = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter);
    i.m = keys.just_pressed(KeyCode::KeyM);
    i.n = keys.just_pressed(KeyCode::KeyN);

    let mb = [MouseButton::Left, MouseButton::Middle, MouseButton::Right];
    for (n, b) in mb.into_iter().enumerate() {
        let pressed = buttons.pressed(b);
        if !pressed {
            i.swallow[n] = false;
        }
        i.mb[n] = pressed && !i.swallow[n];
        i.click[n] = buttons.just_pressed(b);
    }

    let scale = sprite
        .iter()
        .next()
        .and_then(|s| s.custom_size)
        .map(|s| s.x / VIEW_W as f32)
        .unwrap_or(1.0)
        .max(1.0);
    if let Ok(w) = windows.single() {
        if let Some(pos) = w.cursor_position() {
            let cx = w.width() / 2.0;
            let cy = w.height() / 2.0;
            i.mx = (pos.x - cx) / scale + VIEW_W as f32 / 2.0;
            i.my = (pos.y - cy) / scale + VIEW_H as f32 / 2.0;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn step_game(
    time: Res<Time>,
    flags: Res<Flags>,
    mut input: ResMut<InputRes>,
    mut game: ResMut<GameRes>,
    mut sheets: ResMut<SheetsRes>,
    mut renderer: ResMut<RendererRes>,
    mut panels: ResMut<UiRes>,
    mut volume: ResMut<GlobalVolume>,
    mut sounds: ResMut<Sounds>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let dt = time.delta_secs().min(0.05);
    let g = &mut game.0;
    let i = &mut input.0;
    let ui = &mut panels.0;
    g.shx = 0.0;
    g.shy = 0.0;

    if flags.anim_demo {
        sheets.0.ensure_player_sheet(&g.player.eq);
        game::draw_anim_demo(&mut renderer.0, g, &sheets.0);
        g.time += dt;
        return;
    }
    if flags.sheets {
        game::draw_sheet_debug(&mut renderer.0, g, &sheets.0);
        g.time += dt;
        return;
    }

    // --ui NAME: open a panel on the first frame, for headless screenshots
    if let Some(name) = &flags.ui {
        if !ui.opened_once {
            ui.opened_once = true;
            match name.as_str() {
                "inventory" | "inv" => ui.inv_open = true,
                "library" | "gear" => {
                    ui.gear.open = true;
                    ui.gear.layout();
                }
                "skills" => {
                    ui.gear.open = true;
                    ui.gear.tab = gearmenu::Tab::Skills;
                    ui.gear.layout();
                }
                "auras" => {
                    ui.gear.open = true;
                    ui.gear.tab = gearmenu::Tab::Auras;
                    ui.gear.layout();
                }
                "tree" => {
                    ui.tree.open = true;
                    ui.tree.recentre(&g.player.allocated);
                }
                "stats" => ui.stats_open = true,
                "map" => ui.map.open_on(&g.world, g.player.x, g.player.y),
                "menu" | "esc" => ui.esc_open = true,
                _ => {}
            }
        }
    }

    // --- window-level input the JS handled in its keydown/mousedown hooks ---
    ui::keys(ui, g, i);
    ui::update(ui, g, i, dt);
    if !ui.modal() {
        if i.enter && g.state == GameState::Dead {
            game::resurrect(g);
        }
        if i.n {
            g.muted = !g.muted;
            volume.volume = Volume::Linear(if g.muted { 0.0 } else { crate::sfx::MASTER });
            g.msg(
                if g.muted { "MUTED" } else { "SOUND ON" },
                util::hex("#c8b98a"),
            );
        }
    }
    // The tree and the area map drive themselves from the held button in
    // `ui::update`, so the click dispatch must not spend it out from under them.
    let mouse_owned = ui.tree.open || ui.map.open;
    for (b, right) in [(0usize, false), (2usize, true)] {
        if mouse_owned || !i.click[b] {
            continue;
        }
        let (mx, my) = (i.mx, i.my);
        if ui::click(ui, g, &mut sheets.0, mx, my, right) {
            i.spend(b);
            continue;
        }
        if right {
            continue;
        }
        match g.state {
            GameState::Title => {
                // startGame(): kick the audio context off, then roll a fresh run
                if !sounds.started {
                    sounds.started = true;
                    commands.spawn((
                        AudioPlayer(sounds.ambient.clone()),
                        PlaybackSettings::LOOP,
                        AmbientLoop,
                    ));
                }
                game::start_run(g, &mut sheets.0);
                i.spend(0);
            }
            GameState::Atlas => {
                let n = if ui.stats_open && mx > ui::stats_panel_left() {
                    -1 // that patch of the atlas is behind the character sheet
                } else {
                    g.atlas.node_at(mx, my)
                };
                if n >= 0 {
                    g.cleared = None;
                    game::enter_node(g, &mut sheets.0, n as usize);
                }
                i.spend(0);
            }
            _ => {}
        }
    }

    if flags.demo && !ui.modal() {
        match g.state {
            GameState::Play => game::demo_drive(g, i),
            // the demo runs the whole loop: clear a map, come back, pick another
            GameState::Atlas => {
                let next = (0..g.atlas.nodes.len())
                    .find(|n| !g.atlas.nodes[*n].completed)
                    .unwrap_or(0);
                game::enter_node(g, &mut sheets.0, next);
            }
            GameState::Dead => game::resurrect(g),
            GameState::Title => {}
        }
    }

    match g.state {
        GameState::Play => {
            if !ui.modal() {
                game::update(g, i, dt, &sheets.0); // a panel freezes the world
            }
        }
        GameState::Dead => g.time += dt,
        GameState::Atlas => {
            g.time += dt;
            g.atlas.hover = if ui.modal() || (ui.stats_open && i.mx > ui::stats_panel_left()) {
                -1
            } else {
                g.atlas.node_at(i.mx, i.my)
            };
        }
        GameState::Title => {
            // title: slow ambient pan over the world
            g.time += dt;
            g.cam.x = w2sx(g.player.x, g.player.y) + (g.time * 0.1).sin() * 40.0;
            g.cam.y = w2sy(g.player.x, g.player.y) + (g.time * 0.13).cos() * 20.0;
        }
    }

    // a level-up hands you a point; the tree opens so you can spend it
    if g.leveled {
        g.leveled = false;
        if !flags.demo && g.state == GameState::Play {
            ui.close_all();
            ui.tree.open = true;
            ui.tree.recentre(&g.player.allocated);
            i.clear_held();
        }
    }

    game::render(&mut renderer.0, g, &mut sheets.0, ui, i);

    if g.quit {
        exit.write(AppExit::Success);
    }
}

/// Upload the finished frame and keep the sprite at an integer pixel scale.
fn present(
    frame: Res<Frame>,
    renderer: Res<RendererRes>,
    mut images: ResMut<Assets<Image>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut sprite: Query<&mut Sprite, With<ScreenSprite>>,
) {
    if let Some(img) = images.get_mut(&frame.0) {
        if let Some(data) = img.data.as_mut() {
            data.copy_from_slice(&renderer.0.frame.px);
        }
    }
    if let (Ok(w), Ok(mut s)) = (windows.single(), sprite.single_mut()) {
        let scale = (w.width() / VIEW_W as f32)
            .min(w.height() / VIEW_H as f32)
            .floor()
            .max(1.0);
        s.custom_size = Some(Vec2::new(VIEW_W as f32 * scale, VIEW_H as f32 * scale));
    }
}

/// Play whatever the simulation asked for this frame.
fn play_queued_sfx(mut game: ResMut<GameRes>, sounds: Res<Sounds>, mut commands: Commands) {
    let queue: Vec<SfxId> = game.0.sfx_queue.drain(..).collect();
    for id in queue {
        if let Some(h) = sounds.fx.get(&(id as u8)) {
            commands.spawn((AudioPlayer(h.clone()), PlaybackSettings::DESPAWN));
        }
    }
}

fn sync_state(
    game: Res<GameRes>,
    cur: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
) {
    let want = match game.0.state {
        GameState::Title => AppState::Title,
        GameState::Atlas => AppState::Atlas,
        GameState::Play => AppState::Play,
        GameState::Dead => AppState::Dead,
    };
    if *cur.get() != want {
        next.set(want);
    }
}

/// `--shot out.png` renders a few frames, saves one and quits — headless QA.
/// `--fps N` renders N frames, reports how long they took, and quits. The
/// renderer is a CPU rasteriser, so this is the only honest way to find out
/// what a change to it cost.
fn fps_probe(
    flags: Res<Flags>,
    time: Res<Time>,
    mut frames: Local<u32>,
    mut total: Local<f32>,
    mut exit: MessageWriter<AppExit>,
) {
    if flags.fps == 0 {
        return;
    }
    *frames += 1;
    // the first handful of frames carry startup costs that are not the renderer
    if *frames > 10 {
        *total += time.delta_secs();
    }
    if *frames >= flags.fps + 10 {
        let avg = *total / flags.fps as f32;
        println!(
            "{} frames: {:.2} ms/frame, {:.0} fps",
            flags.fps,
            avg * 1000.0,
            1.0 / avg
        );
        exit.write(AppExit::Success);
    }
}

fn screenshot_and_exit(
    flags: Res<Flags>,
    mut frames: Local<u32>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = flags.shot.clone() else {
        return;
    };
    *frames += 1;
    if *frames == 30 {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    } else if *frames > 34 {
        exit.write(AppExit::Success);
    }
}
