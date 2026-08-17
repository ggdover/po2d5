// ---------------------------------------------------------------------------
// player_art.rs — the exile's sprites, rendered rather than drawn.
//
// Every other actor in the game is baked out of code at boot. The player is not
// any more: their sheet comes from the Great Sword Pack, a 3D character posed
// through fifty-one motion-captured clips, shot on an isometric camera that
// matches the game's own 2:1 projection, and quantised down to a grouped
// palette. See tools/spritegen/ for the rig that produces it.
//
// The sheet ships as one PNG compiled into the binary, so the game is still a
// single file with no assets to lose. What the palette grouping buys is gear:
// the sheet is stored as palette *indices*, so putting on crusader plate
// retints the cloth ramp, a great helm retints the hood, and a vaal blade
// retints the steel and its trim — without re-rendering anything.
// ---------------------------------------------------------------------------

use crate::canvas::Canvas;
use crate::items::{item, Equipment, Item};
use crate::player_palette::*;
use crate::sprites::{Anim, AnimId, Sheet, OUTLINE_COL};
use crate::util::*;
use std::sync::OnceLock;

/// the rendered sheet, compiled in
static SHEET_PNG: &[u8] = include_bytes!("../assets/player/player.png");

pub const FW: i32 = 96;
pub const FH: i32 = 80;
pub const AX: f32 = 48.0;
pub const AY: f32 = 66.0;
pub const DIRS: usize = 8;

/// The animation table, matching what tools/spritegen/anims.py rendered.
/// Frame counts are per animation rather than uniform: a locomotion cycle needs
/// enough frames that the feet do not stutter, an attack needs enough that the
/// swing reads, an idle needs very few.
pub const ANIMS: [(AnimId, usize, f32, bool); 11] = [
    (AnimId::Idle, 8, 8.0, true),
    (AnimId::Run, 10, 16.0, true),
    (AnimId::RunBack, 10, 14.0, true),
    (AnimId::RunSideL, 10, 15.0, true),
    (AnimId::RunSideR, 10, 15.0, true),
    (AnimId::Melee, 9, 20.0, false),
    (AnimId::Cast, 8, 14.0, false),
    (AnimId::Slam, 9, 16.0, false),
    (AnimId::Leap, 8, 16.0, false),
    (AnimId::Dash, 6, 22.0, false),
    (AnimId::Reload, 7, 12.0, false),
];

/// The sheet as it came out of the renderer: one palette index per pixel, and
/// the alpha beside it. Keeping indices rather than colours is the whole trick
/// — recolouring for a gear change is then a single pass through a 22-entry
/// lookup instead of a re-render.
struct Rendered {
    w: usize,
    h: usize,
    idx: Vec<u8>,
    alpha: Vec<u8>,
}

static RENDERED: OnceLock<Option<Rendered>> = OnceLock::new();

fn rendered() -> Option<&'static Rendered> {
    RENDERED
        .get_or_init(|| {
            let img = image::load_from_memory_with_format(SHEET_PNG, image::ImageFormat::Png)
                .ok()?
                .to_rgba8();
            let (w, h) = (img.width() as usize, img.height() as usize);
            let mut idx = vec![0u8; w * h];
            let mut alpha = vec![0u8; w * h];
            for (i, p) in img.pixels().enumerate() {
                alpha[i] = p[3];
                if p[3] < 8 {
                    continue;
                }
                // the render quantised to PALETTE exactly, so this is a lookup
                // rather than a match; the nearest-colour fallback only earns
                // its keep if the PNG ever goes through a lossy tool
                let mut best = 0usize;
                let mut bestd = i32::MAX;
                for (k, c) in PALETTE.iter().enumerate() {
                    let d = (p[0] as i32 - c[0] as i32).pow(2)
                        + (p[1] as i32 - c[1] as i32).pow(2)
                        + (p[2] as i32 - c[2] as i32).pow(2);
                    if d < bestd {
                        bestd = d;
                        best = k;
                        if d == 0 {
                            break;
                        }
                    }
                }
                idx[i] = best as u8;
            }
            Some(Rendered { w, h, idx, alpha })
        })
        .as_ref()
}

/// A ramp of `count` shades around `base`, dark to light — what one palette
/// group becomes once a piece of gear has had its say.
fn ramp(base: Rgba, count: usize, out: &mut [Rgba]) {
    for (i, slot) in out.iter_mut().enumerate().take(count) {
        let t = if count > 1 {
            i as f64 / (count - 1) as f64
        } else {
            0.5
        };
        // curved rather than linear: the shades stay close through the body and
        // then jump, so the top of the ramp reads as the rim light the rig puts
        // on the silhouette instead of being just another mid tone
        *slot = shade(base, 0.66 + 1.30 * t.powf(1.5));
    }
}

/// The 22 colours this loadout is drawn in.
fn palette_for(eq: &Equipment) -> [Rgba; PAL_LEN] {
    let helm = item(eq.helm);
    let body = item(eq.body);
    let weapon: &Item = item(eq.weapon);
    let mut p = PALETTE;

    let cloth = body.pal.cloth.unwrap_or(hex("#39405e"));
    let hood = helm.pal.hood.unwrap_or(hex("#2c3050"));
    let leather = body.pal.belt.unwrap_or(hex("#241f2e"));
    ramp(cloth, CLOTH.1, &mut p[CLOTH.0..CLOTH.0 + CLOTH.1]);
    ramp(hood, HOOD.1, &mut p[HOOD.0..HOOD.0 + HOOD.1]);
    ramp(leather, LEATHER.1, &mut p[LEATHER.0..LEATHER.0 + LEATHER.1]);
    // the sword in the exile's hands is the one they are actually carrying
    ramp(weapon.art.steel, STEEL.1, &mut p[STEEL.0..STEEL.0 + STEEL.1]);
    ramp(weapon.art.trim, GOLD.1, &mut p[GOLD.0..GOLD.0 + GOLD.1]);
    ramp(weapon.art.wood, GRIP.1, &mut p[GRIP.0..GRIP.0 + GRIP.1]);
    // a glowing weapon puts its light on the edge of the blade
    if let Some(glow) = weapon.art.glow {
        p[STEEL.0 + STEEL.1 - 1] = shade(glow, 1.25);
    }
    p[OUTLINE.0] = OUTLINE_COL;
    p
}

/// The exile's sheet, in the colours of what they are wearing.
pub fn player_sheet(eq: &Equipment) -> Option<Sheet> {
    let r = rendered()?;
    let pal = palette_for(eq);
    let mut img = Canvas::new(r.w as i32, r.h as i32);
    for i in 0..r.w * r.h {
        let a = r.alpha[i];
        if a < 8 {
            continue;
        }
        let c = pal[r.idx[i] as usize];
        let o = i * 4;
        img.px[o] = c[0];
        img.px[o + 1] = c[1];
        img.px[o + 2] = c[2];
        img.px[o + 3] = a;
    }
    let mut anims = Vec::new();
    let mut row = 0usize;
    for (id, frames, fps, looping) in ANIMS {
        anims.push((
            id,
            Anim {
                row,
                frames,
                fps,
                looping,
            },
        ));
        row += DIRS;
    }
    Some(Sheet {
        img,
        fw: FW,
        fh: FH,
        ax: AX,
        ay: AY,
        dirs: DIRS,
        anims,
    })
}
