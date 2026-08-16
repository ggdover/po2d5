// ---------------------------------------------------------------------------
// atlas.rs — the atlas of worlds. A scatter of nodes over a dead landscape;
// each one is a map you can drop into. Pick a node, kill your way to the
// quota, and a portal opens to bring you back here with the node marked done.
// ---------------------------------------------------------------------------

use crate::canvas::Canvas;
use crate::util::*;

// --- biomes -----------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Biome {
    Moor,
    Crypt,
    Grove,
    Wastes,
    Cavern,
    Ruins,
    Marsh,
    Peak,
}

pub const BIOMES: [Biome; 8] = [
    Biome::Moor,
    Biome::Crypt,
    Biome::Grove,
    Biome::Wastes,
    Biome::Cavern,
    Biome::Ruins,
    Biome::Marsh,
    Biome::Peak,
];

pub struct BiomeDef {
    pub name: &'static str,
    /// what the level is lit by — the single biggest thing that makes two maps
    /// look like different places
    pub ambient: Rgba,
    /// how big the map is, in tiles
    pub size: i32,
    /// chance a ground tile is mossy, and that it is bloodstained
    pub moss: f32,
    pub blood: f32,
    /// how many ruin sites, scattered props and torches to drop
    pub sites: i32,
    pub clutter: i32,
    pub torches: i32,
    /// which ruin kinds this biome builds
    pub layouts: &'static [&'static str],
    /// how thick the trees are
    pub trees: f32,
    /// which packs crawl out of the dark here
    pub packs: &'static [&'static str],
    pub desc: &'static str,
}

pub fn biome(b: Biome) -> &'static BiomeDef {
    const DEFS: [BiomeDef; 8] = [
        BiomeDef {
            name: "ASHEN MOOR",
            ambient: hex("#5b5880"),
            size: 72,
            moss: 0.5,
            blood: 0.3,
            sites: 9,
            clutter: 46,
            torches: 22,
            layouts: &["circle", "graveyard", "grove", "circle", "graveyard"],
            trees: 1.0,
            packs: &["zombies", "skeletons", "archers", "cultist", "bloaters"],
            desc: "OPEN GROUND UNDER A DEAD SKY. GRAVES, BROKEN PILLARS AND VERY LITTLE COVER.",
        },
        BiomeDef {
            name: "SUNKEN CRYPT",
            ambient: hex("#3c3a56"),
            size: 58,
            moss: 0.1,
            blood: 1.4,
            sites: 12,
            clutter: 60,
            torches: 30,
            layouts: &["graveyard", "graveyard", "circle"],
            trees: 0.0,
            packs: &["skeletons", "skeletons", "zombies", "cultist", "archers"],
            desc: "CLOSE, DARK AND FULL OF THE DEAD. TORCHLIGHT ONLY GOES SO FAR DOWN HERE.",
        },
        BiomeDef {
            name: "ROTTING GROVE",
            ambient: hex("#4a6450"),
            size: 76,
            moss: 2.2,
            blood: 0.2,
            sites: 8,
            clutter: 40,
            torches: 12,
            layouts: &["grove", "grove", "circle"],
            trees: 3.0,
            packs: &["zombies", "zombies", "bloaters", "bloaters", "archers"],
            desc: "TREES THAT DIED STANDING AND NEVER FELL. THICK COVER, AND THINGS BEHIND IT.",
        },
        BiomeDef {
            name: "CINDER WASTES",
            ambient: hex("#7a5850"),
            size: 84,
            moss: 0.0,
            blood: 0.6,
            sites: 6,
            clutter: 28,
            torches: 16,
            layouts: &["circle", "circle"],
            trees: 0.2,
            packs: &["archers", "archers", "skeletons", "cultist", "bloaters"],
            desc: "BURNT FLAT TO THE HORIZON. NOWHERE TO HIDE, FROM THEM OR FROM YOU.",
        },
        BiomeDef {
            name: "HOLLOW CAVERN",
            ambient: hex("#2e3450"),
            size: 54,
            moss: 0.8,
            blood: 0.8,
            sites: 10,
            clutter: 74,
            torches: 26,
            layouts: &["circle", "graveyard"],
            trees: 0.0,
            packs: &["bloaters", "bloaters", "zombies", "skeletons", "skeletons"],
            desc: "A WARREN OF STONE. NARROW, CROWDED, AND A BAD PLACE TO BE SURROUNDED.",
        },
        BiomeDef {
            name: "VAAL RUINS",
            ambient: hex("#5a4a78"),
            size: 70,
            moss: 0.4,
            blood: 0.5,
            sites: 13,
            clutter: 38,
            torches: 24,
            layouts: &["circle", "circle", "graveyard"],
            trees: 0.3,
            packs: &["cultist", "cultist", "skeletons", "archers", "zombies"],
            desc: "PILLARS THAT WERE OLD BEFORE THE EMPIRE. SOMETHING IS STILL AWAKE IN THEM.",
        },
        BiomeDef {
            name: "DROWNED MARSH",
            ambient: hex("#3e5a62"),
            size: 78,
            moss: 2.6,
            blood: 0.4,
            sites: 7,
            clutter: 52,
            torches: 14,
            layouts: &["grove", "graveyard", "grove"],
            trees: 2.0,
            packs: &["zombies", "bloaters", "zombies", "cultist", "skeletons"],
            desc: "WATERLOGGED AND SLOW. EVERY STEP IS WATCHED FROM SOMEWHERE IN THE REEDS.",
        },
        BiomeDef {
            name: "ASHFALL PEAK",
            ambient: hex("#6a5a6e"),
            size: 66,
            moss: 0.1,
            blood: 0.7,
            sites: 10,
            clutter: 44,
            torches: 20,
            layouts: &["circle", "grove", "circle"],
            trees: 0.6,
            packs: &["archers", "cultist", "skeletons", "skeletons", "bloaters"],
            desc: "HIGH, COLD AND OPEN TO THE ASH. THE THINGS UP HERE ARE THE ONES THAT CLIMBED.",
        },
    ];
    &DEFS[BIOMES.iter().position(|k| *k == b).unwrap()]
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
        let col = if n.completed {
            hex("#c8a05a")
        } else {
            tier_col(n.tier)
        };
        // a diamond, because everything else on screen is a rectangle
        let r = if hot { 6.0 } else { 4.0 };
        for dy in -(r as i32)..=(r as i32) {
            let w = r - dy.abs() as f32;
            c.fill_rect(n.x - w, n.y + dy as f32, w * 2.0 + 1.0, 1.0, hex("#0c0a14"));
        }
        let ri = r - 1.0;
        for dy in -(ri as i32)..=(ri as i32) {
            let w = ri - dy.abs() as f32;
            c.fill_rect(n.x - w, n.y + dy as f32, w * 2.0 + 1.0, 1.0, col);
        }
        if n.completed {
            // a struck-through node: the map is spent
            c.pline(n.x - 3.0, n.y - 3.0, n.x + 3.0, n.y + 3.0, hex("#0c0a14"), 1);
            c.pline(n.x - 3.0, n.y + 3.0, n.x + 3.0, n.y - 3.0, hex("#0c0a14"), 1);
        }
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
        c.text_s(&n.name, bx + 5.0, by + 5.0, tier_col(n.tier), 1.0, Align::Left);
        c.text_s(
            &format!(
                "TIER {}  -  SLAY {}  -  {}",
                n.tier,
                n.goal,
                if n.completed { "CLEARED" } else { "UNTOUCHED" }
            ),
            bx + 5.0,
            by + 15.0,
            hex("#8a806c"),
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
