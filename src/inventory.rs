// ---------------------------------------------------------------------------
// inventory.rs — the pack and what is on your back (press R).
//
// Two halves. On the left is everything the exile is wearing and carrying in a
// socket: helm, body, weapon, the nine skill gems and the five aura gems. On
// the right is the pack — every piece of gear and every gem picked up off the
// ground, waiting to be put somewhere useful.
// ---------------------------------------------------------------------------

use crate::canvas::Canvas;
use crate::entities::{equip_item, recalc_player, SLOT_KEYS};
use crate::gearmenu::drop_at_feet;
use crate::items::*;
use crate::sfx::SfxId;
use crate::skills::*;
use crate::sprites::Sheets;
use crate::state::*;
use crate::util::*;

// what a click landed on
#[derive(Clone, Copy, PartialEq)]
pub enum Hit {
    None,
    Bag(usize),
    Gear(SlotKind),
    Socket(usize),
    AuraSocket(usize),
}

const BAG_X: f32 = 214.0;
const BAG_Y: f32 = 46.0;
const CELL: f32 = 19.0;
const BAG_COLS: usize = 10;

const GEAR_X: f32 = 10.0;
const GEAR_Y: f32 = 46.0;
const GEAR_ROW: f32 = 20.0;

const SOCK_X: f32 = 10.0;
const SOCK_Y: f32 = 128.0;
const SOCK_W: f32 = 21.0;

const AURA_X: f32 = 10.0;
const AURA_Y: f32 = 186.0;
const AURA_W: f32 = 25.0;

const GEAR_ORDER: [SlotKind; 3] = [SlotKind::Helm, SlotKind::Body, SlotKind::Weapon];

pub fn hit_test(p: &Player, mx: f32, my: f32) -> Hit {
    for (i, _) in GEAR_ORDER.iter().enumerate() {
        let y = GEAR_Y + i as f32 * GEAR_ROW;
        if mx >= GEAR_X && mx < GEAR_X + 180.0 && my >= y && my < y + 18.0 {
            return Hit::Gear(GEAR_ORDER[i]);
        }
    }
    for i in 0..9 {
        let x = SOCK_X + i as f32 * SOCK_W;
        if mx >= x && mx < x + 19.0 && my >= SOCK_Y && my < SOCK_Y + 19.0 {
            return Hit::Socket(i);
        }
    }
    for i in 0..p.aura_slots.len() {
        let x = AURA_X + i as f32 * AURA_W;
        if mx >= x && mx < x + 23.0 && my >= AURA_Y && my < AURA_Y + 23.0 {
            return Hit::AuraSocket(i);
        }
    }
    for i in 0..BAG_SLOTS {
        let (cx, cy) = bag_cell(i);
        if mx >= cx && mx < cx + CELL - 1.0 && my >= cy && my < cy + CELL - 1.0 {
            return Hit::Bag(i);
        }
    }
    Hit::None
}

fn bag_cell(i: usize) -> (f32, f32) {
    (
        BAG_X + (i % BAG_COLS) as f32 * CELL,
        BAG_Y + (i / BAG_COLS) as f32 * CELL,
    )
}

// ---------------------------------------------------------------------------
// clicking
// ---------------------------------------------------------------------------

/// Left click: put things on. Right click: take them off, or throw them away.
pub fn click(game: &mut Game, mx: f32, my: f32, right: bool) {
    let hit = hit_test(&game.player, mx, my);
    match hit {
        Hit::None => {}
        Hit::Bag(i) => {
            if i >= game.player.bag.len() {
                return;
            }
            if right {
                let c = game.player.bag.remove(i);
                match c {
                    Carried::Item(id) => drop_at_feet(game, id),
                    Carried::Gem(id) => {
                        let (x, y) = in_front(game);
                        game.drops.push(Drop {
                            kind: DropKind::Gem(id),
                            x,
                            y,
                            t: 0.0,
                            grace: 1.2,
                        });
                        game.msg(format!("DROPPED: {}", gem(id).name), gem(id).color);
                        game.sfx(SfxId::Pickup);
                    }
                    Carried::Aura(id) => {
                        let (x, y) = in_front(game);
                        game.drops.push(Drop {
                            kind: DropKind::Aura(id),
                            x,
                            y,
                            t: 0.0,
                            grace: 1.2,
                        });
                        game.msg(format!("DROPPED: {}", aura(id).name), aura(id).color);
                        game.sfx(SfxId::Pickup);
                    }
                }
                return;
            }
            match game.player.bag[i] {
                Carried::Item(id) => {
                    game.player.bag.remove(i);
                    if let Some(prev) = equip_item(&mut game.player, id) {
                        game.player.bag.push(Carried::Item(prev));
                    }
                    game.sfx(SfxId::Equip);
                    let it = item(id);
                    game.msg(format!("EQUIPPED: {}", it.name), TIER_COL[it.tier]);
                }
                Carried::Gem(id) => {
                    // the first empty socket, skipping the default attack
                    let free = (1..9).find(|s| game.player.slots[*s].is_none());
                    match free {
                        Some(s) => {
                            game.player.bag.remove(i);
                            socket_gem(game, s, id);
                        }
                        None => game.msg("NO EMPTY GEM SOCKET", hex("#c22a2a")),
                    }
                }
                Carried::Aura(id) => {
                    let free = (0..game.player.aura_slots.len())
                        .find(|s| game.player.aura_slots[*s].is_none());
                    match free {
                        Some(s) => {
                            game.player.bag.remove(i);
                            game.player.aura_slots[s] = Some(id);
                            if game.player.aura_gems[aura_index(id)] == 0 {
                                game.player.aura_gems[aura_index(id)] = 1;
                            }
                            game.sfx(SfxId::Gem);
                            let d = aura(id);
                            game.msg(format!("SOCKETED: {}", d.name), d.color);
                            recalc_player(&mut game.player);
                        }
                        None => game.msg("NO EMPTY AURA SOCKET", hex("#c22a2a")),
                    }
                }
            }
        }
        Hit::Gear(slot) => {
            // take it off: the starter piece goes back on, this one to the pack
            let cur = game.player.eq.get(slot);
            let starter = starter_of(slot);
            if cur == starter {
                return;
            }
            if game.player.bag_full() {
                game.msg("YOUR PACK IS FULL", hex("#c22a2a"));
                return;
            }
            equip_item(&mut game.player, starter);
            game.player.bag.push(Carried::Item(cur));
            game.sfx(SfxId::Equip);
            game.msg(format!("REMOVED: {}", item(cur).name), hex("#8a806c"));
        }
        Hit::Socket(s) => {
            if s == 0 {
                game.msg("THE DEFAULT ATTACK CANNOT BE UNSOCKETED", hex("#8a806c"));
                return;
            }
            let Some(slot) = game.player.slots[s] else {
                return;
            };
            if game.player.bag_full() {
                game.msg("YOUR PACK IS FULL", hex("#c22a2a"));
                return;
            }
            game.player.slots[s] = None;
            game.player.bag.push(Carried::Gem(slot.id));
            game.sfx(SfxId::Gem);
            game.msg(format!("UNSOCKETED: {}", gem(slot.id).name), hex("#8a806c"));
        }
        Hit::AuraSocket(s) => {
            let Some(id) = game.player.aura_slots[s] else {
                return;
            };
            let ai = aura_index(id);
            if right {
                if game.player.bag_full() {
                    game.msg("YOUR PACK IS FULL", hex("#c22a2a"));
                    return;
                }
                game.player.aura_slots[s] = None;
                game.player.auras[ai] = false;
                game.player.bag.push(Carried::Aura(id));
                game.sfx(SfxId::Gem);
                recalc_player(&mut game.player);
                return;
            }
            // left click switches it on and off
            let d = aura(id);
            if !game.player.auras[ai] {
                let used: f32 = (0..NAURAS)
                    .filter(|i| game.player.auras[*i])
                    .map(|i| aura(AURA_ORDER[i]).reserve)
                    .sum();
                if used + d.reserve > 0.9 {
                    game.msg("NOT ENOUGH UNRESERVED MANA", hex("#c22a2a"));
                    return;
                }
            }
            game.player.auras[ai] = !game.player.auras[ai];
            game.sfx(SfxId::Gem);
            game.msg(
                format!(
                    "{} {}",
                    d.name,
                    if game.player.auras[ai] { "ON" } else { "OFF" }
                ),
                d.color,
            );
            recalc_player(&mut game.player);
        }
    }
}

fn in_front(game: &Game) -> (f32, f32) {
    let p = &game.player;
    (p.x + p.aim.cos() * 1.1, p.y + p.aim.sin() * 1.1)
}

fn starter_of(slot: SlotKind) -> ItemId {
    match slot {
        SlotKind::Helm => item_by_name("helm_hood"),
        SlotKind::Body => item_by_name("body_rags"),
        SlotKind::Weapon => item_by_name("sword_worn"),
    }
}

pub fn socket_gem(game: &mut Game, s: usize, id: GemId) {
    let gi = gem_index(id);
    if game.player.gems[gi] == 0 {
        game.player.gems[gi] = 1;
    }
    let lvl = game.player.gems[gi];
    game.player.slots[s] = Some(Slot { id, lvl });
    game.sfx(SfxId::Gem);
    let d = gem(id);
    game.msg(
        format!("SOCKETED: {} ({})", d.name, SLOT_KEYS[s].label),
        d.color,
    );
}

// ---------------------------------------------------------------------------
// drawing
// ---------------------------------------------------------------------------

fn well(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, hot: bool, edge: Option<Rgba>) {
    c.fill_rect(x, y, w, h, hex("#0c0a14"));
    c.stroke_rect(
        x + 0.5,
        y + 0.5,
        w - 1.0,
        h - 1.0,
        1.0,
        if hot { hex("#c8a05a") } else { hex("#3a3446") },
    );
    if let Some(e) = edge {
        c.alpha = 0.8;
        c.stroke_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, 1.0, e);
        c.alpha = 1.0;
    }
}

pub fn draw(c: &mut Canvas, game: &Game, sheets: &Sheets, mx: f32, my: f32) {
    let p = &game.player;
    let hot = hit_test(p, mx, my);

    c.fill_rect(0.0, 0.0, VIEW_WF, VIEW_HF, rgba(5, 4, 9, 0.94));
    c.stroke_rect(4.5, 4.5, VIEW_WF - 9.0, VIEW_HF - 9.0, 1.0, hex("#3a3446"));
    c.text_s("INVENTORY", 10.0, 9.0, hex("#ffd24a"), 2.0, Align::Left);
    c.text_s(
        "CLICK TO EQUIP OR SOCKET  -  RIGHT CLICK TO REMOVE OR DROP  -  R CLOSES",
        VIEW_WF - 10.0,
        11.0,
        hex("#6a6478"),
        1.0,
        Align::Right,
    );
    c.fill_rect(8.0, 24.0, VIEW_WF - 16.0, 1.0, hex("#3a3446"));

    // ---- worn gear ----
    c.text_s("WORN", GEAR_X, 32.0, hex("#c8a05a"), 1.0, Align::Left);
    for (i, slot) in GEAR_ORDER.into_iter().enumerate() {
        let y = GEAR_Y + i as f32 * GEAR_ROW;
        let id = p.eq.get(slot);
        let it = item(id);
        let is_hot = hot == Hit::Gear(slot);
        if is_hot {
            c.fill_rect(GEAR_X, y, 180.0, 18.0, rgba(200, 160, 90, 0.14));
        }
        well(
            c,
            GEAR_X,
            y,
            18.0,
            18.0,
            is_hot,
            if it.tier > 0 {
                Some(TIER_COL[it.tier])
            } else {
                None
            },
        );
        c.blit(
            &sheets.item_icons[id].img,
            (GEAR_X + 1.0) as i32,
            (y + 1.0) as i32,
        );
        c.text_s(
            it.name,
            GEAR_X + 22.0,
            y + 3.0,
            TIER_COL[it.tier],
            1.0,
            Align::Left,
        );
        c.text_s(
            slot_name(slot),
            GEAR_X + 22.0,
            y + 11.0,
            hex("#5a5468"),
            1.0,
            Align::Left,
        );
    }

    // ---- skill gem sockets ----
    c.text_s(
        "SKILL GEMS",
        SOCK_X,
        SOCK_Y - 12.0,
        hex("#c8a05a"),
        1.0,
        Align::Left,
    );
    for (i, key) in SLOT_KEYS.iter().enumerate() {
        let x = SOCK_X + i as f32 * SOCK_W;
        let is_hot = hot == Hit::Socket(i);
        let edge = p.slots[i].map(|s| gem(s.id).color);
        well(c, x, SOCK_Y, 19.0, 19.0, is_hot, edge);
        if let Some(s) = p.slots[i] {
            c.blit(
                sheets.icon(gem(s.id).key),
                (x + 3.0) as i32,
                (SOCK_Y + 3.0) as i32,
            );
            if s.lvl > 1 {
                c.text_s(
                    &format!("{}", s.lvl),
                    x + 17.0,
                    SOCK_Y + 13.0,
                    hex("#ffd24a"),
                    1.0,
                    Align::Right,
                );
            }
        }
        c.text_s(
            key.label,
            x + 9.0,
            SOCK_Y + 21.0,
            hex("#5a5468"),
            1.0,
            Align::Center,
        );
    }

    // ---- aura gem sockets ----
    let reserved = (p.stats.reserved * 100.0).round() as i32;
    c.text_s(
        "AURA GEMS",
        AURA_X,
        AURA_Y - 12.0,
        hex("#c8a05a"),
        1.0,
        Align::Left,
    );
    c.text_s(
        &format!("{}% MANA RESERVED", reserved),
        AURA_X + 62.0,
        AURA_Y - 12.0,
        if reserved > 0 {
            hex("#6aa8ff")
        } else {
            hex("#5a5468")
        },
        1.0,
        Align::Left,
    );
    for i in 0..p.aura_slots.len() {
        let x = AURA_X + i as f32 * AURA_W;
        let is_hot = hot == Hit::AuraSocket(i);
        let on = p.aura_slots[i]
            .map(|id| p.auras[aura_index(id)])
            .unwrap_or(false);
        let edge = p.aura_slots[i].map(|id| aura(id).color);
        well(c, x, AURA_Y, 23.0, 23.0, is_hot, edge);
        if let Some(id) = p.aura_slots[i] {
            let d = aura(id);
            if on {
                // a running aura glows behind its gem
                c.alpha = 0.22 + 0.10 * (game.time * 3.0).sin();
                c.fill_rect(x + 1.0, AURA_Y + 1.0, 21.0, 21.0, d.color);
                c.alpha = 1.0;
            }
            c.blit(sheets.icon(d.key), (x + 5.0) as i32, (AURA_Y + 5.0) as i32);
            let lvl = p.aura_gems[aura_index(id)].max(1);
            if lvl > 1 {
                c.text_s(
                    &format!("{}", lvl),
                    x + 21.0,
                    AURA_Y + 17.0,
                    hex("#ffd24a"),
                    1.0,
                    Align::Right,
                );
            }
            c.text_s(
                if on { "ON" } else { "OFF" },
                x + 11.0,
                AURA_Y + 25.0,
                if on { d.color } else { hex("#4a4456") },
                1.0,
                Align::Center,
            );
        }
    }

    // ---- the pack ----
    c.text_s(
        &format!("PACK  {} OF {}", p.bag.len(), BAG_SLOTS),
        BAG_X,
        32.0,
        hex("#c8a05a"),
        1.0,
        Align::Left,
    );
    for i in 0..BAG_SLOTS {
        let (cx, cy) = bag_cell(i);
        let is_hot = hot == Hit::Bag(i) && i < p.bag.len();
        let edge = p.bag.get(i).map(|c| carried_col(*c));
        well(c, cx, cy, CELL - 1.0, CELL - 1.0, is_hot, edge);
        match p.bag.get(i) {
            Some(Carried::Item(id)) => {
                c.blit(&sheets.item_icons[*id].img, (cx + 1.0) as i32, (cy + 1.0) as i32);
            }
            Some(Carried::Gem(id)) => {
                c.blit(sheets.icon(gem(*id).key), (cx + 3.0) as i32, (cy + 3.0) as i32);
            }
            Some(Carried::Aura(id)) => {
                c.blit(sheets.icon(aura(*id).key), (cx + 3.0) as i32, (cy + 3.0) as i32);
            }
            None => {}
        }
    }

    // ---- the description of whatever is under the cursor ----
    let by = VIEW_HF - 42.0;
    c.fill_rect(8.0, by, VIEW_WF - 16.0, 34.0, rgba(10, 8, 18, 0.9));
    c.stroke_rect(8.5, by + 0.5, VIEW_WF - 17.0, 33.0, 1.0, hex("#2a2438"));
    let (title, tcol, lines) = describe(game, hot);
    if !title.is_empty() {
        c.text_s(&title, 13.0, by + 5.0, tcol, 1.0, Align::Left);
        for (i, l) in lines.iter().enumerate().take(2) {
            c.text_s(l, 13.0, by + 15.0 + i as f32 * 8.0, hex("#8a806c"), 1.0, Align::Left);
        }
    }
}

fn slot_name(s: SlotKind) -> &'static str {
    match s {
        SlotKind::Helm => "HELMET",
        SlotKind::Body => "BODY ARMOUR",
        SlotKind::Weapon => "WEAPON",
    }
}

fn carried_col(c: Carried) -> Rgba {
    match c {
        Carried::Item(id) => TIER_COL[item(id).tier],
        Carried::Gem(id) => gem(id).color,
        Carried::Aura(id) => aura(id).color,
    }
}

/// What the footer says about the thing under the cursor.
fn describe(game: &Game, hit: Hit) -> (String, Rgba, Vec<String>) {
    let p = &game.player;
    match hit {
        Hit::Bag(i) => match p.bag.get(i) {
            Some(Carried::Item(id)) => item_card(*id),
            Some(Carried::Gem(id)) => gem_card(game, *id, p.gems[gem_index(*id)].max(1)),
            Some(Carried::Aura(id)) => aura_card(*id, p.aura_gems[aura_index(*id)].max(1)),
            None => (String::new(), hex("#ffffff"), Vec::new()),
        },
        Hit::Gear(slot) => item_card(p.eq.get(slot)),
        Hit::Socket(s) => match p.slots[s] {
            Some(sl) => gem_card(game, sl.id, sl.lvl),
            None => (
                "EMPTY SOCKET".into(),
                hex("#5a5468"),
                vec!["CLICK A SKILL GEM IN YOUR PACK TO PUT IT HERE".into()],
            ),
        },
        Hit::AuraSocket(s) => match p.aura_slots[s] {
            Some(id) => aura_card(id, p.aura_gems[aura_index(id)].max(1)),
            None => (
                "EMPTY AURA SOCKET".into(),
                hex("#5a5468"),
                vec!["CLICK AN AURA GEM IN YOUR PACK TO PUT IT HERE".into()],
            ),
        },
        Hit::None => (String::new(), hex("#ffffff"), Vec::new()),
    }
}

pub fn item_card(id: ItemId) -> (String, Rgba, Vec<String>) {
    let it = item(id);
    let mut parts: Vec<String> = Vec::new();
    if it.slot == SlotKind::Weapon {
        parts.push(it.class().name().to_string());
        parts.push(format!("{} DAMAGE", it.dmg as i32));
        if it.ammo > 0 {
            parts.push(format!("{} AMMO", it.ammo));
        }
    }
    let m = &it.mods;
    for (v, label) in [
        (m.life, "LIFE"),
        (m.mana, "MANA"),
        (m.armour, "ARMOUR"),
        (m.evasion, "EVASION"),
        (m.es, "ENERGY SHIELD"),
    ] {
        if v != 0.0 {
            parts.push(format!("+{} {}", v as i32, label));
        }
    }
    for (v, label) in [(m.dmg, "DAMAGE"), (m.spell, "SPELL"), (m.speed, "SPEED")] {
        if v != 1.0 {
            parts.push(format!("{} X{}", label, num(v)));
        }
    }
    (
        it.name.to_string(),
        TIER_COL[it.tier],
        crate::atlas::wrap(&parts.join("  -  "), 110),
    )
}

pub fn gem_card(game: &Game, id: GemId, lvl: u32) -> (String, Rgba, Vec<String>) {
    let d = gem(id);
    let (hit, dps) = crate::stats::skill_dps(&game.player, id, lvl);
    let per_use = hit * d.hits as f32;
    let mut head = vec![
        format!("LEVEL {}", lvl),
        gem_tags(d),
        format!("{} MANA", d.mana as i32),
    ];
    if d.cd >= 0.3 {
        head.push(format!("{}S COOLDOWN", num(d.cd)));
    }
    head.push(if d.hits > 1 {
        format!("{} X {} PER USE", d.hits, hit.round() as i32)
    } else {
        format!("{} PER USE", per_use.round() as i32)
    });
    head.push(format!("{} DPS", dps.round() as i32));
    let mut lines = vec![head.join("  -  ")];
    lines.extend(crate::atlas::wrap(d.desc, 110));
    (d.name.to_string(), d.color, lines)
}

pub fn aura_card(id: AuraId, lvl: u32) -> (String, Rgba, Vec<String>) {
    let d = aura(id);
    let mut lines = vec![format!(
        "LEVEL {}  -  RESERVES {}% OF MAXIMUM MANA  -  {}",
        lvl,
        (d.reserve * 100.0).round() as i32,
        d.grants
    )];
    lines.extend(crate::atlas::wrap(d.desc, 110));
    (d.name.to_string(), d.color, lines)
}

/// print a multiplier the way the gear menu does: no trailing zeroes
pub fn num(v: f32) -> String {
    let s = format!("{:.2}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}
