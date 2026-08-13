// ---------------------------------------------------------------------------
// sprite_assets.rs — bridge between the procedural sprite bakers and the
// pixel-art editor in tools/sprite-editor.
//
//   --export-sprites  writes every baked sheet/texture as a PNG into
//                     assets/sprites/generated/ plus a manifest.json with all
//                     frame/anchor/animation metadata, then exits.
//
//   apply_overrides() runs at every boot: any assets/sprites/<name>.png
//                     (saved by the editor) replaces the baked texture of the
//                     same name, so edits show up in the game.
// ---------------------------------------------------------------------------

use crate::skills::{gem_def, ALL_GEMS};
use crate::sprites::*;
use macroquad::prelude::*;

pub const SPRITE_DIR: &str = "assets/sprites";

enum Slot<'a> {
    Sheet(&'a mut Sheet),
    Static {
        tex: &'a mut Texture2D,
        ax: f32,
        ay: f32,
        grid: Option<(f32, f32)>, // frame cell size for atlases (tiles)
    },
}

fn prop_slug(k: PropKind) -> &'static str {
    match k {
        PropKind::Pillar => "pillar",
        PropKind::PillarBroken => "pillar_broken",
        PropKind::Rock => "rock",
        PropKind::Bones => "bones",
        PropKind::Grave => "grave",
        PropKind::Tree => "tree",
        PropKind::Shroom => "shroom",
        PropKind::Torch => "torch",
    }
}

// every editable texture in the game, with a stable name and category
fn slots(s: &mut Sheets) -> Vec<(String, &'static str, Slot<'_>)> {
    let mut v: Vec<(String, &'static str, Slot)> = vec![
        ("player".into(), "actors", Slot::Sheet(&mut s.player)),
        ("zombie".into(), "actors", Slot::Sheet(&mut s.zombie)),
        ("skeleton".into(), "actors", Slot::Sheet(&mut s.skeleton)),
        ("archer".into(), "actors", Slot::Sheet(&mut s.archer)),
        ("cultist".into(), "actors", Slot::Sheet(&mut s.cultist)),
        ("bloater".into(), "actors", Slot::Sheet(&mut s.bloater)),
        ("fx_explosion".into(), "effects", Slot::Sheet(&mut s.fx_explosion)),
        ("fx_explosion_big".into(), "effects", Slot::Sheet(&mut s.fx_explosion_big)),
        ("fx_frostnova".into(), "effects", Slot::Sheet(&mut s.fx_frostnova)),
        ("fx_slamdust".into(), "effects", Slot::Sheet(&mut s.fx_slamdust)),
        ("fx_spark".into(), "effects", Slot::Sheet(&mut s.fx_spark)),
        ("fx_frostspark".into(), "effects", Slot::Sheet(&mut s.fx_frostspark)),
        ("fx_shockspark".into(), "effects", Slot::Sheet(&mut s.fx_shockspark)),
        ("fx_blood".into(), "effects", Slot::Sheet(&mut s.fx_blood)),
        ("fx_flame".into(), "effects", Slot::Sheet(&mut s.fx_flame)),
        ("proj_fireball".into(), "projectiles", Slot::Sheet(&mut s.proj_fireball)),
        ("proj_frostbolt".into(), "projectiles", Slot::Sheet(&mut s.proj_frostbolt)),
        ("proj_knife".into(), "projectiles", Slot::Sheet(&mut s.proj_knife)),
        ("proj_arrow".into(), "projectiles", Slot::Sheet(&mut s.proj_arrow)),
        ("proj_cultbolt".into(), "projectiles", Slot::Sheet(&mut s.proj_cultbolt)),
    ];
    for (i, d) in s.decal_crack.iter_mut().enumerate() {
        let (ax, ay) = (d.ax, d.ay);
        v.push((
            format!("decal_crack_{i}"),
            "decals",
            Slot::Static { tex: &mut d.tex, ax, ay, grid: None },
        ));
    }
    {
        let (ax, ay) = (s.decal_scorch.ax, s.decal_scorch.ay);
        v.push((
            "decal_scorch".into(),
            "decals",
            Slot::Static { tex: &mut s.decal_scorch.tex, ax, ay, grid: None },
        ));
    }
    for (i, d) in s.decal_blood.iter_mut().enumerate() {
        let (ax, ay) = (d.ax, d.ay);
        v.push((
            format!("decal_blood_{i}"),
            "decals",
            Slot::Static { tex: &mut d.tex, ax, ay, grid: None },
        ));
    }
    v.push((
        "tiles".into(),
        "environment",
        Slot::Static { tex: &mut s.tiles, ax: 0.0, ay: 0.0, grid: Some((32.0, 16.0)) },
    ));
    for (k, p) in s.props.iter_mut() {
        let (ax, ay) = (p.ax, p.ay);
        v.push((
            format!("prop_{}", prop_slug(*k)),
            "environment",
            Slot::Static { tex: &mut p.tex, ax, ay, grid: None },
        ));
    }
    for (id, t) in s.icons.iter_mut() {
        v.push((
            format!("icon_{id}"),
            "icons",
            Slot::Static { tex: t, ax: 0.0, ay: 0.0, grid: None },
        ));
    }
    for (i, (_, sheet)) in s.gem_sprites.iter_mut().enumerate() {
        v.push((
            format!("gem_{}", gem_def(ALL_GEMS[i]).icon),
            "pickups",
            Slot::Sheet(sheet),
        ));
    }
    {
        let (ax, ay) = (s.orb_hp.ax, s.orb_hp.ay);
        v.push((
            "orb_hp".into(),
            "pickups",
            Slot::Static { tex: &mut s.orb_hp.tex, ax, ay, grid: None },
        ));
    }
    {
        let (ax, ay) = (s.orb_mp.ax, s.orb_mp.ay);
        v.push((
            "orb_mp".into(),
            "pickups",
            Slot::Static { tex: &mut s.orb_mp.tex, ax, ay, grid: None },
        ));
    }
    v
}

// Image::export_png flips vertically (it expects bottom-up screen data);
// pre-flip so the file comes out in texture order (top row first).
fn export_png_topdown(img: &Image, path: &str) {
    let row = img.width as usize * 4;
    let mut flipped = Image {
        width: img.width,
        height: img.height,
        bytes: vec![0; img.bytes.len()],
    };
    for y in 0..img.height as usize {
        let src = (img.height as usize - 1 - y) * row;
        flipped.bytes[y * row..y * row + row].copy_from_slice(&img.bytes[src..src + row]);
    }
    flipped.export_png(path);
}

pub fn export_sprites(sheets: &mut Sheets) {
    let gen_dir = format!("{SPRITE_DIR}/generated");
    std::fs::create_dir_all(&gen_dir).expect("create sprite dir");
    let mut entries: Vec<String> = Vec::new();
    for (name, cat, slot) in slots(sheets) {
        let (img, meta) = match &slot {
            Slot::Sheet(sh) => {
                let img = sh.tex.get_texture_data();
                let anims = sh
                    .anims
                    .iter()
                    .map(|(id, a)| {
                        format!(
                            r#"{{"id":"{:?}","row":{},"frames":{},"fps":{},"looped":{}}}"#,
                            id, a.row, a.frames, a.fps, a.looped
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                let meta = format!(
                    r#""kind":"sheet","fw":{},"fh":{},"ax":{},"ay":{},"dirs":{},"tinted":{},"anims":[{}]"#,
                    sh.fw, sh.fh, sh.ax, sh.ay, sh.dirs, sh.white.is_some(), anims
                );
                (img, meta)
            }
            Slot::Static { tex, ax, ay, grid } => {
                let img = tex.get_texture_data();
                let mut meta = format!(r#""kind":"static","ax":{ax},"ay":{ay}"#);
                if let Some((gw, gh)) = grid {
                    meta.push_str(&format!(r#","fw":{gw},"fh":{gh}"#));
                }
                (img, meta)
            }
        };
        export_png_topdown(&img, &format!("{gen_dir}/{name}.png"));
        entries.push(format!(
            r#"{{"name":"{}","category":"{}","w":{},"h":{},{}}}"#,
            name, cat, img.width, img.height, meta
        ));
    }
    let manifest = format!(
        "{{\"version\":1,\"entries\":[\n{}\n]}}\n",
        entries.join(",\n")
    );
    std::fs::write(format!("{SPRITE_DIR}/manifest.json"), manifest).expect("write manifest");
    println!(
        "exported {} sprites to {SPRITE_DIR}/generated/ + manifest.json",
        entries.len()
    );
}

fn tex_nearest(img: &Image) -> Texture2D {
    let t = Texture2D::from_image(img);
    t.set_filter(FilterMode::Nearest);
    t
}

fn silhouette_of(img: &Image) -> Image {
    let mut out = img.clone();
    for px in out.bytes.chunks_exact_mut(4) {
        if px[3] > 0 {
            px[0] = 255;
            px[1] = 255;
            px[2] = 255;
        }
    }
    out
}

pub fn apply_overrides(sheets: &mut Sheets) {
    let mut n = 0;
    for (name, _, slot) in slots(sheets) {
        let path = format!("{SPRITE_DIR}/{name}.png");
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let img = match Image::from_file_with_format(&bytes, Some(ImageFormat::Png)) {
            Ok(i) => i,
            Err(e) => {
                eprintln!("sprite override {path}: failed to decode: {e}");
                continue;
            }
        };
        let cur = match &slot {
            Slot::Sheet(sh) => &sh.tex,
            Slot::Static { tex, .. } => tex,
        };
        if img.width as f32 != cur.width() || img.height as f32 != cur.height() {
            eprintln!(
                "sprite override {path}: size {}x{} doesn't match expected {}x{}, skipped",
                img.width,
                img.height,
                cur.width(),
                cur.height()
            );
            continue;
        }
        match slot {
            Slot::Sheet(sh) => {
                sh.tex = tex_nearest(&img);
                if sh.white.is_some() {
                    sh.white = Some(tex_nearest(&silhouette_of(&img)));
                }
            }
            Slot::Static { tex, .. } => *tex = tex_nearest(&img),
        }
        n += 1;
    }
    if n > 0 {
        println!("loaded {n} sprite override(s) from {SPRITE_DIR}/");
    }
}
