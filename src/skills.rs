// ---------------------------------------------------------------------------
// skills.rs — skill gems (Path of Exile inspired), aura gems, projectiles,
// damage, status ailments (ignite / chill / shock) and the loot drop pool.
//
// Two kinds of gem live here. An *active* gem is something you press: it costs
// mana, plays an animation and does damage. A *passive* gem is an aura — you
// socket it, switch it on, it holds a slice of your mana forever and changes
// what you are for as long as it runs.
// ---------------------------------------------------------------------------

use crate::entities::kill_monster;
use crate::items::*;
use crate::sfx::SfxId;
use crate::sprites::{AnimId, DecalKind, FxKind};
use crate::state::*;
use crate::stats::Stats;
use crate::util::*;
use crate::world::blocked;
use std::sync::OnceLock;

// ===========================================================================
// active gems
// ===========================================================================

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GemId {
    Strike,
    // -- attacks --
    Cleave,
    DoubleStrike,
    MoltenStrike,
    LightningStrike,
    GlacialHammer,
    InfernalBlow,
    Cyclone,
    FlickerStrike,
    SplitArrow,
    RainOfArrows,
    // -- slams --
    GroundSlam,
    Sunder,
    Earthshatter,
    TectonicSlam,
    IceCrash,
    LeapSlam,
    // -- fire --
    Fireball,
    Firestorm,
    // -- cold --
    Frostbolt,
    IceNova,
    FreezingPulse,
    FrostBomb,
    Vortex,
    // -- lightning --
    Arc,
    Spark,
    BallLightning,
    StormCall,
    Discharge,
    // -- physical spells --
    Knives,
    Bladefall,
    BladeVortex,
}

pub const NGEMS: usize = 32;

pub const GEM_ORDER: [GemId; NGEMS] = [
    GemId::Strike,
    GemId::Cleave,
    GemId::DoubleStrike,
    GemId::MoltenStrike,
    GemId::LightningStrike,
    GemId::GlacialHammer,
    GemId::InfernalBlow,
    GemId::Cyclone,
    GemId::FlickerStrike,
    GemId::SplitArrow,
    GemId::RainOfArrows,
    GemId::GroundSlam,
    GemId::Sunder,
    GemId::Earthshatter,
    GemId::TectonicSlam,
    GemId::IceCrash,
    GemId::LeapSlam,
    GemId::Fireball,
    GemId::Firestorm,
    GemId::Frostbolt,
    GemId::IceNova,
    GemId::FreezingPulse,
    GemId::FrostBomb,
    GemId::Vortex,
    GemId::Arc,
    GemId::Spark,
    GemId::BallLightning,
    GemId::StormCall,
    GemId::Discharge,
    GemId::Knives,
    GemId::Bladefall,
    GemId::BladeVortex,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DType {
    Phys,
    Fire,
    Cold,
    Lightning,
}

impl DType {
    pub fn name(self) -> &'static str {
        match self {
            DType::Phys => "PHYSICAL",
            DType::Fire => "FIRE",
            DType::Cold => "COLD",
            DType::Lightning => "LIGHTNING",
        }
    }
}

pub struct GemDef {
    pub key: &'static str,
    pub name: &'static str,
    pub color: Rgba,
    pub mana: f32,
    pub ct: f32,
    pub cd: f32,
    pub anim: AnimId,
    pub hit_frac: f32,
    pub no_drop: bool,
    /// what the gem does, in one sentence, for the gem library
    pub desc: &'static str,
    pub dtype: DType,
    /// spells scale with spell damage; everything else with attack damage
    pub spell: bool,
    pub area: bool,
    pub projectile: bool,
    /// slams drive a weapon into the ground — they play the slam animation and
    /// scale with slam damage
    pub slam: bool,
    /// representative base damage, for the character sheet's DPS estimate
    pub base: f32,
    /// how many times one use lands, for the same estimate
    pub hits: u32,
}

/// Build one gem. `flags` is a terse spelling of the tags a gem carries:
/// `s` spell, `a` area, `p` projectile, `l` slam, `n` never drops.
#[allow(clippy::too_many_arguments)]
fn g(
    key: &'static str,
    name: &'static str,
    color: Rgba,
    mana: f32,
    ct: f32,
    cd: f32,
    anim: AnimId,
    hit_frac: f32,
    dtype: DType,
    base: f32,
    hits: u32,
    flags: &str,
    desc: &'static str,
) -> GemDef {
    GemDef {
        key,
        name,
        color,
        mana,
        ct,
        cd,
        anim,
        hit_frac,
        no_drop: flags.contains('n'),
        desc,
        dtype,
        spell: flags.contains('s'),
        area: flags.contains('a'),
        projectile: flags.contains('p'),
        slam: flags.contains('l'),
        base,
        hits,
    }
}

static GEMS: OnceLock<Vec<GemDef>> = OnceLock::new();

pub fn gems() -> &'static Vec<GemDef> {
    GEMS.get_or_init(build_gems)
}

fn build_gems() -> Vec<GemDef> {
    use AnimId::{Cast, Leap, Melee, Slam};
    use DType::{Cold, Fire, Lightning, Phys};
    vec![
        g("strike", "DEFAULT ATTACK", hex("#c8cdd6"), 0.0, 0.34, 0.05, Melee, 0.50, Phys, 13.0, 1, "n",
          "A RELIABLE SWING OF WHATEVER IS IN YOUR HANDS. THE WEAPON DECIDES THE ARC, THE WEIGHT AND THE REACH."),

        // ---- attacks ------------------------------------------------------
        g("cleave", "CLEAVE", hex("#d8a06a"), 6.0, 0.40, 0.12, Melee, 0.50, Phys, 17.0, 2, "a",
          "TWO SWEEPING CUTS THROUGH A WIDE ARC IN FRONT OF YOU. HITS EVERYTHING THE SWING TOUCHES."),
        g("doublestrike", "DOUBLE STRIKE", hex("#e0c8a0"), 5.0, 0.26, 0.06, Melee, 0.45, Phys, 12.0, 2, "",
          "TWO FAST STABS AT ONE FOE. CHEAP, RELENTLESS, AND VERY HAPPY TO CRIT."),
        g("moltenstrike", "MOLTEN STRIKE", hex("#ff7a3c"), 9.0, 0.42, 0.15, Melee, 0.50, Fire, 14.0, 4, "p",
          "A BURNING SWING THAT SPITS FOUR BALLS OF MAGMA OUT OF THE WOUND. THE BALLS EXPLODE WHERE THEY LAND."),
        g("lightningstrike", "LIGHTNING STRIKE", hex("#ffe66a"), 9.0, 0.36, 0.12, Melee, 0.50, Lightning, 13.0, 3, "p",
          "CHARGES THE SWING AND THROWS THREE BOLTS OF LIGHTNING OUT ALONG IT. THE BOLTS PIERCE AND SHOCK."),
        g("glacialhammer", "GLACIAL HAMMER", hex("#8ae8ff"), 11.0, 0.52, 0.30, Slam, 0.60, Cold, 34.0, 1, "l",
          "A HAMMER BLOW THAT DRIVES THE COLD INTO THE GROUND. HEAVY, SLOW, AND CHILLS EVERYTHING IT TOUCHES."),
        g("infernalblow", "INFERNAL BLOW", hex("#ff5a2a"), 12.0, 0.54, 0.35, Slam, 0.60, Fire, 32.0, 1, "la",
          "A BURNING SLAM THAT PACKS THE CORPSE WITH FIRE. WHAT YOU KILL WITH IT DETONATES."),
        g("cyclone", "CYCLONE", hex("#c8b8a0"), 14.0, 0.30, 0.90, Melee, 0.20, Phys, 9.0, 5, "a",
          "SPIN THROUGH THE PACK, CUTTING EVERYTHING WITHIN REACH. YOU MOVE FASTER WHILE THE SPIN LASTS."),
        g("flickerstrike", "FLICKER STRIKE", hex("#b06bff"), 10.0, 0.22, 0.50, Leap, 0.30, Phys, 26.0, 1, "",
          "VANISH AND REAPPEAR BESIDE A FOE MID-SWING. TELEPORTS TO THE NEAREST ENEMY AND STRIKES."),
        g("splitarrow", "SPLIT ARROW", hex("#a8d86a"), 9.0, 0.40, 0.15, Melee, 0.50, Phys, 9.0, 5, "p",
          "FIRES FIVE ARROWS IN A SPREAD. WORKS WITH ANY WEAPON - WHAT YOU HOLD ONLY DECIDES HOW HARD THEY HIT."),
        g("rainofarrows", "RAIN OF ARROWS", hex("#8ac86a"), 16.0, 0.50, 1.40, Melee, 0.45, Phys, 10.0, 8, "pa",
          "LOOSES A VOLLEY HIGH INTO THE AIR THAT FALLS ACROSS A WIDE CIRCLE A MOMENT LATER."),

        // ---- slams --------------------------------------------------------
        g("groundslam", "GROUND SLAM", hex("#e0784a"), 10.0, 0.55, 0.55, Slam, 0.58, Phys, 30.0, 1, "la",
          "DRIVE YOUR WEAPON INTO THE EARTH AND SEND A WAVE OF BROKEN GROUND OUT IN A CONE. KNOCKS BACK AND STUNS."),
        g("sunder", "SUNDER", hex("#e8a86a"), 14.0, 0.62, 0.75, Slam, 0.60, Phys, 26.0, 3, "la",
          "SPLIT THE GROUND AHEAD OF YOU. THE FRACTURE RUNS FORWARD IN THREE GROWING STEPS, EACH ONE ERUPTING."),
        g("earthshatter", "EARTHSHATTER", hex("#c89a5a"), 15.0, 0.62, 0.90, Slam, 0.60, Phys, 22.0, 5, "la",
          "SLAM THE GROUND SO HARD THAT SPIKES OF ROCK ERUPT OUT OF IT IN A FAN. ANYTHING STANDING THERE IS IMPALED."),
        g("tectonicslam", "TECTONIC SLAM", hex("#ff9a4a"), 16.0, 0.60, 0.85, Slam, 0.60, Fire, 25.0, 4, "la",
          "A SLAM THAT TEARS FOUR BURNING FISSURES OUT OF THE GROUND AROUND YOU. THE FISSURES IGNITE."),
        g("icecrash", "ICE CRASH", hex("#7ad8ff"), 17.0, 0.62, 0.95, Slam, 0.60, Cold, 28.0, 3, "la",
          "A SLAM OF SHATTERING COLD THAT LANDS IN THREE RINGS, EACH WIDER AND COLDER THAN THE LAST."),
        g("leapslam", "LEAP SLAM", hex("#d86a3c"), 13.0, 0.45, 1.10, Leap, 0.45, Phys, 34.0, 1, "la",
          "LEAP THROUGH THE AIR AND COME DOWN WEAPON-FIRST WHERE YOU AIMED. THE LANDING SHAKES THE GROUND."),

        // ---- fire ---------------------------------------------------------
        g("fireball", "FIREBALL", hex("#ff6a3c"), 12.0, 0.42, 0.10, Cast, 0.60, Fire, 20.0, 1, "spa",
          "HURLS AN EXPLODING ORB OF FLAME. THE BLAST IGNITES EVERYTHING CAUGHT IN IT."),
        g("firestorm", "FIRESTORM", hex("#ff8a2a"), 22.0, 0.60, 3.60, Cast, 0.60, Fire, 13.0, 12, "sa",
          "CALLS A RAIN OF METEORS DOWN ON THE GROUND YOU PICKED. THEY FALL FOR TWO FULL SECONDS."),

        // ---- cold ---------------------------------------------------------
        g("frostbolt", "FROSTBOLT", hex("#6ad8ff"), 9.0, 0.38, 0.12, Cast, 0.60, Cold, 15.0, 1, "sp",
          "A SLOW SHARD OF ICE THAT PIERCES EVERYTHING IN ITS PATH AND CHILLS IT."),
        g("icenova", "ICE NOVA", hex("#8ae8ff"), 15.0, 0.50, 1.10, Cast, 0.55, Cold, 19.0, 1, "sa",
          "A RING OF FROST ERUPTS OUT OF YOU, CHILLING EVERYTHING IT PASSES THROUGH."),
        g("freezingpulse", "FREEZING PULSE", hex("#a0e8ff"), 12.0, 0.34, 0.20, Cast, 0.50, Cold, 11.0, 5, "sp",
          "A CONE OF SHATTERING SHARDS THAT LOSE THEIR BITE WITH DISTANCE. DEVASTATING UP CLOSE."),
        g("frostbomb", "FROST BOMB", hex("#6ac8e8"), 14.0, 0.40, 2.20, Cast, 0.50, Cold, 46.0, 1, "sa",
          "PLANTS A CRYSTAL THAT DRINKS THE HEAT OUT OF THE AIR AND THEN DETONATES. HEAVY DAMAGE, LONG CHILL."),
        g("vortex", "VORTEX", hex("#5ab8ff"), 16.0, 0.36, 1.40, Cast, 0.50, Cold, 21.0, 2, "sa",
          "AN IMPLOSION OF COLD AT YOUR FEET THAT LEAVES CHILLED GROUND BEHIND, SLOWING WHATEVER WALKS ON IT."),

        // ---- lightning ------------------------------------------------------
        g("arc", "ARC", hex("#ffe66a"), 11.0, 0.40, 0.15, Cast, 0.55, Lightning, 13.0, 1, "s",
          "LIGHTNING THAT LEAPS FROM FOE TO FOE, UP TO FIVE TIMES, SHOCKING EACH ONE IT TOUCHES."),
        g("spark", "SPARK", hex("#fff06a"), 10.0, 0.34, 0.18, Cast, 0.50, Lightning, 8.0, 5, "sp",
          "THROWS FIVE ERRATIC SPARKS THAT SKITTER OFF IN THEIR OWN DIRECTIONS AND LINGER."),
        g("balllightning", "BALL LIGHTNING", hex("#e8e66a"), 17.0, 0.46, 0.80, Cast, 0.55, Lightning, 7.0, 6, "spa",
          "A SLOW ORB THAT DRIFTS THROUGH THE PACK, PULSING LIGHTNING INTO EVERYTHING NEAR IT AS IT GOES."),
        g("stormcall", "STORM CALL", hex("#ffd24a"), 13.0, 0.36, 0.70, Cast, 0.50, Lightning, 40.0, 1, "sa",
          "MARKS A PATCH OF GROUND. A MOMENT LATER THE SKY ANSWERS IT WITH A COLUMN OF LIGHTNING."),
        g("discharge", "DISCHARGE", hex("#fff7a0"), 30.0, 0.55, 2.80, Cast, 0.55, Lightning, 62.0, 1, "sa",
          "DUMPS EVERY CHARGE YOU ARE HOLDING AT ONCE IN A HUGE NOVA OF FIRE, ICE AND LIGHTNING."),

        // ---- physical spells --------------------------------------------------
        g("knives", "ETHEREAL KNIVES", hex("#8ae06a"), 11.0, 0.36, 0.30, Cast, 0.55, Phys, 9.0, 7, "sp",
          "FIRES A FAN OF SEVEN SPECTRAL BLADES THAT PASS THROUGH FLESH AND KEEP GOING."),
        g("bladefall", "BLADEFALL", hex("#a0e08a"), 20.0, 0.46, 1.10, Cast, 0.50, Phys, 12.0, 9, "sa",
          "THREE WAVES OF BLADES FALL OUT OF NOTHING ONTO THE GROUND AHEAD, EACH WAVE WIDER THAN THE LAST."),
        g("bladevortex", "BLADE VORTEX", hex("#b0e07a"), 16.0, 0.40, 0.70, Cast, 0.50, Phys, 8.0, 17, "sa",
          "BLADES ORBIT YOU FOR SIX SECONDS, SHREDDING EVERYTHING THAT COMES CLOSE. RECAST TO REFRESH IT."),
    ]
}

pub fn gem(id: GemId) -> &'static GemDef {
    &gems()[gem_index(id)]
}

pub fn gem_index(id: GemId) -> usize {
    GEM_ORDER.iter().position(|g| *g == id).unwrap()
}

pub fn gem_drop_pool() -> Vec<GemId> {
    GEM_ORDER
        .iter()
        .copied()
        .filter(|g| !gem(*g).no_drop)
        .collect()
}

/// Every gem sprite the game bakes: the active gems first, then the aura gems,
/// so `sheets.gems[NGEMS + aura_index(id)]` is an aura's gem on the ground.
pub fn gem_colors() -> Vec<Rgba> {
    GEM_ORDER
        .iter()
        .map(|g| gem(*g).color)
        .chain(AURA_ORDER.iter().map(|a| aura(*a).color))
        .collect()
}

/// The sprite name of gem sprite `i`, for the exporter.
pub fn gem_sprite_key(i: usize) -> &'static str {
    if i < NGEMS {
        gem(GEM_ORDER[i]).key
    } else {
        aura(AURA_ORDER[i - NGEMS]).key
    }
}

/// The tags line the gem library prints under a name.
pub fn gem_tags(d: &GemDef) -> String {
    let mut t: Vec<&str> = Vec::new();
    t.push(if d.spell { "SPELL" } else { "ATTACK" });
    if d.slam {
        t.push("SLAM");
    }
    if d.area {
        t.push("AREA");
    }
    if d.projectile {
        t.push("PROJECTILE");
    }
    t.push(d.dtype.name());
    t.join(", ")
}

// ===========================================================================
// aura gems — the passive half of the gem library
// ===========================================================================

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AuraId {
    HeraldOfAsh,
    HeraldOfIce,
    HeraldOfThunder,
    Hatred,
    Anger,
    Wrath,
    Determination,
    Grace,
    Discipline,
    Haste,
    Clarity,
    Vitality,
    Precision,
    Malevolence,
    PurityOfElements,
    Zealotry,
    RighteousFire,
}

pub const NAURAS: usize = 17;

pub const AURA_ORDER: [AuraId; NAURAS] = [
    AuraId::HeraldOfAsh,
    AuraId::HeraldOfIce,
    AuraId::HeraldOfThunder,
    AuraId::Hatred,
    AuraId::Anger,
    AuraId::Wrath,
    AuraId::Determination,
    AuraId::Grace,
    AuraId::Discipline,
    AuraId::Haste,
    AuraId::Clarity,
    AuraId::Vitality,
    AuraId::Precision,
    AuraId::Malevolence,
    AuraId::PurityOfElements,
    AuraId::Zealotry,
    AuraId::RighteousFire,
];

pub struct AuraDef {
    pub key: &'static str,
    pub name: &'static str,
    pub color: Rgba,
    /// fraction of maximum mana held for as long as it runs
    pub reserve: f32,
    pub desc: &'static str,
    /// what it grants, spelled out for the library
    pub grants: &'static str,
}

static AURAS: [AuraDef; NAURAS] = [
    AuraDef {
        key: "heraldofash",
        name: "HERALD OF ASH",
        color: hex("#ff7a3c"),
        reserve: 0.25,
        desc: "YOUR HITS CARRY FIRE. WHAT YOU KILL BURSTS INTO FLAME, BURNING EVERYTHING AROUND THE CORPSE.",
        grants: "ADDS FIRE DAMAGE - KILLS EXPLODE IN FIRE",
    },
    AuraDef {
        key: "heraldofice",
        name: "HERALD OF ICE",
        color: hex("#8ae8ff"),
        reserve: 0.25,
        desc: "YOUR HITS CARRY COLD. WHAT YOU KILL SHATTERS, THROWING A NOVA OF ICE OUT OF THE CORPSE.",
        grants: "ADDS COLD DAMAGE - KILLS SHATTER IN A NOVA",
    },
    AuraDef {
        key: "heraldofthunder",
        name: "HERALD OF THUNDER",
        color: hex("#ffe66a"),
        reserve: 0.25,
        desc: "A STORM FOLLOWS YOU. YOUR HITS CARRY LIGHTNING, AND BOLTS FALL ON FOES NEAR THE ONE YOU STRUCK.",
        grants: "ADDS LIGHTNING DAMAGE - BOLTS STRIKE NEARBY FOES",
    },
    AuraDef {
        key: "hatred",
        name: "HATRED",
        color: hex("#6ad8ff"),
        reserve: 0.50,
        desc: "A COLD FURY THAT FREEZES THE AIR AROUND YOU AND PUTS ICE BEHIND EVERY BLOW.",
        grants: "+40% COLD DAMAGE - ADDS COLD DAMAGE",
    },
    AuraDef {
        key: "anger",
        name: "ANGER",
        color: hex("#ff6a3c"),
        reserve: 0.50,
        desc: "A RAGE THAT WILL NOT COOL. EVERYTHING YOU HIT IS HIT BY FIRE AS WELL.",
        grants: "+40% FIRE DAMAGE - ADDS FIRE DAMAGE",
    },
    AuraDef {
        key: "wrath",
        name: "WRATH",
        color: hex("#ffe66a"),
        reserve: 0.50,
        desc: "THE AIR AROUND YOU CRACKLES. LIGHTNING RIDES ON EVERY HIT YOU LAND.",
        grants: "+40% LIGHTNING DAMAGE - ADDS LIGHTNING DAMAGE",
    },
    AuraDef {
        key: "determination",
        name: "DETERMINATION",
        color: hex("#c8c0a8"),
        reserve: 0.50,
        desc: "YOU SET YOUR FEET AND REFUSE TO FALL. BLOWS THAT WOULD BREAK YOU GLANCE OFF INSTEAD.",
        grants: "+320 ARMOUR",
    },
    AuraDef {
        key: "grace",
        name: "GRACE",
        color: hex("#6ada78"),
        reserve: 0.50,
        desc: "YOU ARE NEVER QUITE WHERE THE BLOW LANDS. MOST OF WHAT IS AIMED AT YOU SIMPLY MISSES.",
        grants: "+380 EVASION",
    },
    AuraDef {
        key: "discipline",
        name: "DISCIPLINE",
        color: hex("#6aa8ff"),
        reserve: 0.35,
        desc: "A SHELL OF ORDERED FORCE AROUND YOU THAT TAKES THE HIT BEFORE YOUR FLESH DOES, AND KNITS ITSELF BACK.",
        grants: "+150 ENERGY SHIELD - FASTER RECHARGE",
    },
    AuraDef {
        key: "haste",
        name: "HASTE",
        color: hex("#a0e8c8"),
        reserve: 0.35,
        desc: "EVERYTHING YOU DO HAPPENS SOONER. YOU SWING, CAST AND RUN FASTER THAN YOU SHOULD BE ABLE TO.",
        grants: "+15% ATTACK AND CAST SPEED - +12% MOVEMENT SPEED",
    },
    AuraDef {
        key: "clarity",
        name: "CLARITY",
        color: hex("#8ac8ff"),
        reserve: 0.20,
        desc: "A QUIET IN YOUR HEAD THAT LETS THE MANA COME BACK FASTER THAN YOU SPEND IT.",
        grants: "+5 MANA REGENERATED PER SECOND",
    },
    AuraDef {
        key: "vitality",
        name: "VITALITY",
        color: hex("#e05a5a"),
        reserve: 0.20,
        desc: "WOUNDS CLOSE WHILE YOU ARE STILL FIGHTING. NOT FAST, BUT IT NEVER STOPS.",
        grants: "+5 LIFE REGENERATED PER SECOND",
    },
    AuraDef {
        key: "precision",
        name: "PRECISION",
        color: hex("#e8e0c8"),
        reserve: 0.25,
        desc: "YOU SEE THE GAP IN THE GUARD BEFORE IT OPENS, AND PUT THE POINT THROUGH IT.",
        grants: "+4% CRITICAL CHANCE - +10% ATTACK DAMAGE",
    },
    AuraDef {
        key: "malevolence",
        name: "MALEVOLENCE",
        color: hex("#c86bff"),
        reserve: 0.35,
        desc: "THE HARM YOU DO LINGERS. BURNS BURN LONGER, CHILLS BITE DEEPER, SHOCKS RUN FURTHER.",
        grants: "+40% AILMENT EFFECT - +2 LIFE REGENERATED PER SECOND",
    },
    AuraDef {
        key: "purityofelements",
        name: "PURITY OF ELEMENTS",
        color: hex("#c8b98a"),
        reserve: 0.35,
        desc: "FIRE, ICE AND LIGHTNING ALL FIND YOU HARDER TO ARGUE WITH.",
        grants: "+25% ELEMENTAL RESISTANCE",
    },
    AuraDef {
        key: "zealotry",
        name: "ZEALOTRY",
        color: hex("#e8d8ff"),
        reserve: 0.50,
        desc: "CONVICTION SHARPENED INTO A WEAPON. YOUR SPELLS LAND HARDER AND FIND THE WEAK POINT MORE OFTEN.",
        grants: "+30% SPELL DAMAGE - +2% CRITICAL CHANCE",
    },
    AuraDef {
        key: "righteousfire",
        name: "RIGHTEOUS FIRE",
        color: hex("#ff9a2a"),
        reserve: 0.15,
        desc: "YOU SET YOURSELF ALIGHT. EVERYTHING NEAR YOU BURNS — INCLUDING YOU. THE FIRE NEVER GOES OUT.",
        grants: "BURNS NEARBY FOES - +50% FIRE DAMAGE - BURNS YOUR OWN LIFE",
    },
];

pub fn aura(id: AuraId) -> &'static AuraDef {
    &AURAS[aura_index(id)]
}

pub fn aura_index(id: AuraId) -> usize {
    AURA_ORDER.iter().position(|a| *a == id).unwrap()
}

// ===========================================================================
// damage scaling
// ===========================================================================

/// Everything that multiplies a gem: attack-or-spell, its element, and the
/// tags it carries.
pub fn skill_mult(s: &Stats, d: &GemDef) -> f32 {
    let mut m = if d.spell { s.spell } else { s.attack };
    m *= match d.dtype {
        DType::Phys => s.phys,
        DType::Fire => s.fire,
        DType::Cold => s.cold,
        DType::Lightning => s.light,
    };
    if d.area {
        m *= s.area;
    }
    if d.projectile {
        m *= s.proj;
    }
    if d.slam {
        m *= s.slam;
    }
    m
}

pub fn gem_dmg(game: &Game, id: GemId, base: f32, lvl: u32) -> f32 {
    let d = gem(id);
    let s = &game.player.stats;
    let raw = base
        * (1.0 + 0.18 * (lvl.max(1) as f32 - 1.0))
        * (1.0 + 0.07 * (game.player.level as f32 - 1.0))
        * skill_mult(s, d);
    raw * (1.0 + s.added_fire + s.added_cold + s.added_light)
}

/// weapon attacks scale off the weapon's own damage number
pub fn wpn_dmg(game: &Game, w: &Item, id: GemId, lvl: u32) -> f32 {
    gem_dmg(game, id, w.dmg, lvl)
}

/// how long one use of a gem takes, once haste and attack speed are in
pub fn cast_time(s: &Stats, d: &GemDef) -> f32 {
    let speed = if d.spell { s.cast_speed } else { s.atk_speed };
    (d.ct / speed.max(0.2)).max(0.06)
}

// ===========================================================================
// combat helpers
// ===========================================================================

#[derive(Clone, Copy, Default)]
pub struct HitOpts {
    pub chill: f32,
    pub shock: f32,
    pub ignite: f32,
    pub stun: f32,
    pub knock: f32,
    pub knock_vec: Option<(f32, f32)>,
    pub hit_fx: Option<FxKind>,
    /// suppress the herald-of-thunder follow-up, so heralds cannot chain
    pub no_herald: bool,
}

pub fn melee_cone(
    game: &mut Game,
    ax: f32,
    ay: f32,
    range: f32,
    half_arc: f32,
    dmg: f32,
    opts: HitOpts,
) {
    let (px, py) = (game.player.x, game.player.y);
    let a0 = (ay - py).atan2(ax - px);
    let mut hit_any = false;
    for mi in 0..game.monsters.len() {
        let m = &game.monsters[mi];
        if m.dying >= 0.0 {
            continue;
        }
        let d = dist(px, py, m.x, m.y);
        if d > range + m.size {
            continue;
        }
        let am = (m.y - py).atan2(m.x - px);
        if ang_diff(am, a0).abs() > half_arc {
            continue;
        }
        hit_monster(game, mi, dmg, opts);
        hit_any = true;
    }
    if hit_any {
        game.sfx(SfxId::Hit);
    }
}

pub fn aoe_monsters(game: &mut Game, x: f32, y: f32, r: f32, dmg: f32, opts: HitOpts) {
    for mi in 0..game.monsters.len() {
        let m = &game.monsters[mi];
        if m.dying >= 0.0 {
            continue;
        }
        if dist(x, y, m.x, m.y) <= r + m.size {
            let mut o = opts;
            if opts.knock != 0.0 {
                let nv = norm(m.x - x, m.y - y);
                o.knock_vec = Some((nv.0 * opts.knock, nv.1 * opts.knock));
            }
            hit_monster(game, mi, dmg, o);
        }
    }
}

/// A cone of damage centred on the player — what every slam sends out.
pub fn cone_monsters(
    game: &mut Game,
    x: f32,
    y: f32,
    ang: f32,
    range: f32,
    half_arc: f32,
    dmg: f32,
    opts: HitOpts,
) {
    for mi in 0..game.monsters.len() {
        let (mx, my, msize, dying) = {
            let m = &game.monsters[mi];
            (m.x, m.y, m.size, m.dying)
        };
        if dying >= 0.0 {
            continue;
        }
        if dist(x, y, mx, my) > range + msize {
            continue;
        }
        let am = (my - y).atan2(mx - x);
        if ang_diff(am, ang).abs() > half_arc {
            continue;
        }
        let mut o = opts;
        if opts.knock != 0.0 {
            let nv = norm(mx - x, my - y);
            o.knock_vec = Some((nv.0 * opts.knock, nv.1 * opts.knock));
        }
        hit_monster(game, mi, dmg, o);
    }
}

pub fn fireball_boom(game: &mut Game, x: f32, y: f32, dmg: f32, r: f32) {
    game.sfx(SfxId::Explosion);
    game.add_fx(FxKind::Explosion, x, y, 4.0);
    game.add_decal(DecalKind::Scorch, x, y, 20.0);
    let ign = dmg * 0.25 * game.player.stats.ailment;
    aoe_monsters(
        game,
        x,
        y,
        r,
        dmg,
        HitOpts {
            ignite: ign,
            ..Default::default()
        },
    );
    game.fx_light(x, y, 60.0, rgba(255, 150, 60, 0.8), 0.35);
    game.shake(2.5);
}

pub fn hit_monster(game: &mut Game, mi: usize, mut dmg: f32, opts: HitOpts) {
    if game.monsters[mi].dying >= 0.0 {
        return;
    }
    let (crit_chance, crit_mult, ail) = {
        let s = &game.player.stats;
        (s.crit / 100.0, s.crit_mult / 100.0, s.ailment)
    };
    let crit = game.rng.chance(crit_chance);
    if game.monsters[mi].shock > 0.0 {
        dmg *= 1.35;
    }
    if crit {
        dmg *= crit_mult;
    }
    let dmg = dmg.round().max(1.0);
    let (mx, my) = {
        let m = &mut game.monsters[mi];
        m.hp -= dmg;
        m.flash = 0.13;
        m.aggroed = true;
        if opts.chill > 0.0 {
            m.chill = m.chill.max(opts.chill * ail);
        }
        if opts.shock > 0.0 {
            m.shock = m.shock.max(opts.shock * ail);
        }
        if opts.ignite > 0.0 {
            m.ignite = 2.5 * ail;
            m.ignite_dps = opts.ignite;
        }
        if opts.stun > 0.0 {
            m.stun = m.stun.max(opts.stun);
        }
        (m.x, m.y)
    };
    game.add_text(
        mx,
        my,
        format!("{}", dmg as i32),
        if crit { hex("#ffd24a") } else { hex("#e8e0c8") },
        crit,
    );
    let jx = game.rng.range(-0.15, 0.15);
    let jy = game.rng.range(-0.15, 0.15);
    game.add_fx(opts.hit_fx.unwrap_or(FxKind::Blood), mx + jx, my + jy, 12.0);
    if let Some(kv) = opts.knock_vec {
        let m = &mut game.monsters[mi];
        m.kx += kv.0 * 3.0;
        m.ky += kv.1 * 3.0;
    } else if opts.knock != 0.0 {
        let nv = norm(mx - game.player.x, my - game.player.y);
        let m = &mut game.monsters[mi];
        m.kx += nv.0 * opts.knock * 3.0;
        m.ky += nv.1 * opts.knock * 3.0;
    }

    // Herald of Thunder: a bolt falls on someone standing near the one you hit
    if !opts.no_herald
        && game.player.auras[aura_index(AuraId::HeraldOfThunder)]
        && game.player.herald_cd <= 0.0
    {
        game.player.herald_cd = 0.55;
        herald_thunder_bolt(game, mx, my);
    }

    if game.monsters[mi].hp <= 0.0 {
        kill_monster(game, mi);
    }
}

/// The follow-up bolt Herald of Thunder drops on a neighbour of the struck foe.
pub fn herald_thunder_bolt(game: &mut Game, x: f32, y: f32) {
    let mut best: Option<(f32, f32)> = None;
    let mut bd = 5.0f32;
    for m in &game.monsters {
        if m.dying >= 0.0 {
            continue;
        }
        let d = dist(x, y, m.x, m.y);
        if d > 0.4 && d < bd {
            bd = d;
            best = Some((m.x, m.y));
        }
    }
    let (bx, by) = best.unwrap_or((x, y));
    let lvl = game.player.aura_gems[aura_index(AuraId::HeraldOfThunder)].max(1);
    let dmg = 8.0
        * (1.0 + 0.14 * (lvl as f32 - 1.0))
        * (1.0 + 0.07 * (game.player.level as f32 - 1.0))
        * game.player.stats.light
        * game.player.stats.aura_effect;
    game.sfx(SfxId::Arc);
    game.effects.push(Effect::Bolt {
        x: bx,
        y: by,
        t: 0.0,
        ttl: 0.22,
        col: hex("#ffe66a"),
    });
    aoe_monsters(
        game,
        bx,
        by,
        0.9,
        dmg,
        HitOpts {
            shock: 2.0,
            hit_fx: Some(FxKind::ShockSpark),
            no_herald: true,
            ..Default::default()
        },
    );
    game.fx_light(bx, by, 40.0, rgba(255, 235, 130, 0.6), 0.2);
}

// ===========================================================================
// projectiles
// ===========================================================================

pub struct ProjSpawn {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
    pub ttl: f32,
    pub dmg: f32,
    pub pierce: i32,
    pub friendly: bool,
    pub kind: ProjKind,
    pub light: Option<Rgba>,
    pub chill: f32,
    pub shock: f32,
    pub ignite: f32,
    pub hit_fx: Option<FxKind>,
    pub boom: Option<(f32, f32)>,
    /// wobbles its heading as it flies — spark
    pub erratic: f32,
    /// damages everything near it on a timer instead of on contact — ball lightning
    pub pulse: Option<(f32, f32)>,
    /// loses damage with distance travelled — freezing pulse
    pub falloff: f32,
}

impl Default for ProjSpawn {
    fn default() -> Self {
        ProjSpawn {
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            r: 0.25,
            ttl: 1.5,
            dmg: 0.0,
            pierce: 0,
            friendly: true,
            kind: ProjKind::Arrow,
            light: None,
            chill: 0.0,
            shock: 0.0,
            ignite: 0.0,
            hit_fx: None,
            boom: None,
            erratic: 0.0,
            pulse: None,
            falloff: 0.0,
        }
    }
}

pub fn spawn_proj(game: &mut Game, o: ProjSpawn) {
    game.projectiles.push(Projectile {
        x: o.x,
        y: o.y,
        vx: o.vx,
        vy: o.vy,
        r: o.r,
        t: 0.0,
        ttl: o.ttl,
        dmg: o.dmg,
        pierce: o.pierce,
        friendly: o.friendly,
        kind: o.kind,
        light: o.light,
        chill: o.chill,
        shock: o.shock,
        ignite: o.ignite,
        hit_fx: o.hit_fx,
        boom: o.boom,
        erratic: o.erratic,
        pulse: o.pulse,
        pulse_at: o.pulse.map(|p| p.0).unwrap_or(0.0),
        falloff: o.falloff,
        hit_set: Vec::new(),
    });
}

pub fn update_projectiles(game: &mut Game, dt: f32) {
    let mut i = game.projectiles.len();
    while i > 0 {
        i -= 1;
        // erratic projectiles bend their heading a little every frame
        let wobble = game.projectiles[i].erratic;
        if wobble > 0.0 {
            let turn = game.rng.range(-wobble, wobble) * dt;
            let p = &mut game.projectiles[i];
            let (c, s) = (turn.cos(), turn.sin());
            let (vx, vy) = (p.vx, p.vy);
            p.vx = vx * c - vy * s;
            p.vy = vx * s + vy * c;
        }
        let (px, py, pt, pttl, pr, friendly, chill, shock, ignite, hit_fx, boom, falloff) = {
            let p = &mut game.projectiles[i];
            p.t += dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            (
                p.x, p.y, p.t, p.ttl, p.r, p.friendly, p.chill, p.shock, p.ignite, p.hit_fx, p.boom,
                p.falloff,
            )
        };
        // damage falls off over the projectile's life, for freezing pulse
        let pdmg = {
            let p = &game.projectiles[i];
            if falloff > 0.0 {
                p.dmg * lerp(1.0, falloff, clamp01(pt / pttl))
            } else {
                p.dmg
            }
        };
        let mut dead = false;

        // a pulsing orb hurts what is near it rather than what it touches
        if let Some((period, radius)) = game.projectiles[i].pulse {
            if pt >= game.projectiles[i].pulse_at {
                game.projectiles[i].pulse_at = pt + period;
                game.sfx(SfxId::Arc);
                aoe_monsters(
                    game,
                    px,
                    py,
                    radius,
                    pdmg,
                    HitOpts {
                        shock,
                        chill,
                        ignite,
                        hit_fx,
                        ..Default::default()
                    },
                );
                game.fx_light(px, py, 44.0, rgba(255, 240, 150, 0.5), 0.12);
            }
        }

        // expired, or buried in a prop: either way a fireball goes off
        if pt >= pttl || blocked(&game.world, px, py, 0.05) {
            if let Some((d, r)) = boom {
                fireball_boom(game, px, py, d, r);
            }
            dead = true;
        } else if friendly && game.projectiles[i].pulse.is_none() {
            for mi in 0..game.monsters.len() {
                let (m_dying, m_id, m_x, m_y, m_size) = {
                    let m = &game.monsters[mi];
                    (m.dying, m.id, m.x, m.y, m.size)
                };
                if m_dying >= 0.0 || game.projectiles[i].hit_set.contains(&m_id) {
                    continue;
                }
                if dist(px, py, m_x, m_y) < pr + m_size {
                    game.projectiles[i].hit_set.push(m_id);
                    hit_monster(
                        game,
                        mi,
                        pdmg,
                        HitOpts {
                            chill,
                            shock,
                            ignite,
                            hit_fx,
                            ..Default::default()
                        },
                    );
                    if let Some((d, r)) = boom {
                        fireball_boom(game, px, py, d, r);
                        dead = true;
                        break;
                    }
                    if game.projectiles[i].pierce > 0 {
                        game.projectiles[i].pierce -= 1;
                    } else {
                        dead = true;
                        break;
                    }
                }
            }
        } else if !friendly {
            let pl = &game.player;
            if pl.hp > 0.0 && dist(px, py, pl.x, pl.y) < pr + pl.r {
                crate::entities::damage_player(game, pdmg);
                dead = true;
            }
        }
        if dead {
            game.projectiles.remove(i);
        }
    }
}

// ===========================================================================
// effects list
// ===========================================================================

pub fn update_effects(game: &mut Game, dt: f32, fx_frames: &dyn Fn(FxKind) -> (usize, f32)) {
    let mut i = game.effects.len();
    while i > 0 {
        i -= 1;
        let done = match &mut game.effects[i] {
            Effect::Sheet { fx, t, .. } => {
                *t += dt;
                let (frames, fps) = fx_frames(*fx);
                *t * fps >= frames as f32
            }
            Effect::Arc { t, ttl, .. }
            | Effect::Meteor { t, ttl, .. }
            | Effect::LevelUp { t, ttl, .. }
            | Effect::Shockwave { t, ttl, .. }
            | Effect::Spike { t, ttl, .. }
            | Effect::Fissure { t, ttl, .. }
            | Effect::Bolt { t, ttl, .. }
            | Effect::Ring { t, ttl, .. } => {
                *t += dt;
                *t >= *ttl
            }
        };
        if done {
            game.effects.remove(i);
        }
    }
}

/// Chilled ground left by Vortex: slows anything standing in it.
pub fn update_ground(game: &mut Game, dt: f32) {
    let mut i = game.ground.len();
    while i > 0 {
        i -= 1;
        game.ground[i].ttl -= dt;
        if game.ground[i].ttl <= 0.0 {
            game.ground.remove(i);
            continue;
        }
        let (gx, gy, gr, chill) = {
            let g = &game.ground[i];
            (g.x, g.y, g.r, g.chill)
        };
        for m in game.monsters.iter_mut() {
            if m.dying >= 0.0 {
                continue;
            }
            if dist(gx, gy, m.x, m.y) < gr + m.size {
                m.chill = m.chill.max(chill);
            }
        }
    }
}

// ===========================================================================
// slams — the shared shape of driving a weapon into the ground
// ===========================================================================

/// Every slam does this much: dust, a crack in the earth, a shockwave ring and
/// a shove of the camera. What differs is what comes out of the ground after.
fn slam_ground(game: &mut Game, x: f32, y: f32, shake: f32, col: Rgba, r1: f32) {
    game.sfx(SfxId::Slam);
    game.add_fx(FxKind::SlamDust, x, y, 0.0);
    game.add_decal(DecalKind::Crack, x, y, 25.0);
    game.effects.push(Effect::Shockwave {
        x,
        y,
        t: 0.0,
        ttl: 0.32,
        r0: 0.4,
        r1,
        col,
    });
    game.shake(shake);
    game.fx_light(x, y, 50.0, rgba(col[0], col[1], col[2], 0.4), 0.25);
    for _ in 0..10 {
        let a = game.rng.range(0.0, TAU);
        let sp = game.rng.range(1.0, 3.4);
        let col2 = *game
            .rng
            .pick(&[hex("#6a6050"), hex("#8a806c"), hex("#4a4438")]);
        game.particles.push(Particle {
            x,
            y,
            z: 1.0,
            vx: a.cos() * sp,
            vy: a.sin() * sp,
            vz: game.rng.range(3.0, 8.0),
            grav: 26.0,
            col: col2,
            ttl: game.rng.range(0.3, 0.7),
            size: game.rng.randi(1, 2) as f32,
            glow: false,
        });
    }
}

// ===========================================================================
// casting — what each gem actually does
// ===========================================================================

pub fn fire_gem(game: &mut Game, id: GemId, lvl: u32, ax: f32, ay: f32) {
    let (px, py) = (game.player.x, game.player.y);
    let aim = (ay - py).atan2(ax - px);
    match id {
        // -------------------------------------------------------------------
        GemId::Strike => {
            // the equipped weapon decides what this actually does
            let w = item(game.player.eq.weapon);
            if let Some(proj) = w.proj {
                game.sfx(if w.class() == WClass::Crossbow {
                    SfxId::XBow
                } else {
                    SfxId::BowShot
                });
                let dmg = wpn_dmg(game, w, id, lvl);
                spawn_proj(
                    game,
                    ProjSpawn {
                        x: px + aim.cos() * 0.5,
                        y: py + aim.sin() * 0.5,
                        vx: aim.cos() * w.pspd,
                        vy: aim.sin() * w.pspd,
                        r: 0.26,
                        ttl: 1.5,
                        dmg,
                        pierce: w.pierce,
                        kind: proj,
                        hit_fx: Some(FxKind::Spark),
                        light: if w.art.glow.is_some() {
                            Some(rgba(180, 140, 255, 0.4))
                        } else {
                            None
                        },
                        ..Default::default()
                    },
                );
                if w.ammo > 0 {
                    game.player.ammo = (game.player.ammo - 1).max(0);
                }
                if w.class() == WClass::Crossbow {
                    game.shake(1.2);
                }
            } else {
                game.sfx(SfxId::Swing);
                let dmg = wpn_dmg(game, w, id, lvl);
                melee_cone(
                    game,
                    ax,
                    ay,
                    w.range,
                    w.arc,
                    dmg,
                    HitOpts {
                        knock: w.knock,
                        stun: w.stun,
                        ..Default::default()
                    },
                );
            }
        }

        // ---- attacks ------------------------------------------------------
        GemId::Cleave => {
            game.sfx(SfxId::Swing);
            let w = item(game.player.eq.weapon);
            let dmg = gem_dmg(game, id, 17.0 + w.dmg * 0.5, lvl);
            for pass in 0..2 {
                let a = aim + if pass == 0 { -0.18 } else { 0.18 };
                melee_cone(
                    game,
                    px + a.cos() * 3.0,
                    py + a.sin() * 3.0,
                    w.range + 0.9,
                    1.5,
                    dmg,
                    HitOpts {
                        knock: 1.4,
                        ..Default::default()
                    },
                );
            }
            game.effects.push(Effect::Shockwave {
                x: px + aim.cos() * 0.8,
                y: py + aim.sin() * 0.8,
                t: 0.0,
                ttl: 0.2,
                r0: 0.6,
                r1: w.range + 0.9,
                col: hex("#d8a06a"),
            });
        }
        GemId::DoubleStrike => {
            game.sfx(SfxId::Swing);
            let w = item(game.player.eq.weapon);
            let dmg = gem_dmg(game, id, 12.0 + w.dmg * 0.4, lvl);
            for _ in 0..2 {
                melee_cone(game, ax, ay, w.range + 0.3, 0.7, dmg, HitOpts::default());
            }
        }
        GemId::MoltenStrike => {
            game.sfx(SfxId::Swing);
            let w = item(game.player.eq.weapon);
            let dmg = gem_dmg(game, id, 14.0 + w.dmg * 0.4, lvl);
            melee_cone(
                game,
                ax,
                ay,
                w.range,
                w.arc,
                dmg,
                HitOpts {
                    ignite: dmg * 0.2,
                    ..Default::default()
                },
            );
            game.sfx(SfxId::Fireball);
            let ball = gem_dmg(game, id, 9.0, lvl);
            for i in 0..4 {
                let a = aim + (i as f32 - 1.5) * 0.36 + game.rng.range(-0.08, 0.08);
                let sp = game.rng.range(4.5, 6.5);
                let ttl = game.rng.range(0.35, 0.6);
                spawn_proj(
                    game,
                    ProjSpawn {
                        x: px + a.cos() * 0.5,
                        y: py + a.sin() * 0.5,
                        vx: a.cos() * sp,
                        vy: a.sin() * sp,
                        r: 0.28,
                        ttl,
                        dmg: ball,
                        kind: ProjKind::Fireball,
                        light: Some(rgba(255, 150, 60, 0.5)),
                        boom: Some((ball, 0.95)),
                        ..Default::default()
                    },
                );
            }
        }
        GemId::LightningStrike => {
            game.sfx(SfxId::Swing);
            let w = item(game.player.eq.weapon);
            let dmg = gem_dmg(game, id, 13.0 + w.dmg * 0.4, lvl);
            melee_cone(
                game,
                ax,
                ay,
                w.range,
                w.arc,
                dmg,
                HitOpts {
                    shock: 2.5,
                    hit_fx: Some(FxKind::ShockSpark),
                    ..Default::default()
                },
            );
            game.sfx(SfxId::Arc);
            let bolt = gem_dmg(game, id, 8.0, lvl);
            for i in -1..=1 {
                let a = aim + i as f32 * 0.16;
                spawn_proj(
                    game,
                    ProjSpawn {
                        x: px + a.cos() * 0.6,
                        y: py + a.sin() * 0.6,
                        vx: a.cos() * 12.0,
                        vy: a.sin() * 12.0,
                        r: 0.24,
                        ttl: 0.7,
                        dmg: bolt,
                        pierce: 3,
                        kind: ProjKind::Spark,
                        light: Some(rgba(255, 235, 130, 0.4)),
                        shock: 2.0,
                        hit_fx: Some(FxKind::ShockSpark),
                        ..Default::default()
                    },
                );
            }
        }
        GemId::GlacialHammer => {
            let w = item(game.player.eq.weapon);
            let dmg = gem_dmg(game, id, 34.0 + w.dmg * 0.5, lvl);
            slam_ground(game, px, py, 4.5, hex("#8ae8ff"), 2.2);
            game.sfx(SfxId::Frost);
            cone_monsters(
                game,
                px,
                py,
                aim,
                w.range + 1.2,
                1.1,
                dmg,
                HitOpts {
                    chill: 3.2,
                    stun: 0.4,
                    knock: 1.6,
                    hit_fx: Some(FxKind::FrostSpark),
                    ..Default::default()
                },
            );
        }
        GemId::InfernalBlow => {
            let w = item(game.player.eq.weapon);
            let dmg = gem_dmg(game, id, 32.0 + w.dmg * 0.5, lvl);
            slam_ground(game, px, py, 5.0, hex("#ff5a2a"), 2.4);
            game.sfx(SfxId::Fireball);
            game.player.infernal = 3.0; // corpses stay primed for a moment
            cone_monsters(
                game,
                px,
                py,
                aim,
                w.range + 1.3,
                1.15,
                dmg,
                HitOpts {
                    ignite: dmg * 0.3,
                    stun: 0.3,
                    ..Default::default()
                },
            );
        }
        GemId::Cyclone => {
            game.sfx(SfxId::Swing);
            let now = game.time;
            game.player.cyc = Some(Cyc {
                until: now + 1.3,
                lvl,
                tick_at: now,
            });
            game.msg("YOU BECOME THE STORM", hex("#c8b8a0"));
        }
        GemId::FlickerStrike => {
            // blink to the nearest foe and cut through it on arrival
            let mut best: Option<(f32, f32)> = None;
            let mut bd = 8.0f32;
            for m in &game.monsters {
                if m.dying >= 0.0 {
                    continue;
                }
                let d = dist(ax, ay, m.x, m.y);
                if d < bd {
                    bd = d;
                    best = Some((m.x, m.y));
                }
            }
            let (tx, ty) = best.unwrap_or((ax, ay));
            let a = (ty - py).atan2(tx - px);
            let mut nx = tx - a.cos() * 0.9;
            let mut ny = ty - a.sin() * 0.9;
            if blocked(&game.world, nx, ny, game.player.r) {
                nx = px;
                ny = py;
            }
            game.player.trail.push(TrailPt {
                x: px,
                y: py,
                ttl: 0.3,
            });
            game.player.x = nx;
            game.player.y = ny;
            game.player.iframes = game.player.iframes.max(0.18);
            game.sfx(SfxId::Dash);
            let w = item(game.player.eq.weapon);
            let dmg = gem_dmg(game, id, 26.0 + w.dmg * 0.5, lvl);
            aoe_monsters(
                game,
                nx,
                ny,
                1.5,
                dmg,
                HitOpts {
                    hit_fx: Some(FxKind::Spark),
                    ..Default::default()
                },
            );
        }
        GemId::SplitArrow => {
            game.sfx(SfxId::BowShot);
            let w = item(game.player.eq.weapon);
            let dmg = gem_dmg(game, id, 9.0 + w.dmg * 0.35, lvl);
            let kind = w.proj.unwrap_or(ProjKind::Arrow);
            for i in -2..=2 {
                let a = aim + i as f32 * 0.13;
                spawn_proj(
                    game,
                    ProjSpawn {
                        x: px + a.cos() * 0.5,
                        y: py + a.sin() * 0.5,
                        vx: a.cos() * 13.0,
                        vy: a.sin() * 13.0,
                        r: 0.24,
                        ttl: 1.3,
                        dmg,
                        pierce: 1,
                        kind,
                        hit_fx: Some(FxKind::Spark),
                        ..Default::default()
                    },
                );
            }
            if w.ammo > 0 {
                game.player.ammo = (game.player.ammo - 1).max(0);
            }
        }
        GemId::RainOfArrows => {
            game.sfx(SfxId::BowShot);
            let dmg = gem_dmg(game, id, 10.0, lvl);
            game.effects.push(Effect::Ring {
                x: ax,
                y: ay,
                t: 0.0,
                ttl: 0.45,
                r: 3.0,
                col: hex("#8ac86a"),
            });
            for i in 0..8 {
                let a = game.rng.range(0.0, TAU);
                let rr = game.rng.range(0.0, 2.8);
                game.add_timer(
                    0.42 + i as f32 * 0.012,
                    TimerEvent::ArrowLand {
                        x: ax + a.cos() * rr,
                        y: ay + a.sin() * rr,
                        dmg,
                    },
                );
            }
        }

        // ---- slams ---------------------------------------------------------
        GemId::GroundSlam => {
            slam_ground(game, px, py, 6.0, hex("#e0784a"), 3.0);
            let dmg = gem_dmg(game, id, 30.0, lvl);
            cone_monsters(
                game,
                px,
                py,
                aim,
                4.4,
                0.95,
                dmg,
                HitOpts {
                    knock: 2.6,
                    stun: 0.55,
                    ..Default::default()
                },
            );
        }
        GemId::Sunder => {
            slam_ground(game, px, py, 6.5, hex("#e8a86a"), 2.0);
            let dmg = gem_dmg(game, id, 26.0, lvl);
            // the fracture runs forward in three growing steps
            for step in 0..3 {
                game.add_timer(
                    step as f32 * 0.11,
                    TimerEvent::SunderStep {
                        x: px,
                        y: py,
                        ang: aim,
                        dmg,
                        step,
                    },
                );
            }
        }
        GemId::Earthshatter => {
            slam_ground(game, px, py, 7.0, hex("#c89a5a"), 2.2);
            let dmg = gem_dmg(game, id, 22.0, lvl);
            for i in 0..5 {
                let a = aim + (i as f32 - 2.0) * 0.26;
                let d = 1.9 + game.rng.range(0.0, 1.6);
                let sx = px + a.cos() * d;
                let sy = py + a.sin() * d;
                game.add_timer(
                    0.05 + i as f32 * 0.04,
                    TimerEvent::EarthSpike {
                        x: sx,
                        y: sy,
                        dmg,
                    },
                );
            }
        }
        GemId::TectonicSlam => {
            slam_ground(game, px, py, 7.0, hex("#ff9a4a"), 2.6);
            game.sfx(SfxId::Fireball);
            let dmg = gem_dmg(game, id, 25.0, lvl);
            for i in 0..4 {
                let a = aim + (i as f32 - 1.5) * 0.42;
                game.effects.push(Effect::Fissure {
                    x: px,
                    y: py,
                    ang: a,
                    len: 5.0,
                    t: 0.0,
                    ttl: 0.5,
                    col: hex("#ff9a4a"),
                });
                for step in 1..=4 {
                    let d = step as f32 * 1.25;
                    game.add_timer(
                        step as f32 * 0.06,
                        TimerEvent::FissureBurst {
                            x: px + a.cos() * d,
                            y: py + a.sin() * d,
                            dmg,
                        },
                    );
                }
            }
        }
        GemId::IceCrash => {
            slam_ground(game, px, py, 6.5, hex("#7ad8ff"), 1.8);
            game.sfx(SfxId::Frost);
            let dmg = gem_dmg(game, id, 28.0, lvl);
            for ring in 0..3 {
                game.add_timer(
                    ring as f32 * 0.12,
                    TimerEvent::IceRing {
                        x: px,
                        y: py,
                        dmg: dmg * (1.0 - ring as f32 * 0.18),
                        r: 1.6 + ring as f32 * 1.3,
                    },
                );
            }
        }
        GemId::LeapSlam => {
            // the slam itself lands when the leap does — see update_player
            let d = dist(px, py, ax, ay).min(7.0);
            let tx = px + aim.cos() * d;
            let ty = py + aim.sin() * d;
            let (mut lx, mut ly) = (tx, ty);
            if blocked(&game.world, lx, ly, game.player.r) {
                // land short rather than inside a pillar
                let mut back = d;
                while back > 0.5 && blocked(&game.world, lx, ly, game.player.r) {
                    back -= 0.4;
                    lx = px + aim.cos() * back;
                    ly = py + aim.sin() * back;
                }
            }
            game.sfx(SfxId::Dash);
            game.player.leap = Some(Leap {
                x0: px,
                y0: py,
                x1: lx,
                y1: ly,
                t: 0.0,
                dur: 0.42,
                lvl,
            });
            game.player.iframes = game.player.iframes.max(0.2);
        }

        // ---- fire -----------------------------------------------------------
        GemId::Fireball => {
            game.sfx(SfxId::Fireball);
            let dmg = gem_dmg(game, id, 20.0, lvl);
            let boom = gem_dmg(game, id, 16.0, lvl);
            spawn_proj(
                game,
                ProjSpawn {
                    x: px + aim.cos() * 0.5,
                    y: py + aim.sin() * 0.5,
                    vx: aim.cos() * 8.5,
                    vy: aim.sin() * 8.5,
                    r: 0.3,
                    ttl: 1.6,
                    dmg,
                    kind: ProjKind::Fireball,
                    light: Some(rgba(255, 150, 60, 0.6)),
                    boom: Some((boom, 1.4)),
                    ..Default::default()
                },
            );
        }
        GemId::Firestorm => {
            game.sfx(SfxId::Cast);
            let dmg = gem_dmg(game, id, 13.0, lvl);
            let ign = gem_dmg(game, id, 4.0, lvl);
            for i in 0..12 {
                let jitter = game.rng.range(0.0, 0.08);
                game.add_timer(
                    i as f32 * 0.18 + jitter,
                    TimerEvent::FirestormMeteor {
                        x: ax,
                        y: ay,
                        dmg,
                        ignite: ign,
                    },
                );
            }
        }

        // ---- cold -----------------------------------------------------------
        GemId::Frostbolt => {
            game.sfx(SfxId::Frost);
            let dmg = gem_dmg(game, id, 15.0, lvl);
            spawn_proj(
                game,
                ProjSpawn {
                    x: px + aim.cos() * 0.5,
                    y: py + aim.sin() * 0.5,
                    vx: aim.cos() * 5.2,
                    vy: aim.sin() * 5.2,
                    r: 0.32,
                    ttl: 2.2,
                    dmg,
                    pierce: 99,
                    kind: ProjKind::Frostbolt,
                    light: Some(rgba(100, 200, 255, 0.5)),
                    chill: 2.2,
                    hit_fx: Some(FxKind::FrostSpark),
                    ..Default::default()
                },
            );
        }
        GemId::IceNova => {
            game.sfx(SfxId::Frost);
            game.sfx(SfxId::Explosion);
            game.add_fx(FxKind::FrostNova, px, py, 0.0);
            game.fx_light(px, py, 80.0, rgba(120, 210, 255, 0.7), 0.4);
            let dmg = gem_dmg(game, id, 19.0, lvl);
            aoe_monsters(
                game,
                px,
                py,
                3.4,
                dmg,
                HitOpts {
                    chill: 2.6,
                    hit_fx: Some(FxKind::FrostSpark),
                    ..Default::default()
                },
            );
            game.shake(3.0);
        }
        GemId::FreezingPulse => {
            game.sfx(SfxId::Frost);
            let dmg = gem_dmg(game, id, 11.0, lvl);
            for i in -2..=2 {
                let a = aim + i as f32 * 0.11;
                spawn_proj(
                    game,
                    ProjSpawn {
                        x: px + a.cos() * 0.5,
                        y: py + a.sin() * 0.5,
                        vx: a.cos() * 9.0,
                        vy: a.sin() * 9.0,
                        r: 0.28,
                        ttl: 0.75,
                        dmg,
                        pierce: 2,
                        kind: ProjKind::Frostbolt,
                        chill: 2.4,
                        hit_fx: Some(FxKind::FrostSpark),
                        light: Some(rgba(120, 210, 255, 0.3)),
                        falloff: 0.35,
                        ..Default::default()
                    },
                );
            }
        }
        GemId::FrostBomb => {
            game.sfx(SfxId::Frost);
            let dmg = gem_dmg(game, id, 46.0, lvl);
            game.effects.push(Effect::Ring {
                x: ax,
                y: ay,
                t: 0.0,
                ttl: 0.85,
                r: 2.4,
                col: hex("#6ac8e8"),
            });
            game.add_timer(0.85, TimerEvent::FrostBomb { x: ax, y: ay, dmg });
        }
        GemId::Vortex => {
            game.sfx(SfxId::Frost);
            game.add_fx(FxKind::FrostNova, px, py, 0.0);
            let dmg = gem_dmg(game, id, 21.0, lvl);
            aoe_monsters(
                game,
                px,
                py,
                2.6,
                dmg,
                HitOpts {
                    chill: 3.4,
                    hit_fx: Some(FxKind::FrostSpark),
                    ..Default::default()
                },
            );
            game.ground.push(GroundArea {
                x: px,
                y: py,
                r: 2.6,
                ttl: 5.0,
                chill: 3.0,
                col: hex("#5ab8ff"),
            });
            game.fx_light(px, py, 70.0, rgba(120, 210, 255, 0.6), 0.4);
            game.shake(2.5);
        }

        // ---- lightning -------------------------------------------------------
        GemId::Arc => {
            game.sfx(SfxId::Arc);
            let mut target: Option<usize> = None;
            let mut best = 1e9f32;
            for (mi, m) in game.monsters.iter().enumerate() {
                if m.dying >= 0.0 {
                    continue;
                }
                if dist(px, py, m.x, m.y) > 9.0 {
                    continue;
                }
                let d = dist(ax, ay, m.x, m.y);
                if d < best {
                    best = d;
                    target = Some(mi);
                }
            }
            let mut pts = vec![(px, py)];
            if let Some(t0) = target {
                let mut hitset: Vec<usize> = Vec::new();
                let mut cur = Some(t0);
                let dmg = gem_dmg(game, id, 13.0, lvl);
                for _ in 0..5 {
                    let Some(ci) = cur else { break };
                    let (cx, cy) = (game.monsters[ci].x, game.monsters[ci].y);
                    pts.push((cx, cy));
                    hitset.push(ci);
                    hit_monster(
                        game,
                        ci,
                        dmg,
                        HitOpts {
                            shock: 3.0,
                            hit_fx: Some(FxKind::ShockSpark),
                            ..Default::default()
                        },
                    );
                    let mut nxt = None;
                    let mut nb = 1e9f32;
                    for (mi, m) in game.monsters.iter().enumerate() {
                        if m.dying >= 0.0 || hitset.contains(&mi) {
                            continue;
                        }
                        let d = dist(cx, cy, m.x, m.y);
                        if d < 3.6 && d < nb {
                            nb = d;
                            nxt = Some(mi);
                        }
                    }
                    cur = nxt;
                }
            } else {
                pts.push((ax, ay));
                game.add_fx(FxKind::ShockSpark, ax, ay, 6.0);
            }
            let seed = (game.rng.f() * 1e9) as u32;
            game.effects.push(Effect::Arc {
                pts,
                t: 0.0,
                ttl: 0.22,
                seed,
            });
            game.fx_light(px, py, 60.0, rgba(255, 235, 130, 0.6), 0.2);
        }
        GemId::Spark => {
            game.sfx(SfxId::Arc);
            let dmg = gem_dmg(game, id, 8.0, lvl);
            for i in 0..5 {
                let a = aim + (i as f32 - 2.0) * 0.22 + game.rng.range(-0.12, 0.12);
                let sp = game.rng.range(6.5, 9.0);
                spawn_proj(
                    game,
                    ProjSpawn {
                        x: px + a.cos() * 0.5,
                        y: py + a.sin() * 0.5,
                        vx: a.cos() * sp,
                        vy: a.sin() * sp,
                        r: 0.24,
                        ttl: 1.5,
                        dmg,
                        pierce: 1,
                        kind: ProjKind::Spark,
                        light: Some(rgba(255, 240, 150, 0.35)),
                        shock: 2.0,
                        hit_fx: Some(FxKind::ShockSpark),
                        erratic: 5.5,
                        ..Default::default()
                    },
                );
            }
        }
        GemId::BallLightning => {
            game.sfx(SfxId::Arc);
            let dmg = gem_dmg(game, id, 7.0, lvl);
            spawn_proj(
                game,
                ProjSpawn {
                    x: px + aim.cos() * 0.5,
                    y: py + aim.sin() * 0.5,
                    vx: aim.cos() * 2.4,
                    vy: aim.sin() * 2.4,
                    r: 0.5,
                    ttl: 2.6,
                    dmg,
                    kind: ProjKind::BallLightning,
                    light: Some(rgba(255, 240, 150, 0.55)),
                    shock: 2.2,
                    hit_fx: Some(FxKind::ShockSpark),
                    pulse: Some((0.22, 1.7)),
                    ..Default::default()
                },
            );
        }
        GemId::StormCall => {
            game.sfx(SfxId::Cast);
            let dmg = gem_dmg(game, id, 40.0, lvl);
            game.effects.push(Effect::Ring {
                x: ax,
                y: ay,
                t: 0.0,
                ttl: 0.6,
                r: 1.8,
                col: hex("#ffd24a"),
            });
            game.add_timer(0.6, TimerEvent::StormStrike { x: ax, y: ay, dmg });
        }
        GemId::Discharge => {
            game.sfx(SfxId::Explosion);
            game.sfx(SfxId::Arc);
            let dmg = gem_dmg(game, id, 62.0, lvl);
            game.add_fx(FxKind::ExplosionBig, px, py, 0.0);
            for i in 0..3 {
                game.effects.push(Effect::Shockwave {
                    x: px,
                    y: py,
                    t: -0.06 * i as f32,
                    ttl: 0.45,
                    r0: 0.5,
                    r1: 5.0,
                    col: [hex("#ff6a3c"), hex("#8ae8ff"), hex("#ffe66a")][i],
                });
            }
            aoe_monsters(
                game,
                px,
                py,
                5.0,
                dmg,
                HitOpts {
                    shock: 3.5,
                    chill: 2.5,
                    ignite: dmg * 0.2,
                    knock: 2.0,
                    hit_fx: Some(FxKind::ShockSpark),
                    ..Default::default()
                },
            );
            game.fx_light(px, py, 120.0, rgba(255, 240, 180, 0.9), 0.5);
            game.shake(8.0);
        }

        // ---- physical spells --------------------------------------------------
        GemId::Knives => {
            game.sfx(SfxId::Knives);
            let dmg = gem_dmg(game, id, 9.0, lvl);
            for i in -3..=3 {
                let a = aim + i as f32 * 0.155;
                spawn_proj(
                    game,
                    ProjSpawn {
                        x: px + a.cos() * 0.5,
                        y: py + a.sin() * 0.5,
                        vx: a.cos() * 11.0,
                        vy: a.sin() * 11.0,
                        r: 0.22,
                        ttl: 0.62,
                        dmg,
                        pierce: 2,
                        kind: ProjKind::Knife,
                        hit_fx: Some(FxKind::Spark),
                        ..Default::default()
                    },
                );
            }
        }
        GemId::Bladefall => {
            game.sfx(SfxId::Knives);
            let dmg = gem_dmg(game, id, 12.0, lvl);
            for wave in 0..3 {
                let d = 1.6 + wave as f32 * 1.5;
                game.add_timer(
                    wave as f32 * 0.12,
                    TimerEvent::BladeWave {
                        x: px + aim.cos() * d,
                        y: py + aim.sin() * d,
                        ang: aim,
                        dmg,
                        wave,
                    },
                );
            }
        }
        GemId::BladeVortex => {
            game.sfx(SfxId::Knives);
            let ang = game.player.bv.as_ref().map(|b| b.ang).unwrap_or(0.0);
            let now = game.time;
            game.player.bv = Some(Bv {
                until: now + 6.0,
                lvl,
                tick_at: now,
                ang,
            });
            game.msg("BLADE VORTEX SURROUNDS YOU", hex("#b0e07a"));
        }
    }
}

/// The slam a leap lands with, once the exile is back on the ground.
pub fn leap_slam_impact(game: &mut Game, lvl: u32) {
    let (px, py) = (game.player.x, game.player.y);
    slam_ground(game, px, py, 8.0, hex("#d86a3c"), 3.2);
    let dmg = gem_dmg(game, GemId::LeapSlam, 34.0, lvl);
    aoe_monsters(
        game,
        px,
        py,
        3.0,
        dmg,
        HitOpts {
            knock: 3.0,
            stun: 0.7,
            ..Default::default()
        },
    );
}

/// Deferred halves of the skills that happen over time.
pub fn run_timer(game: &mut Game, ev: TimerEvent) {
    match ev {
        TimerEvent::FirestormMeteor { x, y, dmg, ignite } => {
            let mx = x + game.rng.range(-1.8, 1.8);
            let my = y + game.rng.range(-1.8, 1.8);
            game.effects.push(Effect::Meteor {
                x: mx,
                y: my,
                t: 0.0,
                ttl: 0.38,
            });
            game.add_timer(
                0.38,
                TimerEvent::MeteorImpact {
                    x: mx,
                    y: my,
                    dmg,
                    ignite,
                },
            );
        }
        TimerEvent::MeteorImpact { x, y, dmg, ignite } => {
            game.sfx(SfxId::Meteor);
            game.add_fx(FxKind::Explosion, x, y, 0.0);
            game.add_decal(DecalKind::Scorch, x, y, 18.0);
            aoe_monsters(
                game,
                x,
                y,
                1.1,
                dmg,
                HitOpts {
                    ignite,
                    ..Default::default()
                },
            );
            game.fx_light(x, y, 46.0, rgba(255, 150, 60, 0.7), 0.3);
            game.shake(1.5);
        }
        TimerEvent::SunderStep { x, y, ang, dmg, step } => {
            let d = 1.8 + step as f32 * 1.9;
            let sx = x + ang.cos() * d;
            let sy = y + ang.sin() * d;
            let r = 1.3 + step as f32 * 0.55;
            game.sfx(SfxId::Slam);
            game.add_fx(FxKind::SlamDust, sx, sy, 0.0);
            game.add_decal(DecalKind::Crack, sx, sy, 18.0);
            game.effects.push(Effect::Shockwave {
                x: sx,
                y: sy,
                t: 0.0,
                ttl: 0.26,
                r0: 0.3,
                r1: r,
                col: hex("#e8a86a"),
            });
            game.effects.push(Effect::Spike {
                x: sx,
                y: sy,
                t: 0.0,
                ttl: 0.4,
                h: 14.0 + step as f32 * 4.0,
                col: hex("#8a806c"),
            });
            aoe_monsters(
                game,
                sx,
                sy,
                r,
                dmg,
                HitOpts {
                    knock: 2.0,
                    stun: 0.35,
                    ..Default::default()
                },
            );
            game.shake(3.0);
        }
        TimerEvent::EarthSpike { x, y, dmg } => {
            game.sfx(SfxId::Slam);
            game.effects.push(Effect::Spike {
                x,
                y,
                t: 0.0,
                ttl: 0.55,
                h: 20.0,
                col: hex("#9a8a68"),
            });
            game.add_decal(DecalKind::Crack, x, y, 14.0);
            aoe_monsters(
                game,
                x,
                y,
                1.0,
                dmg,
                HitOpts {
                    knock: 1.2,
                    stun: 0.5,
                    ..Default::default()
                },
            );
            game.fx_light(x, y, 24.0, rgba(200, 160, 90, 0.35), 0.2);
        }
        TimerEvent::FissureBurst { x, y, dmg } => {
            game.add_fx(FxKind::Explosion, x, y, 0.0);
            game.add_decal(DecalKind::Scorch, x, y, 12.0);
            aoe_monsters(
                game,
                x,
                y,
                1.1,
                dmg,
                HitOpts {
                    ignite: dmg * 0.3,
                    knock: 1.0,
                    ..Default::default()
                },
            );
            game.fx_light(x, y, 34.0, rgba(255, 150, 60, 0.5), 0.2);
        }
        TimerEvent::IceRing { x, y, dmg, r } => {
            game.sfx(SfxId::Frost);
            game.effects.push(Effect::Shockwave {
                x,
                y,
                t: 0.0,
                ttl: 0.3,
                r0: r * 0.5,
                r1: r,
                col: hex("#7ad8ff"),
            });
            aoe_monsters(
                game,
                x,
                y,
                r,
                dmg,
                HitOpts {
                    chill: 3.0,
                    knock: 1.2,
                    hit_fx: Some(FxKind::FrostSpark),
                    ..Default::default()
                },
            );
            game.fx_light(x, y, 30.0 + r * 8.0, rgba(120, 210, 255, 0.5), 0.2);
        }
        TimerEvent::StormStrike { x, y, dmg } => {
            game.sfx(SfxId::Arc);
            game.effects.push(Effect::Bolt {
                x,
                y,
                t: 0.0,
                ttl: 0.3,
                col: hex("#ffd24a"),
            });
            aoe_monsters(
                game,
                x,
                y,
                1.7,
                dmg,
                HitOpts {
                    shock: 4.0,
                    hit_fx: Some(FxKind::ShockSpark),
                    ..Default::default()
                },
            );
            game.fx_light(x, y, 70.0, rgba(255, 240, 150, 0.8), 0.3);
            game.shake(3.0);
        }
        TimerEvent::FrostBomb { x, y, dmg } => {
            game.sfx(SfxId::Explosion);
            game.sfx(SfxId::Frost);
            game.add_fx(FxKind::FrostNova, x, y, 0.0);
            game.effects.push(Effect::Shockwave {
                x,
                y,
                t: 0.0,
                ttl: 0.4,
                r0: 0.5,
                r1: 2.8,
                col: hex("#6ac8e8"),
            });
            aoe_monsters(
                game,
                x,
                y,
                2.8,
                dmg,
                HitOpts {
                    chill: 4.5,
                    hit_fx: Some(FxKind::FrostSpark),
                    ..Default::default()
                },
            );
            game.fx_light(x, y, 80.0, rgba(120, 210, 255, 0.7), 0.4);
            game.shake(4.0);
        }
        TimerEvent::BladeWave {
            x,
            y,
            ang,
            dmg,
            wave,
        } => {
            game.sfx(SfxId::Knives);
            let n = 3 + wave;
            let spread = 0.5 + wave as f32 * 0.35;
            for i in 0..n {
                let a = ang + ((i as f32) - (n as f32 - 1.0) / 2.0) * spread;
                let bx = x + a.cos() * 0.9;
                let by = y + a.sin() * 0.9;
                game.effects.push(Effect::Spike {
                    x: bx,
                    y: by,
                    t: 0.0,
                    ttl: 0.3,
                    h: 16.0,
                    col: hex("#a0e08a"),
                });
                aoe_monsters(
                    game,
                    bx,
                    by,
                    0.85,
                    dmg,
                    HitOpts {
                        hit_fx: Some(FxKind::Spark),
                        ..Default::default()
                    },
                );
            }
            game.shake(1.2);
        }
        TimerEvent::ArrowLand { x, y, dmg } => {
            game.add_fx(FxKind::Spark, x, y, 2.0);
            aoe_monsters(
                game,
                x,
                y,
                0.75,
                dmg,
                HitOpts {
                    hit_fx: Some(FxKind::Spark),
                    ..Default::default()
                },
            );
        }
        TimerEvent::HeraldBurst { x, y, dmg, cold } => {
            if cold {
                game.sfx(SfxId::Frost);
                game.add_fx(FxKind::FrostNova, x, y, 0.0);
                game.effects.push(Effect::Shockwave {
                    x,
                    y,
                    t: 0.0,
                    ttl: 0.3,
                    r0: 0.3,
                    r1: 2.4,
                    col: hex("#8ae8ff"),
                });
                aoe_monsters(
                    game,
                    x,
                    y,
                    2.4,
                    dmg,
                    HitOpts {
                        chill: 2.4,
                        hit_fx: Some(FxKind::FrostSpark),
                        no_herald: true,
                        ..Default::default()
                    },
                );
                game.fx_light(x, y, 50.0, rgba(140, 232, 255, 0.6), 0.3);
            } else {
                game.sfx(SfxId::Explosion);
                game.add_fx(FxKind::Explosion, x, y, 0.0);
                game.add_decal(DecalKind::Scorch, x, y, 12.0);
                aoe_monsters(
                    game,
                    x,
                    y,
                    2.2,
                    dmg,
                    HitOpts {
                        ignite: dmg * 0.4,
                        hit_fx: Some(FxKind::Spark),
                        no_herald: true,
                        ..Default::default()
                    },
                );
                game.fx_light(x, y, 50.0, rgba(255, 150, 60, 0.6), 0.3);
            }
        }
    }
}
