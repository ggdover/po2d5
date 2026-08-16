// ---------------------------------------------------------------------------
// sprite_assets.rs — the bridge between the procedural bakers and the pixel-art
// editor in tools/sprite-editor.
//
// Every drawable in the game is enumerated here under a stable name, so it can
// be written out as a PNG, edited, and read back in at boot.
//
//   --export-sprites [--pack NAME]
//       bakes everything and writes assets/sprites/<pack>/*.png plus a
//       manifest.json describing frame sizes, anchors and animations.
//
//   at boot
//       the active pack (assets/sprites/active, or --pack NAME) is loaded and
//       each PNG replaces the baked art of the same name — including player
//       sheets, which are baked per gear loadout and so are named per loadout.
//
// Packs are whole, self-contained copies of the game's art, which is what makes
// keeping several versions around and switching between them cheap.
// ---------------------------------------------------------------------------

use crate::canvas::Canvas;
use crate::items::{item, items, Equipment, Item, ItemId, SlotKind, WpnArt};

use crate::sprites::{
    actor_def, bake_item_icon, bake_item_icon_from, bake_weapon_sprite, ActorDef, ActorKind, Anim,
    AnimId, Art, PropKind, Sheet, Sheets, PROP_KINDS, WPN_GRIP_X, WPN_GRIP_Y, WPN_SPRITE_H,
    WPN_SPRITE_W,
};
use crate::util::Rgba;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const SPRITE_ROOT: &str = "assets/sprites";
/// The pack `--export-sprites` writes by default: pristine, procedurally baked
/// art, and the thing every other pack is diffed against.
pub const BASE_PACK: &str = "base";

// ---------------------------------------------------------------------------
// what an editable asset looks like
// ---------------------------------------------------------------------------

pub enum SlotKindMeta {
    /// An animated sheet: a grid of `fw` x `fh` frames, `dirs` rows per anim.
    Sheet {
        fw: i32,
        fh: i32,
        ax: f32,
        ay: f32,
        dirs: usize,
        anims: Vec<(&'static str, Anim)>,
    },
    /// A single image drawn from an anchor point.
    Static { ax: f32, ay: f32 },
}

pub struct Slot<'a> {
    pub name: String,
    pub category: &'static str,
    pub meta: SlotKindMeta,
    pub img: &'a mut Canvas,
}

fn sheet_meta(s: &Sheet) -> SlotKindMeta {
    SlotKindMeta::Sheet {
        fw: s.fw,
        fh: s.fh,
        ax: s.ax,
        ay: s.ay,
        dirs: s.dirs,
        anims: s.anims.iter().map(|(id, a)| (id.name(), *a)).collect(),
    }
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
        PropKind::Cactus => "cactus",
        PropKind::CactusSmall => "cactus_small",
        PropKind::PalmTree => "palm",
        PropKind::DeadBush => "dead_bush",
        PropKind::DesertRock => "desert_rock",
        PropKind::SnowTree => "snow_tree",
        PropKind::IceSpike => "ice_spike",
        PropKind::Snowdrift => "snowdrift",
        PropKind::FrozenRock => "frozen_rock",
        PropKind::LavaRock => "lava_rock",
        PropKind::MagmaVent => "magma_vent",
        PropKind::CharredTree => "charred_tree",
        PropKind::Obsidian => "obsidian",
        PropKind::JungleTree => "jungle_tree",
        PropKind::Fern => "fern",
        PropKind::Reeds => "reeds",
        PropKind::GlowMushroom => "glow_mushroom",
        PropKind::GlowFlower => "glow_flower",
        PropKind::Coral => "coral",
        PropKind::SaltCrystal => "salt_crystal",
        PropKind::FungalCap => "fungal_cap",
        PropKind::Obelisk => "obelisk",
        PropKind::Bridge => "bridge",
    }
}

const FX_SLUGS: [(u8, &str); 9] = [
    (0, "explosion"),
    (1, "explosion_big"),
    (2, "frostnova"),
    (3, "slamdust"),
    (4, "spark"),
    (5, "frostspark"),
    (6, "shockspark"),
    (7, "blood"),
    (8, "flame"),
];

const PROJ_SLUGS: [(u8, &str); 9] = [
    (0, "fireball"),
    (1, "frostbolt"),
    (2, "knife"),
    (3, "arrow"),
    (4, "bolt"),
    (5, "cultbolt"),
    (6, "spark"),
    (7, "balllightning"),
    (8, "venom"),
];

/// Every weapon that can be painted: the player's, and the ones monsters carry.
/// The name is what the editor lists and what the pack stores.
pub fn weapon_sprites() -> Vec<(String, WpnArt)> {
    let mut v: Vec<(String, WpnArt)> = items()
        .iter()
        .filter(|it| it.slot == SlotKind::Weapon)
        .map(|it| (format!("weapon_{}", it.id), it.art))
        .collect();
    for (kind, slug) in [
        (ActorKind::Skeleton, "skeleton_sword"),
        (ActorKind::Archer, "archer_bow"),
    ] {
        if let Some(art) = actor_def(kind).wpn {
            v.push((format!("weapon_{slug}"), art));
        }
    }
    v
}

/// The painted weapon for an item, if the pack has one that has actually been
/// painted. A pack always ships the reference pose, and stamping a rotated copy
/// of it would be a worse picture than drawing the weapon at that angle in the
/// first place — so an untouched reference is ignored and the game draws the
/// weapon the way it always did.
pub fn weapon_sprite(ov: &Overrides, name: &str, art: &WpnArt) -> Option<Canvas> {
    let c = ov.images.get(name)?;
    if c.px == bake_weapon_sprite(art).px {
        return None;
    }
    if c.w != WPN_SPRITE_W || c.h != WPN_SPRITE_H {
        eprintln!(
            "painted weapon '{name}': {}x{} does not match the {WPN_SPRITE_W}x{WPN_SPRITE_H} the game stamps, skipped",
            c.w, c.h
        );
        return None;
    }
    Some(Canvas {
        w: c.w,
        h: c.h,
        px: c.px.clone(),
        alpha: 1.0,
    })
}

/// True when a pack's icon for this item is still exactly what the game bakes,
/// i.e. nobody has painted it.
fn icon_is_untouched(ov: &Overrides, it: &Item) -> bool {
    match ov.images.get(&format!("item_{}", it.id)) {
        None => true,
        Some(c) => c.px == bake_item_icon(it).img.px,
    }
}

/// The icon a weapon should have in this pack: its painting, if the pack says
/// this icon follows the weapon (or has not said otherwise and the icon is
/// still the plain baked one).
fn derived_icon(ov: &Overrides, it: &Item) -> Option<Art> {
    let painted = weapon_sprite(ov, &format!("weapon_{}", it.id), &it.art)?;
    let follows = match ov.icon_modes.get(it.id) {
        Some(IconMode::Hand) => false,
        Some(IconMode::Weapon) => true,
        None => icon_is_untouched(ov, it),
    };
    follows.then(|| bake_item_icon_from(it, Some(&painted)))
}

/// Point every weapon icon at the weapon that is actually swung, so the thing
/// on the ground matches the thing in the exile's hands. An icon somebody
/// painted by hand is left alone — their drawing beats a derived one.
pub fn derive_weapon_icons(sheets: &mut Sheets, ov: &Overrides) -> usize {
    let mut n = 0;
    for (i, it) in items().iter().enumerate() {
        if it.slot != SlotKind::Weapon {
            continue;
        }
        if let Some(art) = derived_icon(ov, it) {
            sheets.item_icons[i] = art;
            n += 1;
        }
    }
    n
}

// ---------------------------------------------------------------------------
// where a weapon's icon comes from
//
// A pack records the choice per weapon in `icon-modes.txt`, and keeps any
// hand-drawn icon in `hand/` even while the derived one is in use, so switching
// back and forth never costs you the drawing.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IconMode {
    /// The icon in the pack is a drawing and is used as it is.
    Hand,
    /// The icon is redrawn from the weapon's painted sprite.
    Weapon,
}

impl IconMode {
    pub fn as_str(self) -> &'static str {
        match self {
            IconMode::Hand => "hand",
            IconMode::Weapon => "weapon",
        }
    }
    pub fn parse(s: &str) -> Option<IconMode> {
        match s.trim() {
            "hand" => Some(IconMode::Hand),
            "weapon" => Some(IconMode::Weapon),
            _ => None,
        }
    }
}

fn modes_path(pack: &str) -> PathBuf {
    pack_dir(pack).join("icon-modes.txt")
}

fn hand_icon_path(pack: &str, item_id: &str) -> PathBuf {
    pack_dir(pack)
        .join("hand")
        .join(format!("item_{item_id}.png"))
}

pub fn read_icon_modes(pack: &str) -> HashMap<String, IconMode> {
    let mut out = HashMap::new();
    let Ok(txt) = std::fs::read_to_string(modes_path(pack)) else {
        return out;
    };
    for line in txt.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        if let Some(m) = IconMode::parse(v) {
            out.insert(k.trim().to_string(), m);
        }
    }
    out
}

const MODES_HEADER: &str = "\
# Where each weapon's inventory icon comes from.
#   hand   = the icon in this pack is a drawing, used as it is
#   weapon = the icon is redrawn from that weapon's painted sprite
# A drawing is kept in hand/ either way, so switching back is free.
";

fn write_icon_modes(pack: &str, modes: &HashMap<String, IconMode>) -> Result<(), String> {
    let mut rows: Vec<String> = modes
        .iter()
        .map(|(k, m)| format!("{k} = {}", m.as_str()))
        .collect();
    rows.sort();
    let mut body = String::from(MODES_HEADER);
    for row in rows {
        body.push_str(&row);
        body.push('\n');
    }
    std::fs::write(modes_path(pack), body).map_err(|e| e.to_string())
}

/// Switch one weapon's icon between the drawing and the derived version,
/// stashing the drawing first so it can always be switched back to.
pub fn set_icon_mode(pack: &str, item_id: &str, mode: IconMode) -> Result<String, String> {
    let it = items()
        .iter()
        .find(|i| i.id == item_id && i.slot == SlotKind::Weapon)
        .ok_or_else(|| format!("no weapon called '{item_id}'"))?;
    let ov = load_pack(pack);
    let icon_path = pack_dir(pack).join(format!("item_{item_id}.png"));
    let hand_path = hand_icon_path(pack, item_id);

    // whatever drawing is in place goes to hand/ before anything overwrites it
    if !hand_path.exists() && icon_state(&ov, it) == "custom" {
        if let Some(dir) = hand_path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::copy(&icon_path, &hand_path).map_err(|e| e.to_string())?;
    }

    let msg = match mode {
        IconMode::Hand => {
            if !hand_path.exists() {
                return Err(format!("no hand-drawn icon saved for {item_id}"));
            }
            std::fs::copy(&hand_path, &icon_path).map_err(|e| e.to_string())?;
            format!("item_{item_id} is the hand-drawn icon again")
        }
        IconMode::Weapon => {
            let painted = weapon_sprite(&ov, &format!("weapon_{item_id}"), &it.art);
            let art = bake_item_icon_from(it, painted.as_ref());
            write_png(&art.img, &icon_path)?;
            match painted {
                Some(_) => format!("item_{item_id} now follows weapon_{item_id}"),
                None => format!("item_{item_id} follows weapon_{item_id} (not painted yet)"),
            }
        }
    };
    let mut modes = read_icon_modes(pack);
    modes.insert(item_id.to_string(), mode);
    write_icon_modes(pack, &modes)?;
    Ok(msg)
}

/// Re-apply a pack's recorded icon choices, so a re-bake does not quietly
/// throw away a drawing or a "follow the weapon" setting.
pub fn reapply_icon_modes(pack: &str) -> usize {
    let modes = read_icon_modes(pack);
    if modes.is_empty() {
        return 0;
    }
    let ov = load_pack(pack);
    let mut n = 0;
    for (id, mode) in &modes {
        let Some(it) = items()
            .iter()
            .find(|i| i.id == id.as_str() && i.slot == SlotKind::Weapon)
        else {
            continue;
        };
        let icon_path = pack_dir(pack).join(format!("item_{id}.png"));
        let ok = match mode {
            IconMode::Hand => {
                let hand = hand_icon_path(pack, id);
                hand.exists() && std::fs::copy(&hand, &icon_path).is_ok()
            }
            IconMode::Weapon => {
                let painted = weapon_sprite(&ov, &format!("weapon_{id}"), &it.art);
                let art = bake_item_icon_from(it, painted.as_ref());
                write_png(&art.img, &icon_path).is_ok()
            }
        };
        if ok {
            n += 1;
        }
    }
    n
}

/// Where a weapon's icon currently comes from. Told apart by pixels, since
/// that is all a pack holds: an icon that is exactly what the game bakes, or
/// exactly what its painted weapon derives to, is following the weapon —
/// anything else is somebody's own drawing and is left alone.
pub fn icon_state(ov: &Overrides, it: &Item) -> &'static str {
    let painted = weapon_sprite(ov, &format!("weapon_{}", it.id), &it.art);
    match ov.icon_modes.get(it.id) {
        Some(IconMode::Hand) => return "custom",
        Some(IconMode::Weapon) => {
            return if painted.is_some() {
                "derived"
            } else {
                "plain"
            }
        }
        None => {}
    }
    let icon = ov.images.get(&format!("item_{}", it.id));
    let is_pristine = match icon {
        None => true,
        Some(c) => c.px == bake_item_icon(it).img.px,
    };
    match (painted, is_pristine) {
        (None, true) => "plain",
        (None, false) => "custom",
        (Some(w), true) => {
            let _ = w;
            "derived"
        }
        (Some(w), false) => {
            let derived = bake_item_icon_from(it, Some(&w));
            if icon.map(|c| c.px == derived.img.px).unwrap_or(false) {
                "derived"
            } else {
                "custom"
            }
        }
    }
}

/// A one-line-per-weapon report the editor reads to label its icons.
pub fn icon_status_json(pack: &str) -> String {
    let ov = load_pack(pack);
    let rows: Vec<String> = items()
        .iter()
        .filter(|it| it.slot == SlotKind::Weapon)
        .map(|it| {
            let painted = weapon_sprite(ov_ref(&ov), &format!("weapon_{}", it.id), &it.art).is_some();
            format!(
                r#"{{"id":"{}","icon":"item_{}","weapon":"weapon_{}","weapon_painted":{},"state":"{}","mode":"{}","has_hand":{}}}"#,
                it.id,
                it.id,
                it.id,
                painted,
                icon_state(&ov, it),
                ov.icon_modes
                    .get(it.id)
                    .map(|m| m.as_str())
                    .unwrap_or("auto"),
                hand_icon_path(pack, it.id).exists()
            )
        })
        .collect();
    format!(
        "{{\"pack\":\"{}\",\"items\":[{}]}}",
        json_escape(pack),
        rows.join(",")
    )
}

fn ov_ref(ov: &Overrides) -> &Overrides {
    ov
}

/// The same, written into the pack, so the editor and the game agree on disk.
pub fn sync_weapon_icons(pack: &str) -> Result<usize, String> {
    let ov = load_pack(pack);
    let dir = pack_dir(pack);
    let mut n = 0;
    for it in items().iter() {
        if it.slot != SlotKind::Weapon {
            continue;
        }
        if let Some(art) = derived_icon(&ov, it) {
            write_png(&art.img, &dir.join(format!("item_{}.png", it.id)))?;
            n += 1;
        }
    }
    Ok(n)
}

/// The player's sheet is baked per gear combination, so it is named per gear
/// combination too — the starter kit keeps the short name.
pub fn player_slot_name(eq: &Equipment) -> String {
    if *eq == Equipment::starter() {
        "actor_player".to_string()
    } else {
        format!(
            "actor_player__{}__{}__{}",
            item(eq.helm).id,
            item(eq.body).id,
            item(eq.weapon).id
        )
    }
}

/// Every editable image in the game except the player sheets, which need the
/// loadout to name themselves and are handled alongside.
pub fn slots(s: &mut Sheets) -> Vec<Slot<'_>> {
    let mut v: Vec<Slot> = Vec::new();

    for (name, sh) in [
        ("actor_zombie", &mut s.zombie),
        ("actor_skeleton", &mut s.skeleton),
        ("actor_archer", &mut s.archer),
        ("actor_cultist", &mut s.cultist),
        ("actor_bloater", &mut s.bloater),
    ] {
        let meta = sheet_meta(sh);
        v.push(Slot {
            name: name.into(),
            category: "actors",
            meta,
            img: &mut sh.img,
        });
    }

    for (key, sh) in s.fx.iter_mut() {
        let slug = FX_SLUGS
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, s)| *s)
            .unwrap_or("unknown");
        let meta = sheet_meta(sh);
        v.push(Slot {
            name: format!("fx_{slug}"),
            category: "effects",
            meta,
            img: &mut sh.img,
        });
    }

    for (key, sh) in s.proj.iter_mut() {
        let slug = PROJ_SLUGS
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, s)| *s)
            .unwrap_or("unknown");
        let meta = sheet_meta(sh);
        v.push(Slot {
            name: format!("proj_{slug}"),
            category: "projectiles",
            meta,
            img: &mut sh.img,
        });
    }

    for (i, d) in s.decals_crack.iter_mut().enumerate() {
        let meta = SlotKindMeta::Static { ax: d.ax, ay: d.ay };
        v.push(Slot {
            name: format!("decal_crack_{i}"),
            category: "decals",
            meta,
            img: &mut d.img,
        });
    }
    {
        let meta = SlotKindMeta::Static {
            ax: s.decals_scorch.ax,
            ay: s.decals_scorch.ay,
        };
        v.push(Slot {
            name: "decal_scorch".into(),
            category: "decals",
            meta,
            img: &mut s.decals_scorch.img,
        });
    }
    for (i, d) in s.decals_blood.iter_mut().enumerate() {
        let meta = SlotKindMeta::Static { ax: d.ax, ay: d.ay };
        v.push(Slot {
            name: format!("decal_blood_{i}"),
            category: "decals",
            meta,
            img: &mut d.img,
        });
    }

    for (bi, set) in s.tiles.iter_mut().enumerate() {
        let slug = crate::atlas::biome(crate::atlas::BIOMES[bi]).short.to_lowercase();
        for (i, t) in set.iter_mut().enumerate() {
            v.push(Slot {
                name: format!("tile_{slug}_{i}"),
                category: "environment",
                meta: SlotKindMeta::Static { ax: 16.0, ay: 0.0 },
                img: t,
            });
        }
    }
    for (bi, set) in s.liquids.iter_mut().enumerate() {
        let slug = crate::atlas::biome(crate::atlas::BIOMES[bi]).short.to_lowercase();
        for (i, t) in set.iter_mut().enumerate() {
            v.push(Slot {
                name: format!("liquid_{slug}_{i}"),
                category: "environment",
                meta: SlotKindMeta::Static { ax: 16.0, ay: 0.0 },
                img: t,
            });
        }
    }
    for (bi, a) in s.walls.iter_mut().enumerate() {
        let slug = crate::atlas::biome(crate::atlas::BIOMES[bi]).short.to_lowercase();
        let (ax, ay) = (a.ax, a.ay);
        v.push(Slot {
            name: format!("wall_{slug}"),
            category: "environment",
            meta: SlotKindMeta::Static { ax, ay },
            img: &mut a.img,
        });
    }
    for (i, p) in s.props.iter_mut().enumerate() {
        let meta = SlotKindMeta::Static {
            ax: p.art.ax,
            ay: p.art.ay,
        };
        v.push(Slot {
            name: format!("prop_{}", prop_slug(PROP_KINDS[i])),
            category: "environment",
            meta,
            img: &mut p.art.img,
        });
    }

    for (id, c) in s.icons.iter_mut() {
        v.push(Slot {
            name: format!("icon_{id}"),
            category: "icons",
            meta: SlotKindMeta::Static { ax: 0.0, ay: 0.0 },
            img: c,
        });
    }

    for (i, sh) in s.gems.iter_mut().enumerate() {
        let meta = sheet_meta(sh);
        v.push(Slot {
            name: format!("gem_{}", crate::skills::gem_sprite_key(i)),
            category: "pickups",
            meta,
            img: &mut sh.img,
        });
    }
    {
        let meta = SlotKindMeta::Static {
            ax: s.orb_hp.ax,
            ay: s.orb_hp.ay,
        };
        v.push(Slot {
            name: "orb_hp".into(),
            category: "pickups",
            meta,
            img: &mut s.orb_hp.img,
        });
    }
    {
        let meta = SlotKindMeta::Static {
            ax: s.orb_mp.ax,
            ay: s.orb_mp.ay,
        };
        v.push(Slot {
            name: "orb_mp".into(),
            category: "pickups",
            meta,
            img: &mut s.orb_mp.img,
        });
    }

    for (i, a) in s.item_icons.iter_mut().enumerate() {
        let meta = SlotKindMeta::Static { ax: a.ax, ay: a.ay };
        v.push(Slot {
            name: format!("item_{}", crate::items::items()[i].id),
            category: "items",
            meta,
            img: &mut a.img,
        });
    }

    v
}

// ---------------------------------------------------------------------------
// PNG i/o
// ---------------------------------------------------------------------------

pub fn write_png(c: &Canvas, path: &Path) -> Result<(), String> {
    let buf: image::RgbaImage = image::ImageBuffer::from_raw(c.w as u32, c.h as u32, c.px.clone())
        .ok_or_else(|| "bad image buffer".to_string())?;
    buf.save(path).map_err(|e| e.to_string())
}

pub fn read_png(path: &Path) -> Result<Canvas, String> {
    let img = image::open(path).map_err(|e| e.to_string())?.to_rgba8();
    let mut c = Canvas::new(img.width() as i32, img.height() as i32);
    c.px.copy_from_slice(img.as_raw());
    Ok(c)
}

// ---------------------------------------------------------------------------
// packs
// ---------------------------------------------------------------------------

pub fn pack_dir(pack: &str) -> PathBuf {
    Path::new(SPRITE_ROOT).join(pack)
}

fn active_marker() -> PathBuf {
    Path::new(SPRITE_ROOT).join("active")
}

/// The pack the game loads when no `--pack` is given: whatever
/// assets/sprites/active names, and otherwise `base` if it has been exported —
/// so art edited straight into the exported pack shows up without having to
/// know that the marker file exists.
pub fn active_pack() -> Option<String> {
    if let Ok(name) = std::fs::read_to_string(active_marker()) {
        let name = name.trim().to_string();
        if !name.is_empty() && pack_dir(&name).is_dir() {
            return Some(name);
        }
    }
    pack_dir(BASE_PACK).is_dir().then(|| BASE_PACK.to_string())
}

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn num(v: f32) -> String {
    if v == v.trunc() {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ExportMode {
    /// Re-bake the whole pack, overwriting whatever is in it.
    Everything,
    /// Only write sprites the pack does not have yet — used to add a player
    /// sheet for a gear loadout without touching art that has been painted.
    OnlyMissing,
}

/// Bake everything and write it out as an editable pack. The manifest is always
/// rewritten: it is metadata straight from the bakers, so it stays true even
/// when the pixels in the pack have been edited.
pub fn export_pack(
    sheets: &mut Sheets,
    pack: &str,
    loadouts: &[Equipment],
    mode: ExportMode,
) -> Result<usize, String> {
    let dir = pack_dir(pack);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let mut entries: Vec<String> = Vec::new();
    let mut count = 0usize;
    let write_if = |img: &Canvas, path: PathBuf| -> Result<bool, String> {
        if mode == ExportMode::OnlyMissing && path.exists() {
            return Ok(false);
        }
        write_png(img, &path)?;
        Ok(true)
    };

    // the player sheets first, so they head the actor list in the editor
    for eq in loadouts {
        sheets.ensure_player_sheet(eq);
        let name = player_slot_name(eq);
        let sh = sheets.player(eq);
        if write_if(&sh.img, dir.join(format!("{name}.png")))? {
            count += 1;
        }
        entries.push(entry_json(
            &name,
            "actors",
            sh.img.w,
            sh.img.h,
            &sheet_meta(sh),
            Some(eq),
        ));
    }

    for (name, art) in weapon_sprites() {
        let img = bake_weapon_sprite(&art);
        if write_if(&img, dir.join(format!("{name}.png")))? {
            count += 1;
        }
        entries.push(entry_json(
            &name,
            "weapons",
            img.w,
            img.h,
            &SlotKindMeta::Static {
                ax: WPN_GRIP_X,
                ay: WPN_GRIP_Y,
            },
            None,
        ));
    }

    // stable order, so the editor's list does not shuffle between exports
    let mut rest = slots(sheets);
    rest.sort_by(|a, b| {
        cat_rank(a.category)
            .cmp(&cat_rank(b.category))
            .then_with(|| a.name.cmp(&b.name))
    });
    for slot in rest {
        if write_if(slot.img, dir.join(format!("{}.png", slot.name)))? {
            count += 1;
        }
        entries.push(entry_json(
            &slot.name,
            slot.category,
            slot.img.w,
            slot.img.h,
            &slot.meta,
            None,
        ));
    }

    let manifest = format!(
        "{{\n  \"version\": 2,\n  \"pack\": \"{}\",\n  \"entries\": [\n    {}\n  ]\n}}\n",
        json_escape(pack),
        entries.join(",\n    ")
    );
    std::fs::write(dir.join("manifest.json"), manifest).map_err(|e| e.to_string())?;
    // a re-bake must not undo the pack's icon choices
    reapply_icon_modes(pack);
    Ok(count)
}

/// The order categories appear in, in the editor's sprite list.
fn cat_rank(c: &str) -> usize {
    [
        "actors",
        "weapons",
        "effects",
        "projectiles",
        "decals",
        "environment",
        "icons",
        "pickups",
        "items",
    ]
    .iter()
    .position(|x| *x == c)
    .unwrap_or(99)
}

fn entry_json(
    name: &str,
    category: &str,
    w: i32,
    h: i32,
    meta: &SlotKindMeta,
    eq: Option<&Equipment>,
) -> String {
    let mut s = format!(
        r#"{{"name":"{}","category":"{}","w":{},"h":{}"#,
        json_escape(name),
        category,
        w,
        h
    );
    match meta {
        SlotKindMeta::Sheet {
            fw,
            fh,
            ax,
            ay,
            dirs,
            anims,
        } => {
            let anims = anims
                .iter()
                .map(|(id, a)| {
                    format!(
                        r#"{{"id":"{}","row":{},"frames":{},"fps":{},"looping":{}}}"#,
                        id,
                        a.row,
                        a.frames,
                        num(a.fps),
                        a.looping
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            s.push_str(&format!(
                r#","kind":"sheet","fw":{},"fh":{},"ax":{},"ay":{},"dirs":{},"anims":[{}]"#,
                fw,
                fh,
                num(*ax),
                num(*ay),
                dirs,
                anims
            ));
        }
        SlotKindMeta::Static { ax, ay } => {
            s.push_str(&format!(
                r#","kind":"static","ax":{},"ay":{}"#,
                num(*ax),
                num(*ay)
            ));
        }
    }
    if let Some(eq) = eq {
        s.push_str(&format!(
            r#","loadout":{{"helm":"{}","body":"{}","weapon":"{}"}}"#,
            item(eq.helm).id,
            item(eq.body).id,
            item(eq.weapon).id
        ));
    }
    s.push('}');
    s
}

/// Every PNG in a pack, keyed by asset name.
#[derive(Default)]
pub struct Overrides {
    pub images: HashMap<String, Canvas>,
    /// per-weapon choice of icon, read from the pack's icon-modes.txt
    pub icon_modes: HashMap<String, IconMode>,
}

pub fn load_pack(pack: &str) -> Overrides {
    let dir = pack_dir(pack);
    let mut images = HashMap::new();
    let Ok(rd) = std::fs::read_dir(&dir) else {
        eprintln!("sprite pack '{pack}' not found in {SPRITE_ROOT}/ — using baked art");
        return Overrides::default();
    };
    for e in rd.flatten() {
        let path = e.path();
        if path.extension().and_then(|s| s.to_str()) != Some("png") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        match read_png(&path) {
            Ok(c) => {
                images.insert(stem.to_string(), c);
            }
            Err(e) => eprintln!("sprite pack '{pack}': {}: {e}", path.display()),
        }
    }
    Overrides {
        images,
        icon_modes: read_icon_modes(pack),
    }
}

/// Swap edited art in over the baked art. Sizes must match — an image of the
/// wrong size is skipped with a warning rather than corrupting the atlas maths.
pub fn apply_overrides(sheets: &mut Sheets, ov: &Overrides) -> usize {
    let mut n = 0;
    for slot in slots(sheets) {
        let Some(src) = ov.images.get(&slot.name) else {
            continue;
        };
        if !replace(slot.img, src, &slot.name) {
            continue;
        }
        n += 1;
    }
    n
}

pub fn replace(dst: &mut Canvas, src: &Canvas, name: &str) -> bool {
    if src.w != dst.w || src.h != dst.h {
        eprintln!(
            "sprite override '{name}': {}x{} does not match the baked {}x{}, skipped",
            src.w, src.h, dst.w, dst.h
        );
        return false;
    }
    dst.px.copy_from_slice(&src.px);
    true
}

/// Parse `--loadout helm_iron,body_plate,axe_reaver`.
pub fn parse_loadout(spec: &str) -> Option<Equipment> {
    let mut eq = Equipment::starter();
    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let id: ItemId = crate::items::items().iter().position(|it| it.id == part)?;
        eq.set(item(id).slot, id);
    }
    Some(eq)
}

/// Every loadout that has art in a pack, so a re-export can refresh them all.
pub fn loadouts_in_pack(pack: &str) -> Vec<Equipment> {
    let mut out = vec![Equipment::starter()];
    let Ok(rd) = std::fs::read_dir(pack_dir(pack)) else {
        return out;
    };
    for e in rd.flatten() {
        let path = e.path();
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(rest) = stem.strip_prefix("actor_player__") else {
            continue;
        };
        let parts: Vec<&str> = rest.split("__").collect();
        if parts.len() != 3 {
            continue;
        }
        if let Some(eq) = parse_loadout(&parts.join(",")) {
            if !out.contains(&eq) {
                out.push(eq);
            }
        }
    }
    out
}

/// Re-bake the cached player sheets so a freshly loaded pack applies to them,
/// and report whether the pack carried art for this loadout.
pub fn refresh_player_sheets(sheets: &mut Sheets, eq: &Equipment) -> usize {
    let keys: Vec<_> = sheets.player_sheets.keys().copied().collect();
    for k in keys {
        sheets.player_sheets.remove(&k);
    }
    sheets.ensure_player_sheet(eq);
    usize::from(sheets.overrides.images.contains_key(&player_slot_name(eq)))
}

// ---------------------------------------------------------------------------
// palette carry-over
//
// An item's icon is baked from the same handful of colours the character sheet
// draws that piece of gear with, so a recoloured icon tells us what the wearer
// should be recoloured to. The shape someone paints into a 16x16 icon cannot
// carry — the gear on the character is drawn by geometry, frame by frame — but
// the palette can, and that is most of what a re-skin is.
// ---------------------------------------------------------------------------

/// The colours an item's icon is drawn with, paired with where they live.
fn art_colors(it: &Item) -> Vec<Rgba> {
    let mut v = Vec::new();
    match it.slot {
        SlotKind::Weapon => {
            v.extend([it.art.steel, it.art.edge, it.art.wood, it.art.trim]);
            if let Some(g) = it.art.glow {
                v.push(g);
            }
        }
        SlotKind::Helm | SlotKind::Body => {
            for c in [
                it.pal.cloth,
                it.pal.cloth_d,
                it.pal.sleeve,
                it.pal.belt,
                it.pal.trim,
                it.pal.hood,
                it.pal.hood_d,
                it.pal.eyes,
            ]
            .into_iter()
            .flatten()
            {
                v.push(c);
            }
        }
    }
    v.dedup();
    v
}

/// Work out what each of an item's colours was repainted to, by looking at the
/// pixels the freshly baked icon drew in that colour. A colour only counts as
/// remapped when most of its pixels agree, so touching up a few pixels does not
/// drag the whole piece of gear with it.
pub fn icon_palette_shift(it: &Item, edited: &Canvas) -> Vec<(Rgba, Rgba)> {
    let pristine = bake_item_icon(it);
    if pristine.img.w != edited.w || pristine.img.h != edited.h {
        return Vec::new();
    }
    let mut out = Vec::new();
    for src in art_colors(it) {
        let mut votes: HashMap<[u8; 3], usize> = HashMap::new();
        let mut total = 0usize;
        for i in (0..pristine.img.px.len()).step_by(4) {
            let p = &pristine.img.px[i..i + 4];
            if p[3] == 0 || p[0] != src[0] || p[1] != src[1] || p[2] != src[2] {
                continue;
            }
            total += 1;
            let e = &edited.px[i..i + 4];
            if e[3] > 0 {
                *votes.entry([e[0], e[1], e[2]]).or_default() += 1;
            }
        }
        if total == 0 {
            continue;
        }
        if let Some((col, n)) = votes.into_iter().max_by_key(|(_, n)| *n) {
            let changed = col != [src[0], src[1], src[2]];
            if changed && n * 2 >= total {
                out.push((src, [col[0], col[1], col[2], 255]));
            }
        }
    }
    out
}

fn mapped(c: Rgba, map: &[(Rgba, Rgba)]) -> Rgba {
    for (from, to) in map {
        if from[0] == c[0] && from[1] == c[1] && from[2] == c[2] {
            return [to[0], to[1], to[2], c[3]];
        }
    }
    c
}

/// Fold every worn piece's repainted icon into the definition the character
/// sheet is about to be baked from. Each piece only recolours its own part of
/// the actor, so a re-tinted axe cannot bleed into the armour.
pub fn apply_icon_palettes(def: &mut ActorDef, eq: &Equipment, ov: &Overrides) {
    for slot in [SlotKind::Helm, SlotKind::Body, SlotKind::Weapon] {
        let it = item(eq.get(slot));
        let Some(edited) = ov.images.get(&format!("item_{}", it.id)) else {
            continue;
        };
        let map = icon_palette_shift(it, edited);
        if map.is_empty() {
            continue;
        }
        match slot {
            SlotKind::Weapon => {
                if let Some(w) = def.wpn.as_mut() {
                    w.steel = mapped(w.steel, &map);
                    w.edge = mapped(w.edge, &map);
                    w.wood = mapped(w.wood, &map);
                    w.trim = mapped(w.trim, &map);
                    w.glow = w.glow.map(|g| mapped(g, &map));
                }
            }
            SlotKind::Helm => {
                def.pal.hood = mapped(def.pal.hood, &map);
                def.pal.hood_d = mapped(def.pal.hood_d, &map);
                def.pal.eyes = mapped(def.pal.eyes, &map);
                if it.pal.trim.is_some() {
                    def.pal.trim = mapped(def.pal.trim, &map);
                }
            }
            SlotKind::Body => {
                def.pal.cloth = mapped(def.pal.cloth, &map);
                def.pal.cloth_d = mapped(def.pal.cloth_d, &map);
                def.pal.sleeve = mapped(def.pal.sleeve, &map);
                def.pal.belt = def.pal.belt.map(|b| mapped(b, &map));
                if it.pal.trim.is_some() {
                    def.pal.trim = mapped(def.pal.trim, &map);
                }
            }
        }
    }
}

/// A player sheet just came out of the baker — if the active pack has art for
/// this loadout, swap it in.
pub fn apply_player_override(sheet: &mut Sheet, eq: &Equipment, ov: &Overrides) {
    let name = player_slot_name(eq);
    if let Some(src) = ov.images.get(&name) {
        replace(&mut sheet.img, src, &name);
    }
}

/// Used by `--export-sprites` to report what it wrote.
pub fn describe_pack(pack: &str, count: usize) -> String {
    format!(
        "exported {count} sprites to {}/ (manifest.json alongside)",
        pack_dir(pack).display()
    )
}

/// `--add-loadout` — bake the player sheet for one gear combination into a pack
/// without disturbing anything already painted there. `force` re-bakes a sheet
/// that is already present, which is how a sheet picks up a palette that was
/// repainted after it was baked.
pub fn add_loadout(
    sheets: &mut Sheets,
    pack: &str,
    eq: &Equipment,
    force: bool,
) -> Result<String, String> {
    let name = player_slot_name(eq);
    let path = pack_dir(pack).join(format!("{name}.png"));
    let existed = path.exists();
    if existed && force {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        // and drop the copy already loaded into memory, or the sheet we are
        // about to bake would be overwritten by the stale one on its way out
        sheets.overrides.images.remove(&name);
    }
    let mut loadouts = loadouts_in_pack(pack);
    if !loadouts.contains(eq) {
        loadouts.push(*eq);
    }
    export_pack(sheets, pack, &loadouts, ExportMode::OnlyMissing)?;
    Ok(match (existed, force) {
        (true, true) => format!("re-baked {name} in {pack}"),
        (true, false) => format!("{name} was already in {pack}; left it alone"),
        _ => format!("added {name} to {pack}"),
    })
}

/// Names of the animations a sheet carries, for the manifest.
impl AnimId {
    pub fn name(self) -> &'static str {
        match self {
            AnimId::Idle => "idle",
            AnimId::Run => "run",
            AnimId::RunBack => "run_back",
            AnimId::RunSideL => "run_side_l",
            AnimId::RunSideR => "run_side_r",
            AnimId::Melee => "melee",
            AnimId::Cast => "cast",
            AnimId::Slam => "slam",
            AnimId::Leap => "leap",
            AnimId::Dash => "dash",
            AnimId::Reload => "reload",
            AnimId::Attack => "attack",
            AnimId::A => "a",
        }
    }
}
