// ---------------------------------------------------------------------------
// gearmenu.rs — the library (press G). Every modular component in the game on
// one screen, in three tabs: the gear, the active skill gems and the aura
// gems. Hover anything to read what it actually does; click it to drop one at
// your feet. The world is frozen while it is open.
// ---------------------------------------------------------------------------

use crate::canvas::Canvas;
use crate::entities::drop_item;
use crate::inventory::{aura_card, gem_card, item_card};
use crate::items::*;
use crate::sfx::SfxId;
use crate::skills::*;
use crate::sprites::Sheets;
use crate::state::{Drop, DropKind, Game};
use crate::util::*;
use crate::world::blocked;

#[derive(Clone, Copy, PartialEq)]
pub enum Entry {
    Item(ItemId),
    Gem(GemId),
    Aura(AuraId),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Gear,
    Skills,
    Auras,
}

const TABS: [(Tab, &str); 3] = [
    (Tab::Gear, "GEAR"),
    (Tab::Skills, "SKILL GEMS"),
    (Tab::Auras, "AURA GEMS"),
];

pub struct Cell {
    pub what: Entry,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub struct Head {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub t: &'static str,
}

pub struct GearMenu {
    pub open: bool,
    pub tab: Tab,
    pub hover: i32,
    pub cells: Vec<Cell>,
    pub heads: Vec<Head>,
    laid: Option<Tab>,
}

impl Default for GearMenu {
    fn default() -> Self {
        GearMenu {
            open: false,
            tab: Tab::Gear,
            hover: -1,
            cells: Vec::new(),
            heads: Vec::new(),
            laid: None,
        }
    }
}

const TOP: f32 = 48.0;
const ROW_H: f32 = 13.0;
const HEAD_H: f32 = 11.0;

impl GearMenu {
    /// One flat cell list per tab, laid out on demand — the sets never change
    /// at runtime, so this only runs when the tab does.
    pub fn layout(&mut self) {
        if self.laid == Some(self.tab) {
            return;
        }
        self.laid = Some(self.tab);
        let mut cells = Vec::new();
        let mut heads = Vec::new();

        match self.tab {
            Tab::Gear => {
                let cols = [10.0f32, 164.0, 318.0];
                let cw = 148.0;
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
                let mut column =
                    |x: f32, mut y: f32, title: &'static str, list: &[ItemId]| -> f32 {
                        if !title.is_empty() {
                            heads.push(Head { x, y, w: cw, t: title });
                            y += HEAD_H;
                        }
                        for it in list {
                            cells.push(Cell {
                                what: Entry::Item(*it),
                                x,
                                y,
                                w: cw,
                                h: 15.0,
                            });
                            y += 15.0;
                        }
                        y
                    };
                let y0 = column(cols[0], TOP, "HELMETS", &helms);
                column(cols[0], y0 + 6.0, "BODY ARMOUR", &bodies);
                let half = weapons.len().div_ceil(2);
                column(cols[1], TOP, "WEAPONS", &weapons[..half]);
                column(cols[2], TOP, " ", &weapons[half..]);
            }
            Tab::Skills => {
                let list: Vec<GemId> = GEM_ORDER.to_vec();
                let cols = [10.0f32, 164.0, 318.0];
                let cw = 148.0;
                let per = list.len().div_ceil(3);
                for (ci, chunk) in list.chunks(per).enumerate().take(3) {
                    let x = cols[ci];
                    if ci == 0 {
                        heads.push(Head {
                            x,
                            y: TOP - HEAD_H,
                            w: cw,
                            t: "ACTIVE SKILL GEMS",
                        });
                    }
                    for (ri, id) in chunk.iter().enumerate() {
                        cells.push(Cell {
                            what: Entry::Gem(*id),
                            x,
                            y: TOP + ri as f32 * ROW_H,
                            w: cw,
                            h: ROW_H,
                        });
                    }
                }
            }
            Tab::Auras => {
                let cols = [10.0f32, 164.0, 318.0];
                let cw = 148.0;
                let list = AURA_ORDER;
                let per = list.len().div_ceil(2);
                for (ci, chunk) in list.chunks(per).enumerate().take(2) {
                    let x = cols[ci];
                    if ci == 0 {
                        heads.push(Head {
                            x,
                            y: TOP - HEAD_H,
                            w: cw,
                            t: "PASSIVE AURA GEMS",
                        });
                    }
                    for (ri, id) in chunk.iter().enumerate() {
                        cells.push(Cell {
                            what: Entry::Aura(*id),
                            x,
                            y: TOP + ri as f32 * ROW_H,
                            w: cw,
                            h: ROW_H,
                        });
                    }
                }
            }
        }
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

    fn tab_at(&self, mx: f32, my: f32) -> Option<Tab> {
        if my < 22.0 || my >= 34.0 {
            return None;
        }
        for (i, (t, _)) in TABS.iter().enumerate() {
            let x = 10.0 + i as f32 * 84.0;
            if mx >= x && mx < x + 80.0 {
                return Some(*t);
            }
        }
        None
    }
}

/// drop it just in front of the player so it is visible and one step away
pub fn drop_at_feet(game: &mut Game, id: ItemId) {
    let (x, y) = feet(game);
    let di = drop_item(game, x, y, id);
    game.drops[di].grace = 0.3;
    game.sfx(SfxId::Pickup);
    let it = item(id);
    game.msg(format!("DROPPED: {}", it.name), TIER_COL[it.tier]);
}

fn feet(game: &Game) -> (f32, f32) {
    let p = &game.player;
    let x = p.x + p.aim.cos() * 1.2;
    let y = p.y + p.aim.sin() * 1.2;
    if blocked(&game.world, x, y, 0.3) {
        (p.x, p.y)
    } else {
        (x, y)
    }
}

pub fn click(menu: &mut GearMenu, game: &mut Game, mx: f32, my: f32) {
    if let Some(t) = menu.tab_at(mx, my) {
        if t != menu.tab {
            menu.tab = t;
            menu.hover = -1;
            menu.layout();
        }
        return;
    }
    let i = menu.cell_at(mx, my);
    if i < 0 {
        return;
    }
    match menu.cells[i as usize].what {
        Entry::Item(id) => {
            drop_at_feet(game, id);
            menu.open = false;
        }
        Entry::Gem(id) => {
            let (x, y) = feet(game);
            game.drops.push(Drop {
                kind: DropKind::Gem(id),
                x,
                y,
                t: 0.0,
                grace: 0.3,
            });
            game.sfx(SfxId::Pickup);
            game.msg(format!("DROPPED: {}", gem(id).name), gem(id).color);
            menu.open = false;
        }
        Entry::Aura(id) => {
            let (x, y) = feet(game);
            game.drops.push(Drop {
                kind: DropKind::Aura(id),
                x,
                y,
                t: 0.0,
                grace: 0.3,
            });
            game.sfx(SfxId::Pickup);
            game.msg(format!("DROPPED: {}", aura(id).name), aura(id).color);
            menu.open = false;
        }
    }
}

fn entry_col(game: &Game, e: Entry) -> (Rgba, bool) {
    match e {
        Entry::Item(id) => (
            TIER_COL[item(id).tier],
            game.player.eq.get(item(id).slot) == id,
        ),
        Entry::Gem(id) => (
            gem(id).color,
            game.player.slots.iter().flatten().any(|s| s.id == id),
        ),
        Entry::Aura(id) => (
            aura(id).color,
            game.player.aura_slots.iter().flatten().any(|a| *a == id),
        ),
    }
}

fn entry_name(e: Entry) -> &'static str {
    match e {
        Entry::Item(id) => item(id).name,
        Entry::Gem(id) => gem(id).name,
        Entry::Aura(id) => aura(id).name,
    }
}

pub fn draw(g: &mut Canvas, menu: &mut GearMenu, game: &Game, sheets: &Sheets, mx: f32, my: f32) {
    if !menu.open {
        return;
    }
    menu.layout();
    menu.hover = menu.cell_at(mx, my);

    g.fill_rect(0.0, 0.0, VIEW_WF, VIEW_HF, rgba(5, 4, 9, 0.94));
    g.stroke_rect(4.5, 4.5, VIEW_WF - 9.0, VIEW_HF - 9.0, 1.0, hex("#3a3446"));

    g.text_s("THE LIBRARY", 10.0, 8.0, hex("#ffd24a"), 2.0, Align::Left);
    g.text_s(
        "CLICK TO DROP ONE AT YOUR FEET  -  G OR ESC CLOSES",
        VIEW_WF - 10.0,
        11.0,
        hex("#6a6478"),
        1.0,
        Align::Right,
    );

    // tabs
    for (i, (t, label)) in TABS.iter().enumerate() {
        let x = 10.0 + i as f32 * 84.0;
        let on = menu.tab == *t;
        let hot = mx >= x && mx < x + 80.0 && my >= 22.0 && my < 34.0;
        g.fill_rect(
            x,
            22.0,
            80.0,
            12.0,
            if on {
                rgba(200, 160, 90, 0.22)
            } else if hot {
                rgba(200, 160, 90, 0.10)
            } else {
                rgba(20, 16, 30, 0.9)
            },
        );
        g.stroke_rect(
            x + 0.5,
            22.5,
            79.0,
            11.0,
            1.0,
            if on { hex("#c8a05a") } else { hex("#3a3446") },
        );
        g.text_s(
            label,
            x + 40.0,
            25.0,
            if on { hex("#ffd24a") } else { hex("#8a806c") },
            1.0,
            Align::Center,
        );
    }
    g.fill_rect(10.0, 36.0, VIEW_WF - 20.0, 1.0, hex("#2a2438"));

    for h in &menu.heads {
        g.text_s(h.t, h.x, h.y, hex("#c8a05a"), 1.0, Align::Left);
        g.fill_rect(h.x, h.y + 7.0, h.w, 1.0, hex("#3a3446"));
    }

    for (i, c) in menu.cells.iter().enumerate() {
        let (col, owned) = entry_col(game, c.what);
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
        let iw = c.h - 2.0;
        g.fill_rect(c.x + 1.0, c.y + 1.0, iw, iw, hex("#0c0a14"));
        match c.what {
            Entry::Item(id) => {
                g.blit(&sheets.item_icons[id].img, c.x as i32, c.y as i32);
            }
            Entry::Gem(id) => {
                g.blit(sheets.icon(gem(id).key), (c.x + 1.0) as i32, (c.y + 1.0) as i32);
            }
            Entry::Aura(id) => {
                g.blit(
                    sheets.icon(aura(id).key),
                    (c.x + 1.0) as i32,
                    (c.y + 1.0) as i32,
                );
            }
        }
        if owned {
            g.stroke_rect(c.x + 0.5, c.y + 0.5, iw + 1.0, iw + 1.0, 1.0, hex("#ffd24a"));
        }
        g.text_s(
            entry_name(c.what),
            c.x + iw + 5.0,
            c.y + (c.h - 5.0) / 2.0,
            if hot { hex("#f0e8d8") } else { col },
            1.0,
            Align::Left,
        );
    }

    // the card for whatever is under the cursor
    let by = VIEW_HF - 44.0;
    g.fill_rect(8.0, by, VIEW_WF - 16.0, 36.0, rgba(10, 8, 18, 0.95));
    g.stroke_rect(8.5, by + 0.5, VIEW_WF - 17.0, 35.0, 1.0, hex("#2a2438"));
    if menu.hover >= 0 {
        let (title, tcol, lines) = match menu.cells[menu.hover as usize].what {
            Entry::Item(id) => item_card(id),
            Entry::Gem(id) => gem_card(game, id, game.player.gems[gem_index(id)].max(1)),
            Entry::Aura(id) => aura_card(id, game.player.aura_gems[aura_index(id)].max(1)),
        };
        g.text_s(&title, 13.0, by + 4.0, tcol, 1.0, Align::Left);
        for (i, l) in lines.iter().enumerate().take(3) {
            g.text_s(
                l,
                13.0,
                by + 14.0 + i as f32 * 8.0,
                hex("#8a806c"),
                1.0,
                Align::Left,
            );
        }
    } else {
        g.text_s(
            "HOVER ANYTHING TO READ WHAT IT DOES",
            VIEW_WF / 2.0,
            by + 15.0,
            hex("#4a4456"),
            1.0,
            Align::Center,
        );
    }
}
