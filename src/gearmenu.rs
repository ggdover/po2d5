// ---------------------------------------------------------------------------
// gearmenu.rs — debug/test menu (press G). Lists every modular component in the
// game — helms, body armour, weapons — and drops the one you click at the
// player's feet, then closes. The world is frozen while it is open so you can
// browse without being eaten.
// ---------------------------------------------------------------------------

use crate::canvas::Canvas;
use crate::entities::drop_item;
use crate::items::*;
use crate::sfx::SfxId;
use crate::sprites::Sheets;
use crate::state::Game;
use crate::util::*;
use crate::world::blocked;

const GM_COL_X: [f32; 3] = [10.0, 164.0, 318.0];
const GM_COL_W: f32 = 148.0;
const GM_TOP: f32 = 42.0;
const GM_ROW_H: f32 = 16.0;
const GM_HEAD_H: f32 = 12.0;

pub struct Cell {
    pub item: ItemId,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub struct Head {
    pub col: usize,
    pub y: f32,
    pub t: &'static str,
}

#[derive(Default)]
pub struct GearMenu {
    pub open: bool,
    pub hover: i32,
    pub cells: Vec<Cell>,
    pub heads: Vec<Head>,
}

impl GearMenu {
    /// one flat cell list, laid out once — the item set never changes at runtime
    pub fn layout(&mut self) {
        if !self.cells.is_empty() {
            return;
        }
        let by_slot = |slot: SlotKind| -> Vec<ItemId> {
            items()
                .iter()
                .enumerate()
                .filter(|(_, it)| it.slot == slot)
                .map(|(i, _)| i)
                .collect()
        };
        let helms = by_slot(SlotKind::Helm);
        let bodies = by_slot(SlotKind::Body);
        let weapons = by_slot(SlotKind::Weapon);

        let mut cells = Vec::new();
        let mut heads = Vec::new();
        let mut column = |col: usize, mut y: f32, title: &'static str, list: &[ItemId]| -> f32 {
            if !title.is_empty() {
                heads.push(Head { col, y, t: title });
                y += GM_HEAD_H;
            }
            for it in list {
                cells.push(Cell {
                    item: *it,
                    x: GM_COL_X[col],
                    y,
                    w: GM_COL_W,
                    h: GM_ROW_H,
                });
                y += GM_ROW_H;
            }
            y
        };
        let y0 = column(0, GM_TOP, "HELMETS", &helms);
        column(0, y0 + 6.0, "BODY ARMOUR", &bodies);
        let half = weapons.len().div_ceil(2);
        column(1, GM_TOP, "WEAPONS", &weapons[..half]);
        column(2, GM_TOP, " ", &weapons[half..]);
        self.cells = cells;
        self.heads = heads;
    }

    pub fn cell_at(&self, mx: f32, my: f32) -> i32 {
        for (i, c) in self.cells.iter().enumerate() {
            if mx >= c.x && mx < c.x + c.w && my >= c.y && my < c.y + c.h {
                return i as i32;
            }
        }
        -1
    }
}

pub fn toggle(menu: &mut GearMenu, game: &Game) {
    if game.state != crate::state::GameState::Play {
        return;
    }
    menu.open = !menu.open;
    if menu.open {
        menu.layout();
    }
}

/// drop it just in front of the player so it is visible and one step away
pub fn drop_at_feet(game: &mut Game, id: ItemId) {
    let p = &game.player;
    let mut x = p.x + p.aim.cos() * 1.2;
    let mut y = p.y + p.aim.sin() * 1.2;
    if blocked(&game.world, x, y, 0.3) {
        x = p.x;
        y = p.y;
    }
    let di = drop_item(game, x, y, id);
    game.drops[di].grace = 0.3;
    game.sfx(SfxId::Pickup);
    let it = item(id);
    game.msg(format!("DROPPED: {}", it.name), TIER_COL[it.tier]);
}

pub fn click(menu: &mut GearMenu, game: &mut Game, mx: f32, my: f32) {
    let i = menu.cell_at(mx, my);
    if i < 0 {
        return;
    }
    let id = menu.cells[i as usize].item;
    drop_at_feet(game, id);
    menu.open = false;
}

/// terse one-liner so a click is an informed one
fn stats_line(it: &Item) -> String {
    let mut parts: Vec<String> = Vec::new();
    if it.slot == SlotKind::Weapon {
        parts.push(it.class().name().to_string());
        parts.push(format!("{} DMG", it.dmg as i32));
        if it.ammo > 0 {
            parts.push(format!("{} AMMO", it.ammo));
        }
    }
    let m = &it.mods;
    if m.life != 0.0 {
        parts.push(format!("+{} LIFE", m.life as i32));
    }
    if m.mana != 0.0 {
        parts.push(format!("+{} MANA", m.mana as i32));
    }
    if m.dmg != 1.0 {
        parts.push(format!("DMG X{}", num(m.dmg)));
    }
    if m.spell != 1.0 {
        parts.push(format!("SPELL X{}", num(m.spell)));
    }
    if m.speed != 1.0 {
        parts.push(format!("SPEED X{}", num(m.speed)));
    }
    parts.join("  -  ")
}

/// print a multiplier the way JS does: no trailing zeroes
fn num(v: f32) -> String {
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    s
}

pub fn draw(g: &mut Canvas, menu: &mut GearMenu, game: &Game, sheets: &Sheets, mx: f32, my: f32) {
    if !menu.open {
        return;
    }
    menu.layout();
    menu.hover = menu.cell_at(mx, my);

    g.fill_rect(0.0, 0.0, VIEW_WF, VIEW_HF, rgba(5, 4, 9, 0.93));
    g.stroke_rect(4.5, 4.5, VIEW_WF - 9.0, VIEW_HF - 9.0, 1.0, hex("#3a3446"));

    g.text_s(
        "GEAR TEST MENU",
        VIEW_WF / 2.0,
        10.0,
        hex("#ffd24a"),
        2.0,
        Align::Center,
    );
    g.text_s(
        "CLICK AN ITEM TO DROP IT - G OR ESC TO CLOSE",
        VIEW_WF / 2.0,
        26.0,
        hex("#8a806c"),
        1.0,
        Align::Center,
    );

    if menu.hover >= 0 {
        let it = item(menu.cells[menu.hover as usize].item);
        g.text_s(
            &stats_line(it),
            VIEW_WF / 2.0,
            34.0,
            hex("#9a8f7a"),
            1.0,
            Align::Center,
        );
    }

    for h in &menu.heads {
        g.text_s(h.t, GM_COL_X[h.col], h.y, hex("#c8a05a"), 1.0, Align::Left);
        g.fill_rect(GM_COL_X[h.col], h.y + 7.0, GM_COL_W, 1.0, hex("#3a3446"));
    }

    for (i, c) in menu.cells.iter().enumerate() {
        let it = item(c.item);
        let equipped = game.player.eq.get(it.slot) == c.item;
        let hot = i as i32 == menu.hover;

        if hot {
            g.fill_rect(c.x, c.y, c.w, c.h, rgba(200, 160, 90, 0.18));
            g.stroke_rect(
                c.x + 0.5,
                c.y + 0.5,
                c.w - 1.0,
                c.h - 1.0,
                1.0,
                hex("#c8a05a"),
            );
        }

        // icon well
        g.fill_rect(c.x + 1.0, c.y + 1.0, 14.0, 14.0, hex("#0c0a14"));
        let ic = &sheets.item_icons[c.item];
        g.blit(&ic.img, c.x as i32, c.y as i32);
        if equipped {
            g.stroke_rect(c.x + 0.5, c.y + 0.5, 14.0, 14.0, 1.0, hex("#ffd24a"));
        }

        g.text_s(
            it.name,
            c.x + 19.0,
            c.y + 5.0,
            if hot {
                hex("#f0e8d8")
            } else {
                TIER_COL[it.tier]
            },
            1.0,
            Align::Left,
        );
    }
}
