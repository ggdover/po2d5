// ---------------------------------------------------------------------------
// atlas.rs — the atlas of worlds. A scatter of nodes over a dead landscape;
// each one is a map you can drop into. Pick a node, kill your way to the
// quota, and a portal opens to bring you back here with the node marked done.
// ---------------------------------------------------------------------------

use crate::canvas::Canvas;
use crate::sprites::PropKind;
use crate::util::*;

// --- biomes -----------------------------------------------------------------
//
// A biome is not a palette swap. It decides the ground you walk on, the colour
// of the light falling on it, whether that light is a dim smear or a hard noon
// glare, what is standing in the way, what is swimming in it, what is trying to
// eat you, and the shape the map is carved into.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Biome {
    Moor,
    Crypt,
    Grove,
    Desert,
    Frost,
    Volcano,
    Jungle,
    Luminous,
    Ruins,
    Marsh,
    Peak,
    Salt,
    Fungal,
}

pub const BIOMES: [Biome; 13] = [
    Biome::Moor,
    Biome::Crypt,
    Biome::Grove,
    Biome::Desert,
    Biome::Frost,
    Biome::Volcano,
    Biome::Jungle,
    Biome::Luminous,
    Biome::Ruins,
    Biome::Marsh,
    Biome::Peak,
    Biome::Salt,
    Biome::Fungal,
];

/// How the ground itself is drawn — grit, ripples, snow, cracked basalt.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TileStyle {
    Rock,
    Sand,
    Snow,
    Basalt,
    Jungle,
    Salt,
    Fungal,
    Ash,
}

/// What is in the pools and the rivers, and whether it is a nice place to swim.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Liquid {
    None,
    Water,
    Lava,
    Swamp,
    /// bioluminescent shallows
    Glow,
}

impl Liquid {
    pub fn cols(self) -> (Rgba, Rgba, Rgba) {
        match self {
            Liquid::None | Liquid::Water => (hex("#2a6a9a"), hex("#153c62"), hex("#7ac8f0")),
            Liquid::Lava => (hex("#e0561f"), hex("#7a1e0c"), hex("#ffd27a")),
            Liquid::Swamp => (hex("#33452e"), hex("#1c2a1a"), hex("#6a8a4a")),
            Liquid::Glow => (hex("#1a5a7a"), hex("#0c2a44"), hex("#7affe0")),
        }
    }
    /// lava lights the room it is in
    pub fn light(self) -> Option<(f32, Rgba)> {
        match self {
            Liquid::Lava => Some((44.0, rgba(255, 130, 50, 0.55))),
            Liquid::Glow => Some((30.0, rgba(90, 220, 200, 0.40))),
            _ => None,
        }
    }
}

/// The shape the ground is carved into. Every map is rooms joined by corridors;
/// what changes is how many, how big and how wide the ways between them are.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    /// a handful of big halls and wide ways between them
    Open,
    /// proper rooms, deliberate corridors
    Rooms,
    /// many small chambers and narrow winding ways, plenty of dead ends
    Maze,
    /// rooms eaten into irregular caverns
    Caves,
}

pub struct BiomeDef {
    /// which biome this is. `biome()` finds a def by its index in `BIOMES`, so
    /// this is what keeps the table honest if a row is ever moved.
    pub kind: Biome,
    pub name: &'static str,
    /// what the atlas prints on the node itself
    pub short: &'static str,
    /// what the level is lit by — the single biggest thing that makes two maps
    /// look like different places
    pub ambient: Rgba,
    /// how much the exile's own light matters. A dark crypt is all torch; a
    /// desert at noon barely notices you are carrying one.
    pub light: f32,
    /// how hard the vignette closes in at the edges
    pub vignette: f32,
    /// the ground, and the two things that stain it
    pub ground: Rgba,
    pub accent_a: Rgba,
    pub accent_b: Rgba,
    /// the walls, in top face and side face
    pub wall_top: Rgba,
    pub wall_side: Rgba,
    pub style: TileStyle,
    pub liquid: Liquid,
    /// how much of the floor is given over to pools, 0 for none
    pub pools: f32,
    /// a river cut across the whole map, with bridges over it
    pub river: bool,
    pub layout: Layout,
    /// how big the map is, in tiles
    pub size: i32,
    /// what is standing about, and how often
    pub props: &'static [(PropKind, f32)],
    /// what covers the ground you cannot walk on — the walls of the map and
    /// everything beyond its edge. This is what the horizon is made of.
    pub edge: &'static [(PropKind, f32)],
    /// how many of those per thousand tiles of solid ground
    pub edge_density: u32,
    pub clutter: i32,
    pub torches: i32,
    /// what drifts through the air here, and how fast it rises
    pub motes: Rgba,
    pub mote_rate: f32,
    pub mote_rise: f32,
    /// which packs crawl out of the dark here
    pub packs: &'static [&'static str],
    pub desc: &'static str,
}

pub fn biome(b: Biome) -> &'static BiomeDef {
    use Layout::*;
    use PropKind::*;
    use TileStyle as TS;
    const DEFS: [BiomeDef; 13] = [
        BiomeDef {
            kind: Biome::Moor,
            name: "ASHEN MOOR",
            short: "MOOR",
            ambient: hex("#5b5880"),
            light: 1.0,
            vignette: 1.0,
            ground: hex("#242230"),
            accent_a: hex("#2c3a24"),
            accent_b: hex("#43121a"),
            wall_top: hex("#43405a"),
            wall_side: hex("#2c2a3c"),
            style: TS::Rock,
            liquid: Liquid::None,
            pools: 0.0,
            river: false,
            layout: Open,
            size: 74,
            props: &[
                (Grave, 3.0),
                (Bones, 3.0),
                (Rock, 3.0),
                (Tree, 2.0),
                (Shroom, 1.0),
                (PillarBroken, 1.0),
            ],
            edge: &[(Tree, 3.0), (Rock, 3.0), (PillarBroken, 2.0), (Grave, 1.5)],
            edge_density: 260,
            clutter: 95,
            torches: 22,
            motes: hex("#ff9a3c"),
            mote_rate: 5.0,
            mote_rise: 3.5,
            packs: &["zombies", "skeletons", "archers", "cultist", "bloaters"],
            desc: "OPEN GROUND UNDER A DEAD SKY. GRAVES, BROKEN PILLARS AND VERY LITTLE COVER.",
        },
        BiomeDef {
            kind: Biome::Crypt,
            name: "SUNKEN CRYPT",
            short: "CRYPT",
            ambient: hex("#33314a"),
            light: 1.0,
            vignette: 1.15,
            ground: hex("#1f1d29"),
            accent_a: hex("#26302a"),
            accent_b: hex("#43121a"),
            wall_top: hex("#3a3750"),
            wall_side: hex("#232135"),
            style: TS::Rock,
            liquid: Liquid::None,
            pools: 0.0,
            river: false,
            layout: Maze,
            size: 62,
            props: &[(Grave, 4.0), (Bones, 4.0), (Pillar, 2.0), (PillarBroken, 2.0)],
            edge: &[(Pillar, 3.0), (Rock, 4.0), (PillarBroken, 3.0), (Bones, 1.5)],
            edge_density: 210,
            clutter: 110,
            torches: 40,
            motes: hex("#6a6480"),
            mote_rate: 2.0,
            mote_rise: 1.5,
            packs: &["skeletons", "skeletons", "zombies", "cultist", "archers"],
            desc: "CLOSE, DARK AND FULL OF THE DEAD. TORCHLIGHT ONLY GOES SO FAR DOWN HERE.",
        },
        BiomeDef {
            kind: Biome::Grove,
            name: "ROTTING GROVE",
            short: "GROVE",
            ambient: hex("#4a6450"),
            light: 0.85,
            vignette: 1.0,
            ground: hex("#242a26"),
            accent_a: hex("#2c3a24"),
            accent_b: hex("#3a2c1a"),
            wall_top: hex("#4a5e42"),
            wall_side: hex("#232c22"),
            style: TS::Jungle,
            liquid: Liquid::None,
            pools: 0.0,
            river: false,
            layout: Caves,
            size: 78,
            props: &[(Tree, 6.0), (Shroom, 2.0), (Bones, 1.5), (Rock, 1.5), (Fern, 2.0)],
            edge: &[(Tree, 6.0), (Shroom, 2.0), (Rock, 2.0)],
            edge_density: 380,
            clutter: 120,
            torches: 14,
            motes: hex("#8ac86a"),
            mote_rate: 4.0,
            mote_rise: 2.0,
            packs: &["zombies", "zombies", "bloaters", "beetles", "archers"],
            desc: "TREES THAT DIED STANDING AND NEVER FELL. THICK COVER, AND THINGS BEHIND IT.",
        },
        // ---- the bright ones --------------------------------------------------
        // ---- the bright ones, where the sun actually reaches -------------
        BiomeDef {
            kind: Biome::Desert,
            name: "SCORCHED DESERT",
            short: "DESERT",
            ambient: hex("#d8bc8a"),
            light: 0.18,
            vignette: 0.35,
            ground: hex("#c2a373"),
            accent_a: hex("#a8865a"),
            accent_b: hex("#d8c49a"),
            wall_top: hex("#dfc28c"),
            wall_side: hex("#8a6f44"),
            style: TS::Sand,
            liquid: Liquid::Water,
            pools: 0.5,
            river: false,
            layout: Open,
            size: 86,
            props: &[
                (Cactus, 4.0),
                (CactusSmall, 3.0),
                (DeadBush, 3.0),
                (DesertRock, 3.0),
                (Bones, 2.0),
                (PalmTree, 1.0),
            ],
            edge: &[(DesertRock, 5.0), (Cactus, 3.0), (DeadBush, 2.0), (PalmTree, 1.0)],
            edge_density: 300,
            clutter: 100,
            torches: 4,
            motes: hex("#e8d0a0"),
            mote_rate: 7.0,
            mote_rise: 0.6,
            packs: &["scorpions", "serpents", "beetles", "scorpions", "skeletons"],
            desc: "WHITE SUN, NO SHADE AND A HORIZON THAT DOES NOT MOVE. THE SPRINGS ARE WORTH FINDING.",
        },
        BiomeDef {
            kind: Biome::Frost,
            name: "FROZEN WASTE",
            short: "FROST",
            ambient: hex("#aec4dc"),
            light: 0.3,
            vignette: 0.5,
            ground: hex("#b6c6d6"),
            accent_a: hex("#dce8f4"),
            accent_b: hex("#8aa4c0"),
            wall_top: hex("#cfe0ee"),
            wall_side: hex("#7d95ad"),
            style: TS::Snow,
            liquid: Liquid::Water,
            pools: 0.6,
            river: false,
            layout: Rooms,
            size: 72,
            props: &[
                (SnowTree, 4.0),
                (IceSpike, 3.0),
                (Snowdrift, 4.0),
                (FrozenRock, 3.0),
                (Bones, 1.0),
            ],
            edge: &[(SnowTree, 4.0), (IceSpike, 4.0), (FrozenRock, 3.0), (Snowdrift, 3.0)],
            edge_density: 320,
            clutter: 100,
            torches: 8,
            motes: hex("#eaf4ff"),
            mote_rate: 12.0,
            mote_rise: -2.0,
            packs: &["frostwisps", "skeletons", "frostwisps", "beetles", "archers"],
            desc: "SNOW OVER BLACK ICE, AND SOMETHING PALE MOVING THROUGH THE WHITEOUT.",
        },
        // ---- fire, green and glow ------------------------------------------
        BiomeDef {
            kind: Biome::Volcano,
            name: "VOLCANIC CALDERA",
            short: "MAGMA",
            ambient: hex("#7a4232"),
            light: 0.55,
            vignette: 0.9,
            ground: hex("#2e2226"),
            accent_a: hex("#43261e"),
            accent_b: hex("#6a2a14"),
            wall_top: hex("#453036"),
            wall_side: hex("#241a1e"),
            style: TS::Basalt,
            liquid: Liquid::Lava,
            pools: 0.9,
            river: true,
            layout: Caves,
            size: 80,
            props: &[
                (LavaRock, 4.0),
                (MagmaVent, 2.0),
                (CharredTree, 3.0),
                (Obsidian, 3.0),
                (Bones, 1.0),
            ],
            edge: &[(LavaRock, 5.0), (Obsidian, 4.0), (CharredTree, 3.0)],
            edge_density: 300,
            clutter: 100,
            torches: 0,
            motes: hex("#ff7a2a"),
            mote_rate: 16.0,
            mote_rise: 5.0,
            packs: &["magmahounds", "magmahounds", "skeletons", "bloaters", "scorpions"],
            desc: "BLACK GLASS AND RIVERS OF FIRE. THE BRIDGES OVER THEM ARE NOT WIDE.",
        },
        BiomeDef {
            kind: Biome::Jungle,
            name: "VERDANT JUNGLE",
            short: "JUNGLE",
            ambient: hex("#5e8a52"),
            light: 0.45,
            vignette: 0.75,
            ground: hex("#2f4a2c"),
            accent_a: hex("#3d6234"),
            accent_b: hex("#5a4426"),
            wall_top: hex("#4d7043"),
            wall_side: hex("#22301f"),
            style: TS::Jungle,
            liquid: Liquid::Water,
            pools: 0.5,
            river: true,
            layout: Caves,
            size: 82,
            props: &[
                (JungleTree, 5.0),
                (Fern, 5.0),
                (Reeds, 2.5),
                (Rock, 1.5),
                (Shroom, 1.5),
            ],
            edge: &[(JungleTree, 7.0), (Fern, 3.0), (Rock, 1.5)],
            edge_density: 420,
            clutter: 150,
            torches: 6,
            motes: hex("#b8e88a"),
            mote_rate: 6.0,
            mote_rise: 1.2,
            packs: &["stalkers", "serpents", "beetles", "stalkers", "zombies"],
            desc: "RAIN THAT NEVER REACHES THE FLOOR, RIVERS THAT DO, AND BRIDGES OVER BOTH.",
        },
        BiomeDef {
            kind: Biome::Luminous,
            name: "LUMINOUS SHORE",
            short: "LUMEN",
            ambient: hex("#3f6a86"),
            light: 0.5,
            vignette: 0.85,
            ground: hex("#b8a880"),
            accent_a: hex("#2f5a52"),
            accent_b: hex("#3a7a86"),
            wall_top: hex("#3a5a64"),
            wall_side: hex("#1e3038"),
            style: TS::Sand,
            liquid: Liquid::Glow,
            pools: 1.4,
            river: true,
            layout: Caves,
            size: 80,
            props: &[
                (GlowMushroom, 4.0),
                (GlowFlower, 4.0),
                (Coral, 3.0),
                (JungleTree, 2.5),
                (Reeds, 2.0),
            ],
            edge: &[(JungleTree, 4.0), (GlowMushroom, 3.0), (Coral, 3.0), (GlowFlower, 2.0)],
            edge_density: 340,
            clutter: 130,
            torches: 0,
            motes: hex("#7affe0"),
            mote_rate: 14.0,
            mote_rise: 0.8,
            packs: &["stalkers", "serpents", "beetles", "cultist", "frostwisps"],
            desc: "SAND, WARM SHALLOWS FULL OF LIGHT, AND FIREFLIES OVER ALL OF IT.",
        },
        // ---- the old dark ones ---------------------------------------------------
        // ---- the old dark ones ----------------------------------------------
        BiomeDef {
            kind: Biome::Ruins,
            name: "VAAL RUINS",
            short: "RUINS",
            ambient: hex("#5a4a78"),
            light: 0.85,
            vignette: 1.0,
            ground: hex("#2a2438"),
            accent_a: hex("#2c3a24"),
            accent_b: hex("#4a2050"),
            wall_top: hex("#4c4266"),
            wall_side: hex("#2b2540"),
            style: TS::Rock,
            liquid: Liquid::None,
            pools: 0.0,
            river: false,
            layout: Rooms,
            size: 76,
            props: &[
                (Pillar, 5.0),
                (Obelisk, 2.0),
                (PillarBroken, 4.0),
                (Grave, 2.0),
                (Bones, 2.0),
            ],
            edge: &[(Pillar, 4.0), (Obelisk, 2.0), (PillarBroken, 4.0), (Rock, 2.0)],
            edge_density: 250,
            clutter: 95,
            torches: 26,
            motes: hex("#c86bff"),
            mote_rate: 4.0,
            mote_rise: 2.5,
            packs: &["cultist", "cultist", "skeletons", "archers", "zombies"],
            desc: "PILLARS THAT WERE OLD BEFORE THE EMPIRE. SOMETHING IS STILL AWAKE IN THEM.",
        },
        BiomeDef {
            kind: Biome::Marsh,
            name: "DROWNED MARSH",
            short: "MARSH",
            ambient: hex("#3e5a62"),
            light: 0.7,
            vignette: 1.0,
            ground: hex("#283026"),
            accent_a: hex("#33452e"),
            accent_b: hex("#2a3a3a"),
            wall_top: hex("#465a49"),
            wall_side: hex("#1f2823"),
            style: TS::Jungle,
            liquid: Liquid::Swamp,
            pools: 1.2,
            river: true,
            layout: Caves,
            size: 80,
            props: &[
                (Reeds, 5.0),
                (Tree, 3.0),
                (Shroom, 2.0),
                (Bones, 2.0),
                (Fern, 2.0),
            ],
            edge: &[(Tree, 4.0), (Reeds, 4.0), (Shroom, 2.0), (Rock, 2.0)],
            edge_density: 340,
            clutter: 130,
            torches: 12,
            motes: hex("#8aa87a"),
            mote_rate: 5.0,
            mote_rise: 1.0,
            packs: &["zombies", "bloaters", "serpents", "cultist", "beetles"],
            desc: "WATERLOGGED AND SLOW. EVERY STEP IS WATCHED FROM SOMEWHERE IN THE REEDS.",
        },
        BiomeDef {
            kind: Biome::Peak,
            name: "ASHFALL PEAK",
            short: "PEAK",
            ambient: hex("#6a5a6e"),
            light: 0.7,
            vignette: 0.9,
            ground: hex("#3a3440"),
            accent_a: hex("#4a4450"),
            accent_b: hex("#2a2430"),
            wall_top: hex("#524a5c"),
            wall_side: hex("#312c3a"),
            style: TS::Ash,
            liquid: Liquid::None,
            pools: 0.0,
            river: false,
            layout: Maze,
            size: 70,
            props: &[
                (Rock, 4.0),
                (CharredTree, 3.0),
                (Bones, 2.0),
                (PillarBroken, 2.0),
                (IceSpike, 1.0),
            ],
            edge: &[(Rock, 5.0), (CharredTree, 3.0), (IceSpike, 2.0), (PillarBroken, 2.0)],
            edge_density: 300,
            clutter: 100,
            torches: 20,
            motes: hex("#c8bcc8"),
            mote_rate: 10.0,
            mote_rise: -1.2,
            packs: &["archers", "cultist", "skeletons", "frostwisps", "bloaters"],
            desc: "HIGH, COLD AND OPEN TO THE ASH. THE THINGS UP HERE ARE THE ONES THAT CLIMBED.",
        },
        BiomeDef {
            kind: Biome::Salt,
            name: "SALT FLATS",
            short: "SALT",
            ambient: hex("#cfd0c8"),
            light: 0.2,
            vignette: 0.4,
            ground: hex("#cdc9b6"),
            accent_a: hex("#e6e2d2"),
            accent_b: hex("#a89e86"),
            wall_top: hex("#f0ecdc"),
            wall_side: hex("#9a927c"),
            style: TS::Salt,
            liquid: Liquid::Water,
            pools: 0.35,
            river: false,
            layout: Open,
            size: 88,
            props: &[
                (SaltCrystal, 5.0),
                (Bones, 3.0),
                (DeadBush, 2.0),
                (DesertRock, 2.0),
            ],
            edge: &[(SaltCrystal, 5.0), (DesertRock, 3.0), (DeadBush, 2.0)],
            edge_density: 260,
            clutter: 70,
            torches: 5,
            motes: hex("#f0ece0"),
            mote_rate: 5.0,
            mote_rise: 0.4,
            packs: &["serpents", "skeletons", "scorpions", "archers", "bloaters"],
            desc: "A DRY WHITE PAN THAT GOES ON FOREVER. EVERY FOOTPRINT SHOWS, INCLUDING THEIRS.",
        },
        // ---- fire and green ----------------------------------------------------
        BiomeDef {
            kind: Biome::Fungal,
            name: "FUNGAL DEPTHS",
            short: "FUNGAL",
            ambient: hex("#4a3a68"),
            light: 0.7,
            vignette: 1.1,
            ground: hex("#2b2436"),
            accent_a: hex("#3d2a52"),
            accent_b: hex("#2a4a4a"),
            wall_top: hex("#453a5e"),
            wall_side: hex("#251f34"),
            style: TS::Fungal,
            liquid: Liquid::Glow,
            pools: 0.6,
            river: false,
            layout: Maze,
            size: 66,
            props: &[
                (FungalCap, 4.0),
                (GlowMushroom, 4.0),
                (Shroom, 3.0),
                (Rock, 2.0),
                (Bones, 1.0),
            ],
            edge: &[(FungalCap, 4.0), (GlowMushroom, 4.0), (Shroom, 3.0), (Rock, 2.0)],
            edge_density: 360,
            clutter: 120,
            torches: 6,
            motes: hex("#c86bff"),
            mote_rate: 9.0,
            mote_rise: 1.6,
            packs: &["beetles", "bloaters", "stalkers", "serpents", "cultist"],
            desc: "A WARREN UNDER THE ROOTS, LIT BY WHAT GROWS ON THE WALLS. NARROW, AND CROWDED.",
        },
    ];
    let d = &DEFS[BIOMES.iter().position(|k| *k == b).unwrap()];
    debug_assert_eq!(d.kind, b, "the biome table is out of step with BIOMES");
    d
}

/// The colour the atlas marks a node of this biome with.
pub fn biome_col(b: Biome) -> Rgba {
    match b {
        Biome::Moor => hex("#8a86a8"),
        Biome::Crypt => hex("#6a6488"),
        Biome::Grove => hex("#6a9a5a"),
        Biome::Desert => hex("#e0bc70"),
        Biome::Frost => hex("#a8d8f0"),
        Biome::Volcano => hex("#e05a2a"),
        Biome::Jungle => hex("#4aba5a"),
        Biome::Luminous => hex("#5ae8d0"),
        Biome::Ruins => hex("#b06bff"),
        Biome::Marsh => hex("#5a8a7a"),
        Biome::Peak => hex("#c8b8c8"),
        Biome::Salt => hex("#e8e4d0"),
        Biome::Fungal => hex("#c86bff"),
    }
}

const PREFIX: [&str; 16] = [
    "FORGOTTEN",
    "SHATTERED",
    "WEEPING",
    "BLACKENED",
    "HOLLOW",
    "CURSED",
    "SILENT",
    "DROWNED",
    "BURNING",
    "FORSAKEN",
    "ROTTED",
    "GRIM",
    "SUNDERED",
    "STARVED",
    "WITHERED",
    "BLIGHTED",
];

// --- the atlas --------------------------------------------------------------

pub struct AtlasNode {
    /// position in view pixels — the whole atlas is drawn without panning
    pub x: f32,
    pub y: f32,
    pub name: String,
    pub biome: Biome,
    pub tier: u32,
    pub goal: u32,
    pub completed: bool,
    pub seed: u32,
    pub links: Vec<usize>,
}

pub struct Atlas {
    pub nodes: Vec<AtlasNode>,
    pub hover: i32,
    /// the node the exile is standing on, for the "you are here" marker
    pub at: usize,
}

/// The map being run right now.
pub struct Level {
    pub node: usize,
    pub biome: Biome,
    pub tier: u32,
    pub name: String,
    pub goal: u32,
    pub kills: u32,
    /// where the way home opened, once the quota was met
    pub portal: Option<(f32, f32)>,
}

const AX0: f32 = 30.0;
const AX1: f32 = 452.0;
const AY0: f32 = 48.0;
const AY1: f32 = 244.0;
const MIN_SEP: f32 = 33.0;

pub fn gen_atlas(rng: &mut Rng) -> Atlas {
    let mut pts: Vec<(f32, f32)> = Vec::new();
    let mut tries = 0;
    while pts.len() < 26 && tries < 4000 {
        tries += 1;
        let x = rng.range(AX0, AX1);
        let y = rng.range(AY0, AY1);
        if pts.iter().any(|p| dist(x, y, p.0, p.1) < MIN_SEP) {
            continue;
        }
        pts.push((x, y));
    }
    // the nearest node to the middle is where the exile starts
    let cx = (AX0 + AX1) / 2.0;
    let cy = (AY0 + AY1) / 2.0;
    let mut order: Vec<usize> = (0..pts.len()).collect();
    order.sort_by(|a, b| {
        let da = dist(pts[*a].0, pts[*a].1, cx, cy);
        let db = dist(pts[*b].0, pts[*b].1, cx, cy);
        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
    });
    // rebuild the list centre-outwards, so index 0 is the middle and tiers rise
    let pts: Vec<(f32, f32)> = order.iter().map(|i| pts[*i]).collect();
    let far = pts
        .iter()
        .map(|p| dist(p.0, p.1, cx, cy))
        .fold(1.0f32, f32::max);

    let mut nodes: Vec<AtlasNode> = Vec::new();
    for (i, (x, y)) in pts.iter().copied().enumerate() {
        let b = BIOMES[(rng.f() * BIOMES.len() as f32) as usize % BIOMES.len()];
        // difficulty rises as you walk away from where you started
        let tier = (1.0 + (dist(x, y, cx, cy) / far) * 7.0).round() as u32;
        let name = if i == 0 {
            format!("THE {}", biome(b).name)
        } else {
            format!("{} {}", PREFIX[(rng.f() * 16.0) as usize % 16], biome(b).name)
        };
        nodes.push(AtlasNode {
            x,
            y,
            name,
            biome: b,
            tier,
            goal: 16 + tier * 5,
            completed: false,
            seed: (rng.f() * 1e9) as u32,
            links: Vec::new(),
        });
    }

    // link each node to its two or three nearest neighbours, so the atlas reads
    // as a road network rather than a handful of dots
    for i in 0..nodes.len() {
        let mut near: Vec<(f32, usize)> = (0..nodes.len())
            .filter(|j| *j != i)
            .map(|j| (dist(nodes[i].x, nodes[i].y, nodes[j].x, nodes[j].y), j))
            .collect();
        near.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, j) in near.iter().take(3) {
            if !nodes[i].links.contains(j) {
                nodes[i].links.push(*j);
            }
            if !nodes[*j].links.contains(&i) {
                nodes[*j].links.push(i);
            }
        }
    }

    Atlas {
        nodes,
        hover: -1,
        at: 0,
    }
}

impl Atlas {
    pub fn node_at(&self, mx: f32, my: f32) -> i32 {
        for (i, n) in self.nodes.iter().enumerate() {
            if dist(mx, my, n.x, n.y) < 9.0 {
                return i as i32;
            }
        }
        -1
    }

    pub fn done(&self) -> usize {
        self.nodes.iter().filter(|n| n.completed).count()
    }
}

pub fn make_level(node: usize, n: &AtlasNode) -> Level {
    Level {
        node,
        biome: n.biome,
        tier: n.tier,
        name: n.name.clone(),
        goal: n.goal,
        kills: 0,
        portal: None,
    }
}

// --- drawing ----------------------------------------------------------------

fn tier_col(tier: u32) -> Rgba {
    match tier {
        0..=2 => hex("#8ac86a"),
        3..=4 => hex("#c8c86a"),
        5..=6 => hex("#e0904a"),
        _ => hex("#e05a3a"),
    }
}

pub fn draw(c: &mut Canvas, atlas: &Atlas, time: f32, level_cleared: Option<&str>) {
    c.fill(hex("#0a0912"));

    // a faint drift of ash over the whole thing, so it is not a flat plate
    for i in 0..90 {
        let fi = i as f32;
        let x = ((fi * 71.3 + time * 6.0) % VIEW_WF).floor();
        let y = ((fi * 43.7 + time * 2.0) % VIEW_HF).floor();
        c.alpha = 0.10 + 0.06 * ((fi + time) * 1.7).sin();
        c.fill_rect(x, y, 1.0, 1.0, hex("#6a6480"));
    }
    c.alpha = 1.0;

    // roads first, so the nodes sit on top of them
    for (i, n) in atlas.nodes.iter().enumerate() {
        for &j in &n.links {
            if j < i {
                continue; // draw each road once
            }
            let m = &atlas.nodes[j];
            let both = n.completed && m.completed;
            c.alpha = if both { 0.55 } else { 0.22 };
            c.pline(
                n.x,
                n.y,
                m.x,
                m.y,
                if both { hex("#c8a05a") } else { hex("#3a3446") },
                1,
            );
        }
    }
    c.alpha = 1.0;

    for (i, n) in atlas.nodes.iter().enumerate() {
        let hot = atlas.hover == i as i32;
        let bcol = biome_col(n.biome);
        let tcol = tier_col(n.tier);
        // the diamond is the biome; the ring around it is how hard it is
        let r = if hot { 6.0 } else { 4.0 };
        for dy in -(r as i32)..=(r as i32) {
            let w = r - dy.abs() as f32;
            c.fill_rect(n.x - w, n.y + dy as f32, w * 2.0 + 1.0, 1.0, hex("#0c0a14"));
        }
        let ri = r - 1.0;
        for dy in -(ri as i32)..=(ri as i32) {
            let w = ri - dy.abs() as f32;
            c.fill_rect(
                n.x - w,
                n.y + dy as f32,
                w * 2.0 + 1.0,
                1.0,
                if n.completed { shade(bcol, 0.55) } else { bcol },
            );
        }
        // the tier ring
        c.alpha = if n.completed { 0.35 } else { 0.85 };
        for k in 0..4 {
            let a = k as f32 * TAU / 4.0 + PI / 4.0;
            c.fill_rect(
                (n.x + a.cos() * (r + 1.5)).round(),
                (n.y + a.sin() * (r + 1.5)).round(),
                1.0,
                1.0,
                tcol,
            );
        }
        c.alpha = 1.0;
        if n.completed {
            // a struck-through node: the map is spent
            c.pline(n.x - 3.0, n.y - 3.0, n.x + 3.0, n.y + 3.0, hex("#0c0a14"), 1);
            c.pline(n.x - 3.0, n.y + 3.0, n.x + 3.0, n.y - 3.0, hex("#0c0a14"), 1);
        }
        // what kind of place it is, written under it
        c.text_s(
            biome(n.biome).short,
            n.x,
            n.y + r + 3.0,
            if n.completed {
                hex("#4a4456")
            } else if hot {
                hex("#f0e8d8")
            } else {
                shade(bcol, 0.85)
            },
            1.0,
            Align::Center,
        );
        if atlas.at == i {
            // you are here
            c.alpha = 0.6 + 0.4 * (time * 4.0).sin();
            c.stroke_ellipse(n.x, n.y, 9.0, 9.0, 1.0, hex("#f0e8d8"));
            c.alpha = 1.0;
        }
        if hot {
            c.alpha = 0.5 + 0.3 * (time * 8.0).sin();
            c.stroke_ellipse(n.x, n.y, 8.0, 8.0, 1.0, hex("#ffd24a"));
            c.alpha = 1.0;
        }
    }

    // header
    c.fill_rect(0.0, 0.0, VIEW_WF, 34.0, rgba(5, 4, 9, 0.85));
    c.fill_rect(0.0, 34.0, VIEW_WF, 1.0, hex("#3a3446"));
    c.text_s("THE ATLAS", 8.0, 7.0, hex("#ffd24a"), 2.0, Align::Left);
    c.text_s(
        &format!(
            "{} OF {} MAPS CLEARED",
            atlas.done(),
            atlas.nodes.len()
        ),
        8.0,
        22.0,
        hex("#8a806c"),
        1.0,
        Align::Left,
    );
    c.text_s(
        "CLICK A NODE TO ENTER IT",
        VIEW_WF - 8.0,
        7.0,
        hex("#c8b98a"),
        1.0,
        Align::Right,
    );
    c.text_s(
        "P STATS   R INVENTORY   G LIBRARY   T TREE   ESC MENU",
        VIEW_WF - 8.0,
        18.0,
        hex("#6a6478"),
        1.0,
        Align::Right,
    );

    if let Some(name) = level_cleared {
        c.text_s(
            &format!("{} CLEARED", name),
            VIEW_WF / 2.0,
            VIEW_HF - 26.0,
            hex("#ffd24a"),
            1.0,
            Align::Center,
        );
    }

    // the hovered node's card, pinned to the bottom so it never covers the map
    if atlas.hover >= 0 {
        let n = &atlas.nodes[atlas.hover as usize];
        let d = biome(n.biome);
        let bw = 250.0;
        let bx = clamp(n.x - bw / 2.0, 4.0, VIEW_WF - bw - 4.0);
        let by = VIEW_HF - 52.0;
        c.fill_rect(bx, by, bw, 48.0, rgba(5, 4, 9, 0.94));
        c.stroke_rect(bx + 0.5, by + 0.5, bw - 1.0, 47.0, 1.0, hex("#3a3446"));
        c.text_s(&n.name, bx + 5.0, by + 5.0, biome_col(n.biome), 1.0, Align::Left);
        c.text_s(
            &format!(
                "TIER {}  -  SLAY {}  -  {}",
                n.tier,
                n.goal,
                if n.completed { "CLEARED" } else { "UNTOUCHED" }
            ),
            bx + 5.0,
            by + 15.0,
            tier_col(n.tier),
            1.0,
            Align::Left,
        );
        // the flavour, wrapped by hand because the font has no measure-and-wrap
        for (i, line) in wrap(d.desc, 40).into_iter().enumerate().take(3) {
            c.text_s(
                &line,
                bx + 5.0,
                by + 26.0 + i as f32 * 8.0,
                hex("#6a6478"),
                1.0,
                Align::Left,
            );
        }
    }
}

/// Break a line of text into chunks of at most `n` characters, on spaces.
pub fn wrap(s: &str, n: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for w in s.split_whitespace() {
        if !cur.is_empty() && cur.chars().count() + 1 + w.chars().count() > n {
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}
