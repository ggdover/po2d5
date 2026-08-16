// ---------------------------------------------------------------------------
// stats.rs — the character sheet. Everything the exile is comes from four
// places: the level, the gear, the allocated passives and the auras that are
// running. This folds all four into one struct the rest of the game reads, so
// there is exactly one answer to "how hard do I hit" and the `P` panel can
// simply print it.
// ---------------------------------------------------------------------------

use crate::items::*;
use crate::passives::tree;
use crate::skills::*;
use crate::state::Player;

#[derive(Clone, Copy)]
pub struct Stats {
    // pools
    pub life: f32,
    pub mana: f32,
    pub mana_unreserved: f32,
    pub es: f32,
    pub life_regen: f32,
    pub mana_regen: f32,
    pub es_regen: f32,
    // defence
    pub armour: f32,
    pub evasion: f32,
    pub resist: f32,
    // offence — multipliers, 1.0 = unmodified
    pub attack: f32,
    pub spell: f32,
    pub phys: f32,
    pub fire: f32,
    pub cold: f32,
    pub light: f32,
    pub area: f32,
    pub proj: f32,
    pub slam: f32,
    pub atk_speed: f32,
    pub cast_speed: f32,
    pub crit: f32,
    pub crit_mult: f32,
    pub move_speed: f32,
    pub ailment: f32,
    pub aura_effect: f32,
    // added elemental damage, as a fraction of the hit — heralds and Hatred
    pub added_fire: f32,
    pub added_cold: f32,
    pub added_light: f32,
    /// fraction of maximum mana the running auras hold
    pub reserved: f32,
    /// life burned per second by Righteous Fire
    pub life_degen: f32,
}

impl Default for Stats {
    fn default() -> Self {
        Stats {
            life: 0.0,
            mana: 0.0,
            mana_unreserved: 0.0,
            es: 0.0,
            life_regen: 0.0,
            mana_regen: 0.0,
            es_regen: 0.0,
            armour: 0.0,
            evasion: 0.0,
            resist: 0.0,
            attack: 1.0,
            spell: 1.0,
            phys: 1.0,
            fire: 1.0,
            cold: 1.0,
            light: 1.0,
            area: 1.0,
            proj: 1.0,
            slam: 1.0,
            atk_speed: 1.0,
            cast_speed: 1.0,
            crit: 5.0,
            crit_mult: 180.0,
            move_speed: 1.0,
            ailment: 1.0,
            aura_effect: 1.0,
            added_fire: 0.0,
            added_cold: 0.0,
            added_light: 0.0,
            reserved: 0.0,
            life_degen: 0.0,
        }
    }
}

/// Armour and evasion the exile has before any gear or passive touches them —
/// a bare exile is not made of paper, but very nearly.
const BASE_ARMOUR: f32 = 20.0;
const BASE_EVASION: f32 = 45.0;

pub fn compute_stats(p: &Player) -> Stats {
    let mut s = Stats::default();
    let lvl = p.level as f32;
    let gm = fold_mods(&p.eq);
    let pm = tree().fold(&p.allocated);

    // --- pools ---
    let life_flat = p.hp_base + gm.life;
    s.life = (life_flat * (1.0 + pm.life_pct / 100.0)).round();
    let mana_flat = p.mana_base + gm.mana;
    s.mana = (mana_flat * (1.0 + pm.mana_pct / 100.0)).round();
    s.es = (gm.es + pm.es).round();

    s.life_regen = 2.2 + lvl * 0.12 + pm.life_regen;
    s.mana_regen = 9.0 + lvl * 0.25 + pm.mana_regen;
    s.es_regen = s.es * 0.2;

    // --- defence ---
    // gear armour and passive armour are both flat, so they simply add
    s.armour = BASE_ARMOUR + lvl * 4.0 + gm.armour + pm.armour;
    s.evasion = BASE_EVASION + lvl * 6.0 + gm.evasion + pm.evasion;
    s.resist = pm.resist;

    // --- offence ---
    s.attack = gm.dmg * (1.0 + pm.dmg_pct / 100.0);
    s.spell = gm.spell * (1.0 + (pm.spell_pct + pm.dmg_pct) / 100.0);
    s.phys = 1.0 + pm.phys_pct / 100.0;
    s.fire = 1.0 + pm.fire_pct / 100.0;
    s.cold = 1.0 + pm.cold_pct / 100.0;
    s.light = 1.0 + pm.light_pct / 100.0;
    s.area = 1.0 + pm.area_pct / 100.0;
    s.proj = 1.0 + pm.proj_pct / 100.0;
    s.slam = 1.0 + pm.slam_pct / 100.0;
    s.atk_speed = 1.0 + pm.atk_speed_pct / 100.0;
    s.cast_speed = 1.0 + pm.cast_speed_pct / 100.0;
    s.crit = 5.0 + pm.crit;
    s.crit_mult = 180.0 + pm.crit_mult;
    s.move_speed = gm.speed * (1.0 + pm.move_speed_pct / 100.0);
    s.ailment = 1.0 + pm.ailment_pct / 100.0;
    s.aura_effect = 1.0 + pm.aura_effect_pct / 100.0;

    // --- auras, scaled by aura effect ---
    let ae = s.aura_effect;
    for (i, id) in AURA_ORDER.iter().enumerate() {
        if !p.auras[i] {
            continue;
        }
        let def = aura(*id);
        let lv = p.aura_gems[i].max(1) as f32;
        // an aura gem gets stronger as it levels, like every other gem
        let k = ae * (1.0 + 0.12 * (lv - 1.0));
        s.reserved += def.reserve;
        match id {
            AuraId::Hatred => {
                s.cold *= 1.0 + 0.40 * k;
                s.added_cold += 0.25 * k;
            }
            AuraId::Anger => {
                s.fire *= 1.0 + 0.40 * k;
                s.added_fire += 0.25 * k;
            }
            AuraId::Wrath => {
                s.light *= 1.0 + 0.40 * k;
                s.added_light += 0.25 * k;
            }
            AuraId::Determination => s.armour += 320.0 * k,
            AuraId::Grace => s.evasion += 380.0 * k,
            AuraId::Discipline => {
                s.es += 150.0 * k;
                s.es_regen += 30.0 * k;
            }
            AuraId::Haste => {
                s.atk_speed *= 1.0 + 0.15 * k;
                s.cast_speed *= 1.0 + 0.15 * k;
                s.move_speed *= 1.0 + 0.12 * k;
            }
            AuraId::Clarity => s.mana_regen += 5.0 * k,
            AuraId::Vitality => s.life_regen += 5.0 * k,
            AuraId::Precision => {
                s.crit += 4.0 * k;
                s.attack *= 1.0 + 0.10 * k;
            }
            AuraId::Malevolence => {
                s.ailment *= 1.0 + 0.40 * k;
                s.life_regen += 2.0 * k;
            }
            AuraId::PurityOfElements => s.resist += 25.0 * k,
            AuraId::Zealotry => {
                s.spell *= 1.0 + 0.30 * k;
                s.crit += 2.0 * k;
            }
            AuraId::HeraldOfAsh => {
                s.added_fire += 0.20 * k;
                s.fire *= 1.0 + 0.10 * k;
            }
            AuraId::HeraldOfIce => {
                s.added_cold += 0.15 * k;
                s.cold *= 1.0 + 0.10 * k;
            }
            AuraId::HeraldOfThunder => {
                s.added_light += 0.15 * k;
                s.light *= 1.0 + 0.10 * k;
            }
            AuraId::RighteousFire => {
                s.fire *= 1.0 + 0.50 * k;
                s.spell *= 1.0 + 0.20 * k;
                // it is burning you too
                s.life_degen += s.life * 0.035;
            }
        }
    }
    s.reserved = s.reserved.min(0.9);
    s.mana_unreserved = (s.mana * (1.0 - s.reserved)).round().max(1.0);
    s.resist = s.resist.min(75.0);
    s
}

/// How much of a hit actually lands on the exile. Armour blunts it the way PoE
/// does (diminishing against big hits), resistance flattens the elemental part,
/// and evasion is rolled by the caller.
pub fn mitigate(s: &Stats, raw: f32) -> f32 {
    let red = (s.armour / (s.armour + 11.0 * raw.max(1.0))).min(0.85);
    let after_armour = raw * (1.0 - red);
    after_armour * (1.0 - s.resist / 100.0)
}

/// Chance for an incoming hit to miss entirely, from evasion.
pub fn evade_chance(s: &Stats, level: u32) -> f32 {
    let acc = 220.0 + level as f32 * 24.0;
    (s.evasion / (s.evasion + acc)).min(0.7)
}

// ---------------------------------------------------------------------------
// what the P panel prints
// ---------------------------------------------------------------------------

/// What one hit of a gem lands for on average, and the damage per second that
/// follows from landing it as often as the gem allows. A gem that hits several
/// times per use (a fan of knives, a volley of arrows) says so in `hits`, and
/// only the DPS counts them all — the average hit is still one hit.
pub fn skill_dps(p: &Player, id: GemId, lvl: u32) -> (f32, f32) {
    let d = gem(id);
    let s = &p.stats;
    let base = if id == GemId::Strike {
        item(p.eq.weapon).dmg
    } else {
        d.base
    };
    let scaled = base
        * (1.0 + 0.18 * (lvl.max(1) as f32 - 1.0))
        * (1.0 + 0.07 * (p.level as f32 - 1.0))
        * skill_mult(s, d);
    let added = scaled * (s.added_fire + s.added_cold + s.added_light);
    let hit = scaled + added;
    let crit = (s.crit / 100.0).min(0.95);
    let avg = hit * (1.0 - crit) + hit * crit * (s.crit_mult / 100.0);
    // one use costs the cast time (sped up by attack/cast speed) or the
    // cooldown, whichever gates it
    let speed = if d.spell { s.cast_speed } else { s.atk_speed };
    let cycle = (d.ct / speed).max(d.cd).max(0.08);
    (avg, avg * d.hits as f32 / cycle)
}
