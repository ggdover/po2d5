// ---------------------------------------------------------------------------
// entities.rs — the exile (player), monsters + AI, rares, XP and loot drops
// ---------------------------------------------------------------------------

use crate::items::*;
use crate::passives::tree;
use crate::sfx::SfxId;
use crate::skills::*;
use crate::sprites::{ActorKind, AnimId, DecalKind, FxKind, Sheets};
use crate::state::*;
use crate::stats::{compute_stats, evade_chance, mitigate};
use crate::util::*;
use crate::world::{blocked, try_move};

pub struct SlotKey {
    pub label: &'static str,
}

/// R belongs to the inventory now, so the gem slots use C instead.
pub const SLOT_KEYS: [SlotKey; 9] = [
    SlotKey { label: "LMB" },
    SlotKey { label: "RMB" },
    SlotKey { label: "Q" },
    SlotKey { label: "E" },
    SlotKey { label: "F" },
    SlotKey { label: "C" },
    SlotKey { label: "1" },
    SlotKey { label: "2" },
    SlotKey { label: "3" },
];

pub fn xp_for(l: u32) -> f32 {
    (35.0 * (l as f32).powf(1.35)).round()
}

pub fn new_player() -> Player {
    let mut p = Player {
        x: 36.0,
        y: 36.0,
        z: 0.0,
        r: 0.35,
        hp_base: 110.0,
        hp_max: 110.0,
        hp: 110.0,
        mana_base: 70.0,
        mana_max: 70.0,
        mana: 70.0,
        es: 0.0,
        es_max: 0.0,
        es_wait: 0.0,
        level: 1,
        xp: 0.0,
        speed_base: 4.3,
        speed: 4.3,
        aim: 0.0,
        dir: 2,
        anim: AnimId::Idle,
        anim_t: 0.0,
        anim_dur: 1.0,
        lock: 0.0,
        cast: None,
        dash: 0.0,
        dash_cd: 0.0,
        dvx: 0.0,
        dvy: 0.0,
        iframes: 0.0,
        hurt_t: 0.0,
        slots: [
            Some(Slot {
                id: GemId::Strike,
                lvl: 1,
            }),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ],
        gems: [0; NGEMS],
        cds: [0.0; NGEMS],
        aura_slots: [None; 5],
        aura_gems: [0; NAURAS],
        auras: [false; NAURAS],
        herald_cd: 0.0,
        infernal: 0.0,
        rf_tick: 0.0,
        bv: None,
        cyc: None,
        leap: None,
        trail: Vec::new(),
        run_t: 0.0,
        eq: Equipment::starter(),
        eq_mods: Mods::default(),
        stats: Default::default(),
        allocated: tree().fresh_allocation(),
        points: 0,
        bag: Vec::new(),
        ammo: 0,
        reload_t: 0.0,
        pickup_cd: 0.0,
    };
    p.gems[gem_index(GemId::Strike)] = 1;
    recalc_player(&mut p);
    p.hp = p.hp_max;
    p.mana = p.mana_max;
    p.es = p.es_max;
    p
}

/// Gear, passives and auras fold into one stat block the rest of the game
/// reads. Anything that changes any of the three has to call this.
pub fn recalc_player(p: &mut Player) {
    p.eq_mods = fold_mods(&p.eq);
    let s = compute_stats(p);
    let hp_ratio = if p.hp_max > 0.0 {
        clamp(p.hp / p.hp_max, 0.0, 1.0)
    } else {
        1.0
    };
    p.hp_max = s.life.max(1.0);
    p.mana_max = s.mana_unreserved;
    p.es_max = s.es;
    p.hp = (p.hp_max * hp_ratio).round().max(1.0);
    p.mana = p.mana.min(p.mana_max);
    p.es = p.es.min(p.es_max);
    p.speed = p.speed_base * s.move_speed;
    p.stats = s;
    let w = item(p.eq.weapon);
    p.ammo = w.ammo;
    p.reload_t = 0.0;
}

/// returns the item that came off, so the caller can put it back in the bag
pub fn equip_item(p: &mut Player, id: ItemId) -> Option<ItemId> {
    let slot = item(id).slot;
    let prev = p.eq.get(slot);
    if prev == id {
        return None;
    }
    p.eq.set(slot, id);
    recalc_player(p);
    Some(prev)
}

pub fn weapon_of(p: &Player) -> &'static Item {
    item(p.eq.weapon)
}

pub fn roll_item(game: &mut Game) -> ItemId {
    let lv = game.player.level as f32 + game.level.as_ref().map(|l| l.tier).unwrap_or(0) as f32;
    let r = game.rng.f();
    let tier = if r < 0.08 + lv * 0.015 {
        2
    } else if r < 0.42 + lv * 0.02 {
        1
    } else {
        0
    };
    let slot = *game.rng.pick(&[
        SlotKind::Weapon,
        SlotKind::Weapon,
        SlotKind::Helm,
        SlotKind::Body,
    ]);
    let pool = item_pool(slot);
    let filtered: Vec<ItemId> = pool
        .iter()
        .copied()
        .filter(|id| item(*id).tier == tier)
        .collect();
    let use_pool = if filtered.is_empty() { &pool } else { &filtered };
    *game.rng.pick(use_pool)
}

// --- picking things up -------------------------------------------------------

/// A gear piece goes into the pack. Returns false when there is no room, so the
/// caller can leave it lying on the ground.
pub fn take_item(game: &mut Game, id: ItemId) -> bool {
    if game.player.bag_full() {
        game.msg("YOUR PACK IS FULL", hex("#c22a2a"));
        return false;
    }
    game.player.bag.push(Carried::Item(id));
    game.sfx(SfxId::Pickup);
    let it = item(id);
    game.msg(format!("PICKED UP: {}", it.name), TIER_COL[it.tier]);
    let (px, py) = (game.player.x, game.player.y);
    game.add_text(px, py, it.name, TIER_COL[it.tier], false);
    true
}

/// A skill gem. One you already own simply gets stronger; a new one goes into
/// the pack for you to socket in the inventory.
pub fn add_gem(game: &mut Game, id: GemId) -> bool {
    let gi = gem_index(id);
    let def = gem(id);
    if game.player.gems[gi] > 0 {
        game.player.gems[gi] += 1;
        let lvl = game.player.gems[gi];
        for s in game.player.slots.iter_mut().flatten() {
            if s.id == id {
                s.lvl = lvl;
            }
        }
        game.msg(format!("{} RISES TO LEVEL {}", def.name, lvl), def.color);
        game.sfx(SfxId::Gem);
        return true;
    }
    if game.player.bag_full() {
        game.msg("YOUR PACK IS FULL", hex("#c22a2a"));
        return false;
    }
    game.player.bag.push(Carried::Gem(id));
    game.msg(
        format!("GEM ACQUIRED: {} - SOCKET IT WITH R", def.name),
        def.color,
    );
    game.sfx(SfxId::Gem);
    true
}

/// An aura gem. Same deal, but it goes into an aura socket instead.
pub fn add_aura_gem(game: &mut Game, id: AuraId) -> bool {
    let ai = aura_index(id);
    let def = aura(id);
    if game.player.aura_gems[ai] > 0 {
        game.player.aura_gems[ai] += 1;
        let lvl = game.player.aura_gems[ai];
        game.msg(format!("{} RISES TO LEVEL {}", def.name, lvl), def.color);
        game.sfx(SfxId::Gem);
        recalc_player(&mut game.player);
        return true;
    }
    if game.player.bag_full() {
        game.msg("YOUR PACK IS FULL", hex("#c22a2a"));
        return false;
    }
    game.player.bag.push(Carried::Aura(id));
    game.msg(
        format!("AURA GEM ACQUIRED: {} - SOCKET IT WITH R", def.name),
        def.color,
    );
    game.sfx(SfxId::Gem);
    true
}

pub fn grant_xp(game: &mut Game, n: f32) {
    game.player.xp += n;
    while game.player.xp >= xp_for(game.player.level) {
        game.player.xp -= xp_for(game.player.level);
        game.player.level += 1;
        game.player.hp_base += 14.0;
        game.player.mana_base += 7.0;
        game.player.points += 1;
        game.leveled = true;
        recalc_player(&mut game.player);
        game.player.hp = game.player.hp_max;
        game.player.mana = game.player.mana_max;
        game.sfx(SfxId::LevelUp);
        let lvl = game.player.level;
        game.msg(format!("YOU ARE NOW LEVEL {}", lvl), hex("#ffd24a"));
        game.msg("A PASSIVE POINT TO SPEND", hex("#c8a05a"));
        let (px, py) = (game.player.x, game.player.y);
        game.effects.push(Effect::LevelUp {
            x: px,
            y: py,
            t: 0.0,
            ttl: 0.9,
        });
        game.fx_light(px, py, 90.0, rgba(255, 215, 120, 0.8), 0.8);
    }
}

/// Everything that hurts the exile comes through here: evasion rolls first,
/// then armour and resistance blunt it, then energy shield takes what is left
/// before flesh does.
pub fn damage_player(game: &mut Game, raw: f32) {
    if game.player.iframes > 0.0 || game.player.hp <= 0.0 {
        return;
    }
    let (px, py) = (game.player.x, game.player.y);
    let ev = evade_chance(&game.player.stats, game.player.level);
    if game.rng.chance(ev) {
        game.player.iframes = 0.12;
        game.add_text(px, py, "EVADED", hex("#6ada78"), false);
        return;
    }
    let dmg = mitigate(&game.player.stats, raw).max(1.0);
    game.player.iframes = 0.45;
    game.player.hurt_t = 0.4;
    game.player.es_wait = 3.0;
    let mut left = dmg;
    if game.player.es > 0.0 {
        let absorbed = game.player.es.min(left);
        game.player.es -= absorbed;
        left -= absorbed;
        game.add_text(px, py, format!("-{}", absorbed as i32), hex("#6aa8ff"), false);
    }
    game.player.hp -= left;
    game.sfx(SfxId::Hurt);
    game.shake(3.0);
    game.add_fx(FxKind::Blood, px, py, 12.0);
    if game.player.hp <= 0.0 {
        game.player.hp = 0.0;
        game.sfx(SfxId::Die);
        game.add_decal(DecalKind::Blood, px, py, 60.0);
        game.state = GameState::Dead;
    }
}

/// Righteous Fire and the like burn straight through defences.
pub fn degen_player(game: &mut Game, dmg: f32) {
    if game.player.hp <= 0.0 {
        return;
    }
    // it will bring you low but it will not be the thing that kills you
    game.player.hp = (game.player.hp - dmg).max(1.0);
}

// ---------------------------------------------------------------------------
// monsters
// ---------------------------------------------------------------------------

pub fn mdef(kind: MonsterKind) -> MDef {
    match kind {
        MonsterKind::Zombie => MDef {
            sheet: ActorKind::Zombie,
            hp: 34.0,
            dmg: 9.0,
            spd: 1.15,
            aggro: 9.0,
            atk_range: 1.05,
            atk_cd: 1.5,
            xp: 9.0,
            size: 0.4,
            ranged: None,
            kite: 0.0,
            pspd: 0.0,
            caster: false,
            exploder: false,
        },
        MonsterKind::Skeleton => MDef {
            sheet: ActorKind::Skeleton,
            hp: 24.0,
            dmg: 7.0,
            spd: 2.3,
            aggro: 10.0,
            atk_range: 1.1,
            atk_cd: 1.1,
            xp: 8.0,
            size: 0.38,
            ranged: None,
            kite: 0.0,
            pspd: 0.0,
            caster: false,
            exploder: false,
        },
        MonsterKind::Archer => MDef {
            sheet: ActorKind::Archer,
            hp: 18.0,
            dmg: 6.0,
            spd: 1.9,
            aggro: 11.0,
            atk_range: 6.5,
            atk_cd: 1.9,
            xp: 8.0,
            size: 0.38,
            ranged: Some(ProjKind::Arrow),
            kite: 4.2,
            pspd: 9.0,
            caster: false,
            exploder: false,
        },
        MonsterKind::Cultist => MDef {
            sheet: ActorKind::Cultist,
            hp: 30.0,
            dmg: 11.0,
            spd: 1.5,
            aggro: 11.0,
            atk_range: 7.0,
            atk_cd: 2.5,
            xp: 12.0,
            size: 0.4,
            ranged: Some(ProjKind::Cultbolt),
            kite: 3.2,
            pspd: 5.5,
            caster: true,
            exploder: false,
        },
        MonsterKind::Scorpion => MDef {
            sheet: ActorKind::Scorpion,
            hp: 26.0,
            dmg: 10.0,
            spd: 2.6,
            aggro: 10.0,
            atk_range: 1.15,
            atk_cd: 1.2,
            xp: 10.0,
            size: 0.42,
            ranged: None,
            kite: 0.0,
            pspd: 0.0,
            caster: false,
            exploder: false,
        },
        MonsterKind::Serpent => MDef {
            sheet: ActorKind::Serpent,
            hp: 22.0,
            dmg: 9.0,
            spd: 2.0,
            aggro: 11.0,
            atk_range: 6.0,
            atk_cd: 1.8,
            xp: 10.0,
            size: 0.38,
            ranged: Some(ProjKind::Venom),
            kite: 3.6,
            pspd: 7.5,
            caster: false,
            exploder: false,
        },
        MonsterKind::Beetle => MDef {
            sheet: ActorKind::Beetle,
            hp: 58.0,
            dmg: 13.0,
            spd: 1.25,
            aggro: 9.0,
            atk_range: 1.2,
            atk_cd: 1.7,
            xp: 15.0,
            size: 0.46,
            ranged: None,
            kite: 0.0,
            pspd: 0.0,
            caster: false,
            exploder: false,
        },
        MonsterKind::FrostWisp => MDef {
            sheet: ActorKind::FrostWisp,
            hp: 20.0,
            dmg: 10.0,
            spd: 2.2,
            aggro: 12.0,
            atk_range: 7.0,
            atk_cd: 2.1,
            xp: 12.0,
            size: 0.38,
            ranged: Some(ProjKind::Frostbolt),
            kite: 3.8,
            pspd: 6.0,
            caster: true,
            exploder: false,
        },
        MonsterKind::MagmaHound => MDef {
            sheet: ActorKind::MagmaHound,
            hp: 34.0,
            dmg: 14.0,
            spd: 3.1,
            aggro: 13.0,
            atk_range: 1.2,
            atk_cd: 1.3,
            xp: 13.0,
            size: 0.42,
            ranged: None,
            kite: 0.0,
            pspd: 0.0,
            caster: false,
            exploder: false,
        },
        MonsterKind::Stalker => MDef {
            sheet: ActorKind::Stalker,
            hp: 30.0,
            dmg: 12.0,
            spd: 3.0,
            aggro: 12.0,
            atk_range: 1.2,
            atk_cd: 1.0,
            xp: 11.0,
            size: 0.4,
            ranged: None,
            kite: 0.0,
            pspd: 0.0,
            caster: false,
            exploder: false,
        },
        MonsterKind::Bloater => MDef {
            sheet: ActorKind::Bloater,
            hp: 16.0,
            dmg: 26.0,
            spd: 2.7,
            aggro: 12.0,
            atk_range: 0.9,
            atk_cd: 9.0,
            xp: 7.0,
            size: 0.45,
            ranged: None,
            kite: 0.0,
            pspd: 0.0,
            caster: false,
            exploder: true,
        },
    }
}

const RARE_PRE: [&str; 10] = [
    "GRUK", "MOR", "VAAL", "KOR", "ASH", "THUL", "BREK", "NUL", "OROK", "ZUL",
];
const RARE_SUF: [&str; 10] = [
    "THE UNDYING",
    "FLESHRENDER",
    "OF THE ABYSS",
    "GRAVEBORN",
    "THE HOLLOW",
    "ASHBRINGER",
    "THE MAD",
    "SOULTAKER",
    "CORPSEMAKER",
    "THE WRETCHED",
];

/// How much tougher this map's monsters are than the starting moor's: the
/// exile's own level, plus the tier of the node they picked off the atlas.
pub fn monster_scale(game: &Game) -> f32 {
    let tier = game.level.as_ref().map(|l| l.tier).unwrap_or(1) as f32;
    1.0 + 0.16 * (game.player.level as f32 - 1.0) + 0.30 * (tier - 1.0)
}

pub fn spawn_monster(game: &mut Game, kind: MonsterKind, x: f32, y: f32, rare: bool) {
    let def = mdef(kind);
    let scale_hp = monster_scale(game);
    let spd = def.spd * game.rng.range(0.9, 1.1);
    let name = if rare {
        Some(format!(
            "{} {}",
            game.rng.pick(&RARE_PRE),
            game.rng.pick(&RARE_SUF)
        ))
    } else {
        None
    };
    let rare_col = if rare {
        *game
            .rng
            .pick(&[hex("#ffd24a"), hex("#7fb8ff"), hex("#c86bff")])
    } else {
        hex("#ffffff")
    };
    let anim_t = game.rng.range(0.0, 9.0);
    let cd = game.rng.range(0.0, 1.0);
    let dir = game.rng.randi(0, 7) as usize;
    let wander_a = game.rng.range(0.0, TAU);
    let wander_t = game.rng.range(1.0, 3.0);
    let hp = (def.hp * scale_hp * if rare { 4.5 } else { 1.0 }).round();
    let tier = game.level.as_ref().map(|l| l.tier).unwrap_or(1) as f32;
    let dmg = def.dmg * (1.0 + 0.14 * (tier - 1.0)) * if rare { 1.6 } else { 1.0 };
    let id = game.next_monster_id;
    game.next_monster_id += 1;
    game.monsters.push(Monster {
        id,
        kind,
        x,
        y,
        r: def.size,
        hp,
        hp_max: hp,
        dmg,
        spd,
        size: def.size * if rare { 1.35 } else { 1.0 },
        scale: if rare { 1.35 } else { 1.0 },
        rare,
        name,
        rare_col,
        anim: AnimId::Idle,
        anim_t,
        atk_t: -1.0,
        struck: false,
        cd,
        flash: 0.0,
        chill: 0.0,
        shock: 0.0,
        ignite: 0.0,
        ignite_dps: 0.0,
        ignite_tick: 0.0,
        stun: 0.0,
        kx: 0.0,
        ky: 0.0,
        dying: -1.0,
        aggroed: false,
        dir,
        wander_a,
        wander_t,
        wander_move: false,
    });
}

pub fn spawn_pack(game: &mut Game, cx: f32, cy: f32, deep: bool) {
    // which things live here is the biome's business
    let pool = crate::atlas::biome(game.world.biome).packs;
    let kind = *game.rng.pick(pool);
    let mut list: Vec<MonsterKind> = Vec::new();
    match kind {
        "zombies" => {
            let n = game.rng.randi(4, 7);
            for _ in 0..n {
                list.push(MonsterKind::Zombie);
            }
        }
        "skeletons" => {
            let n = game.rng.randi(3, 5);
            for _ in 0..n {
                list.push(MonsterKind::Skeleton);
            }
        }
        "archers" => {
            let n = game.rng.randi(2, 3);
            for _ in 0..n {
                list.push(MonsterKind::Archer);
            }
            for _ in 0..2 {
                list.push(MonsterKind::Skeleton);
            }
        }
        "cultist" => {
            let n = game.rng.randi(1, 2);
            for _ in 0..n {
                list.push(MonsterKind::Cultist);
            }
            for _ in 0..3 {
                list.push(MonsterKind::Zombie);
            }
        }
        "scorpions" => {
            let n = game.rng.randi(3, 5);
            for _ in 0..n {
                list.push(MonsterKind::Scorpion);
            }
            if game.rng.chance(0.5) {
                list.push(MonsterKind::Beetle);
            }
        }
        "serpents" => {
            let n = game.rng.randi(2, 3);
            for _ in 0..n {
                list.push(MonsterKind::Serpent);
            }
            for _ in 0..2 {
                list.push(MonsterKind::Scorpion);
            }
        }
        "beetles" => {
            let n = game.rng.randi(2, 4);
            for _ in 0..n {
                list.push(MonsterKind::Beetle);
            }
        }
        "frostwisps" => {
            let n = game.rng.randi(2, 3);
            for _ in 0..n {
                list.push(MonsterKind::FrostWisp);
            }
            for _ in 0..2 {
                list.push(MonsterKind::Skeleton);
            }
        }
        "magmahounds" => {
            let n = game.rng.randi(3, 5);
            for _ in 0..n {
                list.push(MonsterKind::MagmaHound);
            }
        }
        "stalkers" => {
            let n = game.rng.randi(3, 5);
            for _ in 0..n {
                list.push(MonsterKind::Stalker);
            }
            if game.rng.chance(0.5) {
                list.push(MonsterKind::Serpent);
            }
        }
        _ => {
            let n = game.rng.randi(3, 6);
            for _ in 0..n {
                list.push(MonsterKind::Bloater);
            }
        }
    }
    let tier = game.level.as_ref().map(|l| l.tier).unwrap_or(1) as f32;
    let rare_p = if deep { 0.22 } else { 0.12 } + 0.02 * (tier - 1.0);
    let rare_idx = if game.rng.chance(rare_p) {
        game.rng.randi(0, list.len() as i32 - 1)
    } else {
        -1
    };
    for (i, t) in list.iter().copied().enumerate() {
        let mut x = cx + game.rng.range(-1.8, 1.8);
        let mut y = cy + game.rng.range(-1.8, 1.8);
        let mut tries = 0;
        while blocked(&game.world, x, y, 0.4) && tries < 20 {
            tries += 1;
            x = cx + game.rng.range(-2.5, 2.5);
            y = cy + game.rng.range(-2.5, 2.5);
        }
        if tries >= 20 {
            continue;
        }
        let rare = i as i32 == rare_idx && t != MonsterKind::Bloater;
        spawn_monster(game, t, x, y, rare);
    }
}

pub fn kill_monster(game: &mut Game, mi: usize) {
    if game.monsters[mi].dying >= 0.0 {
        return;
    }
    game.monsters[mi].dying = 0.0;
    game.kills += 1;
    if let Some(l) = game.level.as_mut() {
        l.kills += 1;
    }
    game.sfx(SfxId::MDie);
    let (mx, my, kind, rare, dmg) = {
        let m = &game.monsters[mi];
        (m.x, m.y, m.kind, m.rare, m.dmg)
    };
    let def = mdef(kind);
    let tier = game.level.as_ref().map(|l| l.tier).unwrap_or(1) as f32;
    grant_xp(
        game,
        def.xp * (1.0 + 0.25 * (tier - 1.0)) * if rare { 5.0 } else { 1.0 },
    );
    game.add_decal(DecalKind::Blood, mx, my, 45.0);
    for _ in 0..7 {
        let vx = game.rng.range(-2.0, 2.0);
        let vy = game.rng.range(-2.0, 2.0);
        let vz = game.rng.range(2.0, 7.0);
        let col = *game
            .rng
            .pick(&[hex("#a02828"), hex("#6e1a1a"), hex("#4a1212")]);
        let ttl = game.rng.range(0.4, 0.8);
        let size = game.rng.randi(1, 2) as f32;
        game.particles.push(Particle {
            x: mx,
            y: my,
            z: 8.0,
            vx,
            vy,
            vz,
            grav: 22.0,
            col,
            ttl,
            size,
            glow: false,
        });
    }
    if def.exploder {
        fireball_boom(game, mx, my, 12.0, 1.5);
        if dist(mx, my, game.player.x, game.player.y) < 1.5 + game.player.r {
            damage_player(game, dmg);
        }
        aoe_monsters(game, mx, my, 1.5, 14.0, HitOpts::default());
    }

    // --- what the heralds do with a corpse ---
    herald_on_kill(game, mx, my);
    // infernal blow leaves the corpse packed with fire for a few seconds
    if game.player.infernal > 0.0 {
        let d = 26.0 * game.player.stats.fire * (1.0 + 0.07 * (game.player.level as f32 - 1.0));
        fireball_boom(game, mx, my, d, 1.8);
    }

    drop_loot(game, mi);
    if rare {
        let (name, col) = {
            let m = &game.monsters[mi];
            (m.name.clone().unwrap_or_default(), m.rare_col)
        };
        game.msg(format!("{} HAS BEEN SLAIN", name), col);
    }
}

/// Herald of Ash sets the corpse alight; Herald of Ice shatters it.
fn herald_on_kill(game: &mut Game, x: f32, y: f32) {
    let base = 1.0 + 0.07 * (game.player.level as f32 - 1.0);
    let ash = aura_index(AuraId::HeraldOfAsh);
    if game.player.auras[ash] {
        let lv = game.player.aura_gems[ash].max(1) as f32;
        let dmg = 14.0
            * (1.0 + 0.14 * (lv - 1.0))
            * base
            * game.player.stats.fire
            * game.player.stats.aura_effect;
        game.add_timer(0.05, TimerEvent::HeraldBurst { x, y, dmg, cold: false });
    }
    let ice = aura_index(AuraId::HeraldOfIce);
    if game.player.auras[ice] {
        let lv = game.player.aura_gems[ice].max(1) as f32;
        let dmg = 12.0
            * (1.0 + 0.14 * (lv - 1.0))
            * base
            * game.player.stats.cold
            * game.player.stats.aura_effect;
        game.add_timer(0.05, TimerEvent::HeraldBurst { x, y, dmg, cold: true });
    }
}

fn drop_loot(game: &mut Game, mi: usize) {
    let (mx, my, rare) = {
        let m = &game.monsters[mi];
        (m.x, m.y, m.rare)
    };
    if rare || game.rng.chance(0.045) {
        let (x, y) = (
            mx + game.rng.range(-0.4, 0.4),
            my + game.rng.range(-0.4, 0.4),
        );
        drop_gem(game, x, y);
    }
    if rare && game.rng.chance(0.5) {
        let (x, y) = (
            mx + game.rng.range(-0.7, 0.7),
            my + game.rng.range(-0.7, 0.7),
        );
        drop_gem(game, x, y);
    }
    if rare || game.rng.chance(0.055) {
        let (x, y) = (
            mx + game.rng.range(-0.5, 0.5),
            my + game.rng.range(-0.5, 0.5),
        );
        let it = roll_item(game);
        drop_item(game, x, y, it);
    }
    if game.rng.chance(if rare { 0.9 } else { 0.13 }) {
        let (x, y) = (
            mx + game.rng.range(-0.5, 0.5),
            my + game.rng.range(-0.5, 0.5),
        );
        game.drops.push(Drop {
            kind: DropKind::HpOrb,
            x,
            y,
            t: 0.0,
            grace: 0.0,
        });
    }
    if game.rng.chance(if rare { 0.9 } else { 0.11 }) {
        let (x, y) = (
            mx + game.rng.range(-0.5, 0.5),
            my + game.rng.range(-0.5, 0.5),
        );
        game.drops.push(Drop {
            kind: DropKind::MpOrb,
            x,
            y,
            t: 0.0,
            grace: 0.0,
        });
    }
}

pub fn drop_item(game: &mut Game, x: f32, y: f32, id: ItemId) -> usize {
    game.drops.push(Drop {
        kind: DropKind::Item(id),
        x,
        y,
        t: 0.0,
        grace: 0.6,
    });
    game.drops.len() - 1
}

pub fn drop_gem(game: &mut Game, x: f32, y: f32) {
    // one drop in four is an aura gem, so builds get their reservations too
    if game.rng.chance(0.25) {
        let mut weighted: Vec<AuraId> = Vec::new();
        for id in AURA_ORDER {
            let w = if game.player.aura_gems[aura_index(id)] > 0 {
                1
            } else {
                3
            };
            for _ in 0..w {
                weighted.push(id);
            }
        }
        let id = *game.rng.pick(&weighted);
        game.drops.push(Drop {
            kind: DropKind::Aura(id),
            x,
            y,
            t: 0.0,
            grace: 0.0,
        });
        return;
    }
    // weight unowned gems 3x so builds diversify, like finding new tech
    let mut weighted: Vec<GemId> = Vec::new();
    for id in gem_drop_pool() {
        let w = if game.player.gems[gem_index(id)] > 0 {
            1
        } else {
            3
        };
        for _ in 0..w {
            weighted.push(id);
        }
    }
    let id = *game.rng.pick(&weighted);
    game.drops.push(Drop {
        kind: DropKind::Gem(id),
        x,
        y,
        t: 0.0,
        grace: 0.0,
    });
}

// ---------------------------------------------------------------------------
// monster update
// ---------------------------------------------------------------------------

fn update_monster(game: &mut Game, mi: usize, dt: f32, sheets: &Sheets) {
    if game.monsters[mi].dying >= 0.0 {
        game.monsters[mi].dying += dt;
        return;
    }
    let (px, py, p_hp) = (game.player.x, game.player.y, game.player.hp);
    let kind = game.monsters[mi].kind;
    let def = mdef(kind);
    {
        let m = &mut game.monsters[mi];
        m.flash = (m.flash - dt).max(0.0);
        m.chill = (m.chill - dt).max(0.0);
        m.shock = (m.shock - dt).max(0.0);
        m.stun = (m.stun - dt).max(0.0);
        m.anim_t += dt;
    }

    // ignite damage-over-time
    if game.monsters[mi].ignite > 0.0 {
        let (mx, my, tick, dps) = {
            let m = &mut game.monsters[mi];
            m.ignite -= dt;
            m.ignite_tick -= dt;
            (m.x, m.y, m.ignite_tick, m.ignite_dps)
        };
        if tick <= 0.0 {
            let dmg = dps * 0.5;
            {
                let m = &mut game.monsters[mi];
                m.ignite_tick = 0.5;
                m.hp -= dmg;
            }
            game.add_text(
                mx,
                my,
                format!("{}", dmg.round() as i32),
                hex("#ff9a3c"),
                false,
            );
            if game.monsters[mi].hp <= 0.0 {
                kill_monster(game, mi);
                return;
            }
        }
    }

    // knockback decay
    let (kx, ky) = (game.monsters[mi].kx, game.monsters[mi].ky);
    if kx.abs() > 0.05 || ky.abs() > 0.05 {
        let (mut x, mut y, r) = {
            let m = &game.monsters[mi];
            (m.x, m.y, m.r)
        };
        try_move(&game.world, &mut x, &mut y, r, kx * dt, ky * dt);
        let m = &mut game.monsters[mi];
        m.x = x;
        m.y = y;
        m.kx *= 0.002f32.powf(dt);
        m.ky *= 0.002f32.powf(dt);
    }

    if game.monsters[mi].stun > 0.0 || p_hp <= 0.0 {
        let m = &mut game.monsters[mi];
        if m.atk_t < 0.0 {
            m.anim = AnimId::Idle;
        }
        return;
    }

    let (mx, my) = (game.monsters[mi].x, game.monsters[mi].y);
    let d = dist(mx, my, px, py);
    if !game.monsters[mi].aggroed && d < def.aggro {
        game.monsters[mi].aggroed = true;
    }

    let speed_mul = if game.monsters[mi].chill > 0.0 {
        0.45
    } else {
        1.0
    };
    let wa = (py - my).atan2(px - mx);

    // mid-attack: resolve damage/projectile at the strike frame
    if game.monsters[mi].atk_t >= 0.0 {
        game.monsters[mi].atk_t += dt;
        let anim = game.monsters[mi].anim;
        let sheet = sheets.actor(def.sheet);
        let a = sheet
            .anim(anim)
            .or_else(|| sheet.anim(AnimId::Attack))
            .or_else(|| sheet.anim(AnimId::Idle))
            .unwrap();
        let dur = a.frames as f32 / a.fps;
        if !game.monsters[mi].struck && game.monsters[mi].atk_t >= dur * 0.55 {
            game.monsters[mi].struck = true;
            if let Some(proj) = def.ranged {
                game.sfx(SfxId::Shoot);
                let aim = (py - my).atan2(px - mx);
                let dmg = game.monsters[mi].dmg.round();
                spawn_proj(
                    game,
                    ProjSpawn {
                        x: mx + aim.cos() * 0.5,
                        y: my + aim.sin() * 0.5,
                        vx: aim.cos() * def.pspd,
                        vy: aim.sin() * def.pspd,
                        r: 0.25,
                        ttl: 2.2,
                        dmg,
                        friendly: false,
                        kind: proj,
                        light: if def.caster {
                            Some(rgba(180, 100, 255, 0.5))
                        } else {
                            None
                        },
                        ..Default::default()
                    },
                );
            } else if d < def.atk_range + 0.5 {
                let dmg = game.monsters[mi].dmg.round();
                damage_player(game, dmg);
            }
        }
        if game.monsters[mi].atk_t >= dur {
            let m = &mut game.monsters[mi];
            m.atk_t = -1.0;
            m.struck = false;
            m.anim = AnimId::Idle;
        } else {
            return;
        }
    }

    if game.monsters[mi].aggroed {
        game.monsters[mi].dir = dir_index(wa);
        if def.exploder && d < 0.95 {
            kill_monster(game, mi);
            return;
        }

        let want_attack = if def.ranged.is_some() {
            d < def.atk_range && d > (def.kite - 1.0)
        } else {
            d < def.atk_range
        };
        game.monsters[mi].cd -= dt;
        if want_attack && game.monsters[mi].cd <= 0.0 && !def.exploder {
            let jitter = game.rng.range(0.9, 1.2);
            let m = &mut game.monsters[mi];
            m.cd = def.atk_cd * jitter;
            m.anim = if def.caster {
                AnimId::Cast
            } else {
                AnimId::Attack
            };
            m.atk_t = 0.0;
            m.struck = false;
            m.anim_t = 0.0;
            return;
        }

        // movement: chase, or kite away if ranged and too close
        let mut mvx = wa.cos();
        let mut mvy = wa.sin();
        if def.ranged.is_some() && d < def.kite {
            mvx = -mvx;
            mvy = -mvy;
        } else if def.ranged.is_some() && d < def.atk_range {
            mvx = 0.0;
            mvy = 0.0;
        }

        // separation from other monsters
        let (mut sx, mut sy) = (0.0f32, 0.0f32);
        let my_id = game.monsters[mi].id;
        for o in &game.monsters {
            if o.id == my_id || o.dying >= 0.0 {
                continue;
            }
            let dd = dist(mx, my, o.x, o.y);
            if dd < 0.8 && dd > 0.001 {
                sx += (mx - o.x) / dd;
                sy += (my - o.y) / dd;
            }
        }
        mvx += sx * 0.5;
        mvy += sy * 0.5;
        let nv = norm(mvx, mvy);
        if nv.0 != 0.0 || nv.1 != 0.0 {
            let (mut x, mut y, r, spd) = {
                let m = &game.monsters[mi];
                (m.x, m.y, m.r, m.spd)
            };
            try_move(
                &game.world,
                &mut x,
                &mut y,
                r,
                nv.0 * spd * speed_mul * dt,
                nv.1 * spd * speed_mul * dt,
            );
            let m = &mut game.monsters[mi];
            m.x = x;
            m.y = y;
            m.anim = AnimId::Run;
        } else {
            game.monsters[mi].anim = AnimId::Idle;
        }
    } else {
        // aimless wandering
        game.monsters[mi].wander_t -= dt;
        if game.monsters[mi].wander_t <= 0.0 {
            let wt = game.rng.range(1.5, 4.0);
            let wa2 = game.rng.range(0.0, TAU);
            let wm = game.rng.chance(0.5);
            let m = &mut game.monsters[mi];
            m.wander_t = wt;
            m.wander_a = wa2;
            m.wander_move = wm;
        }
        if game.monsters[mi].wander_move {
            let (mut x, mut y, r, spd, ang) = {
                let m = &game.monsters[mi];
                (m.x, m.y, m.r, m.spd, m.wander_a)
            };
            try_move(
                &game.world,
                &mut x,
                &mut y,
                r,
                ang.cos() * spd * 0.3 * dt,
                ang.sin() * spd * 0.3 * dt,
            );
            let m = &mut game.monsters[mi];
            m.x = x;
            m.y = y;
            m.dir = dir_index(ang);
            m.anim = AnimId::Run;
        } else {
            game.monsters[mi].anim = AnimId::Idle;
        }
    }
}

pub fn update_monsters(game: &mut Game, dt: f32, sheets: &Sheets) {
    let mut i = game.monsters.len();
    while i > 0 {
        i -= 1;
        if i >= game.monsters.len() {
            continue;
        }
        update_monster(game, i, dt, sheets);
        if game.monsters[i].dying >= 0.5 {
            game.monsters.remove(i);
        }
    }
}
