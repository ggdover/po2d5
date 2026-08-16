// ---------------------------------------------------------------------------
// passives.rs — the passive skill tree. A Path-of-Exile-shaped web: three arms
// radiating out of a common origin, each a chain of clusters of small nodes
// around a notable, with side branches hanging off the middle of an arm.
//
// The layout is generated rather than hand-placed, but deterministically: the
// same tree every run, so a build is a thing you can learn.
// ---------------------------------------------------------------------------

use crate::util::*;
use std::sync::OnceLock;

// --- what a node grants -----------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PK {
    Life,
    Mana,
    Armour,
    Evasion,
    EnergyShield,
    Damage,
    Spell,
    Fire,
    Cold,
    Lightning,
    Phys,
    Area,
    Proj,
    Slam,
    AtkSpeed,
    CastSpeed,
    Crit,
    CritMult,
    LifeRegen,
    ManaRegen,
    MoveSpeed,
    AuraEffect,
    Resist,
    Ailment,
}

impl PK {
    /// how the node reads on the tree and in the tooltip
    pub fn label(self, v: f32) -> String {
        let n = |x: f32| -> String {
            let s = format!("{:.1}", x);
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        };
        match self {
            PK::Life => format!("+{}% MAXIMUM LIFE", n(v)),
            PK::Mana => format!("+{}% MAXIMUM MANA", n(v)),
            PK::Armour => format!("+{} ARMOUR", v as i32),
            PK::Evasion => format!("+{} EVASION", v as i32),
            PK::EnergyShield => format!("+{} ENERGY SHIELD", v as i32),
            PK::Damage => format!("+{}% INCREASED DAMAGE", n(v)),
            PK::Spell => format!("+{}% SPELL DAMAGE", n(v)),
            PK::Fire => format!("+{}% FIRE DAMAGE", n(v)),
            PK::Cold => format!("+{}% COLD DAMAGE", n(v)),
            PK::Lightning => format!("+{}% LIGHTNING DAMAGE", n(v)),
            PK::Phys => format!("+{}% PHYSICAL DAMAGE", n(v)),
            PK::Area => format!("+{}% AREA DAMAGE", n(v)),
            PK::Proj => format!("+{}% PROJECTILE DAMAGE", n(v)),
            PK::Slam => format!("+{}% SLAM DAMAGE", n(v)),
            PK::AtkSpeed => format!("+{}% ATTACK SPEED", n(v)),
            PK::CastSpeed => format!("+{}% CAST SPEED", n(v)),
            PK::Crit => format!("+{}% CRITICAL CHANCE", n(v)),
            PK::CritMult => format!("+{}% CRITICAL DAMAGE", n(v)),
            PK::LifeRegen => format!("+{} LIFE REGENERATED PER SECOND", n(v)),
            PK::ManaRegen => format!("+{} MANA REGENERATED PER SECOND", n(v)),
            PK::MoveSpeed => format!("+{}% MOVEMENT SPEED", n(v)),
            PK::AuraEffect => format!("+{}% AURA EFFECT", n(v)),
            PK::Resist => format!("+{}% ELEMENTAL RESISTANCE", n(v)),
            PK::Ailment => format!("+{}% AILMENT EFFECT", n(v)),
        }
    }

    /// the arm colours: red = might, green = agility, blue = arcana
    pub fn col(self) -> Rgba {
        match self {
            PK::Life | PK::Armour | PK::Phys | PK::Slam | PK::LifeRegen | PK::Damage => {
                hex("#e0663c")
            }
            PK::Evasion | PK::AtkSpeed | PK::Crit | PK::CritMult | PK::MoveSpeed | PK::Proj => {
                hex("#6ada78")
            }
            PK::Mana
            | PK::EnergyShield
            | PK::Spell
            | PK::CastSpeed
            | PK::ManaRegen
            | PK::AuraEffect => hex("#6aa8ff"),
            PK::Fire => hex("#ff8a3c"),
            PK::Cold => hex("#6ad8ff"),
            PK::Lightning => hex("#ffe66a"),
            PK::Area => hex("#e0a06a"),
            PK::Resist => hex("#c8b98a"),
            PK::Ailment => hex("#c86bff"),
        }
    }
}

// --- the folded result the rest of the game reads ---------------------------

#[derive(Clone, Copy, Default)]
pub struct PassiveMods {
    pub life_pct: f32,
    pub mana_pct: f32,
    pub armour: f32,
    pub evasion: f32,
    pub es: f32,
    pub dmg_pct: f32,
    pub spell_pct: f32,
    pub fire_pct: f32,
    pub cold_pct: f32,
    pub light_pct: f32,
    pub phys_pct: f32,
    pub area_pct: f32,
    pub proj_pct: f32,
    pub slam_pct: f32,
    pub atk_speed_pct: f32,
    pub cast_speed_pct: f32,
    pub crit: f32,
    pub crit_mult: f32,
    pub life_regen: f32,
    pub mana_regen: f32,
    pub move_speed_pct: f32,
    pub aura_effect_pct: f32,
    pub resist: f32,
    pub ailment_pct: f32,
}

impl PassiveMods {
    fn add(&mut self, kind: PK, v: f32) {
        match kind {
            PK::Life => self.life_pct += v,
            PK::Mana => self.mana_pct += v,
            PK::Armour => self.armour += v,
            PK::Evasion => self.evasion += v,
            PK::EnergyShield => self.es += v,
            PK::Damage => self.dmg_pct += v,
            PK::Spell => self.spell_pct += v,
            PK::Fire => self.fire_pct += v,
            PK::Cold => self.cold_pct += v,
            PK::Lightning => self.light_pct += v,
            PK::Phys => self.phys_pct += v,
            PK::Area => self.area_pct += v,
            PK::Proj => self.proj_pct += v,
            PK::Slam => self.slam_pct += v,
            PK::AtkSpeed => self.atk_speed_pct += v,
            PK::CastSpeed => self.cast_speed_pct += v,
            PK::Crit => self.crit += v,
            PK::CritMult => self.crit_mult += v,
            PK::LifeRegen => self.life_regen += v,
            PK::ManaRegen => self.mana_regen += v,
            PK::MoveSpeed => self.move_speed_pct += v,
            PK::AuraEffect => self.aura_effect_pct += v,
            PK::Resist => self.resist += v,
            PK::Ailment => self.ailment_pct += v,
        }
    }
}

// --- the tree itself --------------------------------------------------------

pub struct PassNode {
    pub x: f32,
    pub y: f32,
    pub kind: PK,
    pub val: f32,
    /// notables are bigger, cost the same, and grant several times as much
    pub notable: bool,
    /// the origin the exile starts on; always allocated, grants nothing
    pub origin: bool,
    pub name: String,
    pub links: Vec<usize>,
}

pub struct Tree {
    pub nodes: Vec<PassNode>,
}

static TREE: OnceLock<Tree> = OnceLock::new();

/// The one tree. It is the same every run, so a build is something you can
/// learn and come back to.
pub fn tree() -> &'static Tree {
    TREE.get_or_init(build_tree)
}

struct ArmSpec {
    ang: f32,
    /// the filler stats that pad the arm out
    small: &'static [(PK, f32)],
    /// one per cluster: the notable at its end
    notables: &'static [(&'static str, PK, f32)],
    /// side branches: (cluster index to hang off, angle offset, notable)
    branches: &'static [(usize, f32, &'static str, PK, f32)],
}

const MIGHT: ArmSpec = ArmSpec {
    ang: 1.5708, // straight down — the might arm
    small: &[
        (PK::Life, 4.0),
        (PK::Phys, 8.0),
        (PK::Armour, 18.0),
        (PK::Slam, 10.0),
        (PK::LifeRegen, 0.6),
        (PK::Area, 8.0),
    ],
    notables: &[
        ("IRON GRIP", PK::Phys, 24.0),
        ("BLOODLETTER", PK::Life, 12.0),
        ("EARTHBREAKER", PK::Slam, 35.0),
        ("UNYIELDING", PK::Armour, 140.0),
        ("TITAN'S WRATH", PK::Damage, 26.0),
    ],
    branches: &[
        (1, -0.62, "STONE SKIN", PK::Armour, 90.0),
        (3, 0.62, "SEISMIC FURY", PK::Area, 30.0),
    ],
};

const AGILITY: ArmSpec = ArmSpec {
    ang: -0.5236, // up and to the right
    small: &[
        (PK::Evasion, 22.0),
        (PK::AtkSpeed, 4.0),
        (PK::Proj, 9.0),
        (PK::Crit, 0.8),
        (PK::MoveSpeed, 2.0),
        (PK::CritMult, 8.0),
    ],
    notables: &[
        ("QUICKSTEP", PK::MoveSpeed, 8.0),
        ("DEADEYE", PK::Proj, 30.0),
        ("PHASE RUNNER", PK::Evasion, 180.0),
        ("ASSASSINATE", PK::CritMult, 40.0),
        ("BLUR", PK::AtkSpeed, 18.0),
    ],
    branches: &[
        (1, 0.62, "PIERCING GAZE", PK::Crit, 3.5),
        (3, -0.62, "SWIFT KILL", PK::AtkSpeed, 12.0),
    ],
};

const ARCANA: ArmSpec = ArmSpec {
    ang: -2.618, // up and to the left
    small: &[
        (PK::Mana, 5.0),
        (PK::Spell, 9.0),
        (PK::EnergyShield, 16.0),
        (PK::CastSpeed, 4.0),
        (PK::ManaRegen, 0.7),
        (PK::Resist, 4.0),
    ],
    notables: &[
        ("ARCANE FOCUS", PK::Spell, 26.0),
        ("FROZEN HEART", PK::Cold, 34.0),
        ("PYROMANIAC", PK::Fire, 34.0),
        ("STORMCALLER", PK::Lightning, 34.0),
        ("SOVEREIGN WILL", PK::AuraEffect, 22.0),
    ],
    branches: &[
        (1, -0.62, "MANA FLOWS", PK::ManaRegen, 3.2),
        (3, 0.62, "WITHERING TOUCH", PK::Ailment, 40.0),
    ],
};

const ARMS: [ArmSpec; 3] = [MIGHT, AGILITY, ARCANA];

const R0: f32 = 44.0;
const RSTEP: f32 = 62.0;

pub fn build_tree() -> Tree {
    let mut nodes: Vec<PassNode> = Vec::new();
    let mut rnd = Mulberry32::new(0x5EED_1234);

    nodes.push(PassNode {
        x: 0.0,
        y: 0.0,
        kind: PK::Life,
        val: 0.0,
        notable: false,
        origin: true,
        name: "THE EXILE".into(),
        links: Vec::new(),
    });

    let link = |nodes: &mut Vec<PassNode>, a: usize, b: usize| {
        if a == b {
            return;
        }
        if !nodes[a].links.contains(&b) {
            nodes[a].links.push(b);
        }
        if !nodes[b].links.contains(&a) {
            nodes[b].links.push(a);
        }
    };

    for arm in ARMS.iter() {
        // the chain of clusters, and the small nodes that lead into each one
        let mut prev = 0usize;
        let mut cluster_notable: Vec<usize> = Vec::new();
        for (ci, (nname, nkind, nval)) in arm.notables.iter().enumerate() {
            let r = R0 + RSTEP * ci as f32;
            // two or three small nodes fanning into the notable
            let count = if ci == 0 { 2 } else { 3 };
            let mut ring: Vec<usize> = Vec::new();
            for k in 0..count {
                let spread = (k as f32 - (count - 1) as f32 / 2.0) * 0.30;
                let a = arm.ang + spread;
                let jitter = (rnd.next() - 0.5) * 7.0;
                let (kind, val) = arm.small[(ci * 3 + k) % arm.small.len()];
                let i = nodes.len();
                nodes.push(PassNode {
                    x: a.cos() * (r + jitter),
                    y: a.sin() * (r + jitter),
                    kind,
                    val,
                    notable: false,
                    origin: false,
                    name: kind.label(val),
                    links: Vec::new(),
                });
                ring.push(i);
            }
            // notable sits just past the ring, on the arm's centre line
            let ni = nodes.len();
            nodes.push(PassNode {
                x: arm.ang.cos() * (r + RSTEP * 0.46),
                y: arm.ang.sin() * (r + RSTEP * 0.46),
                kind: *nkind,
                val: *nval,
                notable: true,
                origin: false,
                name: (*nname).to_string(),
                links: Vec::new(),
            });
            for &s in &ring {
                link(&mut nodes, prev, s);
                link(&mut nodes, s, ni);
            }
            // the small nodes hold hands so the cluster reads as a ring
            for w in ring.windows(2) {
                link(&mut nodes, w[0], w[1]);
            }
            cluster_notable.push(ni);
            prev = ni;
        }

        // side branches: three fillers running out to a notable of their own
        for (from, off, bname, bkind, bval) in arm.branches.iter() {
            let base = cluster_notable[*from];
            let bang = arm.ang + off;
            let br = R0 + RSTEP * *from as f32 + RSTEP * 0.46;
            let mut prev_b = base;
            for k in 0..3 {
                let r = br + 44.0 * (k + 1) as f32;
                let (kind, val) = arm.small[(k + from) % arm.small.len()];
                let i = nodes.len();
                nodes.push(PassNode {
                    x: bang.cos() * r + arm.ang.cos() * 8.0,
                    y: bang.sin() * r + arm.ang.sin() * 8.0,
                    kind,
                    val,
                    notable: false,
                    origin: false,
                    name: kind.label(val),
                    links: Vec::new(),
                });
                link(&mut nodes, prev_b, i);
                prev_b = i;
            }
            let i = nodes.len();
            nodes.push(PassNode {
                x: bang.cos() * (br + 44.0 * 4.0) + arm.ang.cos() * 8.0,
                y: bang.sin() * (br + 44.0 * 4.0) + arm.ang.sin() * 8.0,
                kind: *bkind,
                val: *bval,
                notable: true,
                origin: false,
                name: (*bname).to_string(),
                links: Vec::new(),
            });
            link(&mut nodes, prev_b, i);
        }
    }

    Tree { nodes }
}

impl Tree {
    /// A node can be taken if it touches something already taken.
    pub fn reachable(&self, allocated: &[bool], i: usize) -> bool {
        if allocated[i] {
            return false;
        }
        self.nodes[i].links.iter().any(|&l| allocated[l])
    }

    pub fn fold(&self, allocated: &[bool]) -> PassiveMods {
        let mut m = PassiveMods::default();
        for (i, n) in self.nodes.iter().enumerate() {
            if allocated[i] && !n.origin {
                m.add(n.kind, n.val);
            }
        }
        m
    }

    pub fn fresh_allocation(&self) -> Vec<bool> {
        let mut v = vec![false; self.nodes.len()];
        v[0] = true; // the origin is always yours
        v
    }
}
