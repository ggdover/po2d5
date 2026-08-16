// ---------------------------------------------------------------------------
// items.rs — modular gear. Every item carries its stats AND the pixel-art
// parameters the sprite baker draws it with, so equipping an item re-bakes the
// player sheet and the character visibly changes.
// ---------------------------------------------------------------------------

use crate::util::*;
use std::sync::OnceLock;

pub const TIER_COL: [Rgba; 3] = [hex("#a8a08c"), hex("#7fb8ff"), hex("#ffd24a")];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlotKind {
    Helm,
    Body,
    Weapon,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WClass {
    None,
    Sword,
    Axe,
    Mace,
    Staff,
    Bow,
    Crossbow,
}

impl WClass {
    pub fn hafted(self) -> bool {
        matches!(
            self,
            WClass::Sword | WClass::Axe | WClass::Mace | WClass::Staff
        )
    }
    pub fn ranged(self) -> bool {
        matches!(self, WClass::Bow | WClass::Crossbow)
    }
    pub fn name(self) -> &'static str {
        match self {
            WClass::None => "NONE",
            WClass::Sword => "SWORD",
            WClass::Axe => "AXE",
            WClass::Mace => "MACE",
            WClass::Staff => "STAFF",
            WClass::Bow => "BOW",
            WClass::Crossbow => "CROSSBOW",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HelmShape {
    Hood,
    Cap,
    Helm,
    Horned,
    Great,
    Crown,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BodyStyle {
    Rags,
    Leather,
    Mail,
    Plate,
    Robe,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProjKind {
    Fireball,
    Frostbolt,
    Knife,
    Arrow,
    Bolt,
    Cultbolt,
    Spark,
    BallLightning,
    Venom,
}

pub const PROJ_KINDS: [ProjKind; 9] = [
    ProjKind::Fireball,
    ProjKind::Frostbolt,
    ProjKind::Knife,
    ProjKind::Arrow,
    ProjKind::Bolt,
    ProjKind::Cultbolt,
    ProjKind::Spark,
    ProjKind::BallLightning,
    ProjKind::Venom,
];

/// The pixel-art parameters `drawWeaponShape` reads.
#[derive(Clone, Copy)]
pub struct WpnArt {
    pub class: WClass,
    pub len: f32,
    pub head: f32, // 0 = no mass hung on the haft
    pub steel: Rgba,
    pub edge: Rgba,
    pub wood: Rgba,
    pub trim: Rgba,
    pub glow: Option<Rgba>,
}

impl Default for WpnArt {
    fn default() -> Self {
        WpnArt {
            class: WClass::None,
            len: 10.0,
            head: 0.0,
            steel: hex("#c8d2dd"),
            edge: hex("#f0f6ff"),
            wood: hex("#5a4632"),
            trim: hex("#8a6a3a"),
            glow: None,
        }
    }
}

/// Gear bonuses. Multiplicative for dmg/spell/speed, additive for everything
/// that is a flat pool or a flat defence.
#[derive(Clone, Copy)]
pub struct Mods {
    pub dmg: f32,
    pub spell: f32,
    pub speed: f32,
    pub life: f32,
    pub mana: f32,
    pub armour: f32,
    pub evasion: f32,
    pub es: f32,
}

impl Default for Mods {
    fn default() -> Self {
        Mods {
            dmg: 1.0,
            spell: 1.0,
            speed: 1.0,
            life: 0.0,
            mana: 0.0,
            armour: 0.0,
            evasion: 0.0,
            es: 0.0,
        }
    }
}

/// Palette overrides an item paints onto the actor palette.
#[derive(Clone, Copy, Default)]
pub struct PalOverride {
    pub cloth: Option<Rgba>,
    pub cloth_d: Option<Rgba>,
    pub sleeve: Option<Rgba>,
    pub belt: Option<Rgba>,
    pub trim: Option<Rgba>,
    pub hood: Option<Rgba>,
    pub hood_d: Option<Rgba>,
    pub eyes: Option<Rgba>,
}

#[derive(Clone)]
pub struct Item {
    pub id: &'static str,
    pub slot: SlotKind,
    pub name: &'static str,
    pub tier: usize,
    pub starter: bool,
    pub mods: Mods,
    pub pal: PalOverride,
    // weapon
    pub art: WpnArt,
    pub dmg: f32,
    pub ct: f32,
    pub knock: f32,
    pub stun: f32,
    pub range: f32,
    pub arc: f32,
    pub hit_frac: f32,
    pub proj: Option<ProjKind>,
    pub pspd: f32,
    pub pierce: i32,
    pub ammo: i32,
    pub reload: f32,
    // helm / body
    pub shape: HelmShape,
    pub style: BodyStyle,
    pub robe: bool,
}

impl Default for Item {
    fn default() -> Self {
        Item {
            id: "",
            slot: SlotKind::Weapon,
            name: "",
            tier: 0,
            starter: false,
            mods: Mods::default(),
            pal: PalOverride::default(),
            art: WpnArt::default(),
            dmg: 0.0,
            ct: 0.34,
            knock: 1.2,
            stun: 0.0,
            range: 1.9,
            arc: 1.2,
            hit_frac: 0.52,
            proj: None,
            pspd: 0.0,
            pierce: 0,
            ammo: 0,
            reload: 0.0,
            shape: HelmShape::Hood,
            style: BodyStyle::Rags,
            robe: false,
        }
    }
}

impl Item {
    pub fn class(&self) -> WClass {
        self.art.class
    }
}

pub type ItemId = usize;

static ITEMS: OnceLock<Vec<Item>> = OnceLock::new();

pub fn items() -> &'static Vec<Item> {
    ITEMS.get_or_init(build_items)
}

pub fn item(id: ItemId) -> &'static Item {
    &items()[id]
}

pub fn item_by_name(id: &str) -> ItemId {
    items()
        .iter()
        .position(|it| it.id == id)
        .expect("unknown item")
}

/// Indices into `items()` that can drop, grouped by slot (starters excluded).
pub fn item_pool(slot: SlotKind) -> Vec<ItemId> {
    items()
        .iter()
        .enumerate()
        .filter(|(_, it)| it.slot == slot && !it.starter)
        .map(|(i, _)| i)
        .collect()
}

fn weapon(
    id: &'static str,
    name: &'static str,
    tier: usize,
    class: WClass,
    art: WpnArt,
    rest: Item,
) -> Item {
    Item {
        id,
        name,
        tier,
        slot: SlotKind::Weapon,
        art: WpnArt { class, ..art },
        hit_frac: if rest.proj.is_some() { 0.5 } else { 0.52 },
        ..rest
    }
}

fn build_items() -> Vec<Item> {
    let mut v: Vec<Item> = Vec::new();

    // -- two-handed swords — quick, wide arc ---------------------------------
    v.push(weapon(
        "sword_worn",
        "WORN GREATSWORD",
        0,
        WClass::Sword,
        WpnArt {
            len: 10.0,
            steel: hex("#b8c2cd"),
            edge: hex("#f0f6ff"),
            wood: hex("#4a4038"),
            trim: hex("#a07a40"),
            ..Default::default()
        },
        Item {
            starter: true,
            dmg: 13.0,
            ct: 0.34,
            knock: 1.2,
            ..Default::default()
        },
    ));
    v.push(weapon(
        "sword_ash",
        "ASHSTEEL GREATSWORD",
        1,
        WClass::Sword,
        WpnArt {
            len: 12.0,
            steel: hex("#c8d2dd"),
            edge: hex("#ffffff"),
            wood: hex("#3a3038"),
            trim: hex("#c8a05a"),
            ..Default::default()
        },
        Item {
            dmg: 18.0,
            ct: 0.34,
            knock: 1.4,
            mods: Mods {
                dmg: 1.05,
                ..Default::default()
            },
            ..Default::default()
        },
    ));
    v.push(weapon(
        "sword_vaal",
        "VAAL BLADE",
        2,
        WClass::Sword,
        WpnArt {
            len: 13.0,
            steel: hex("#d8c2e8"),
            edge: hex("#ffe0ff"),
            wood: hex("#2a1828"),
            trim: hex("#c86bff"),
            glow: Some(hex("#c86bff")),
            ..Default::default()
        },
        Item {
            dmg: 24.0,
            ct: 0.32,
            knock: 1.5,
            mods: Mods {
                dmg: 1.12,
                spell: 1.1,
                ..Default::default()
            },
            ..Default::default()
        },
    ));

    // -- axes — slower, hit harder, narrower arc -----------------------------
    v.push(weapon(
        "axe_rusted",
        "RUSTED WOODAXE",
        0,
        WClass::Axe,
        WpnArt {
            len: 10.0,
            head: 4.0,
            steel: hex("#8a7a6a"),
            edge: hex("#c8bca8"),
            wood: hex("#6b4a2a"),
            trim: hex("#4a3a24"),
            ..Default::default()
        },
        Item {
            dmg: 19.0,
            ct: 0.44,
            arc: 1.0,
            knock: 1.8,
            ..Default::default()
        },
    ));
    v.push(weapon(
        "axe_reaver",
        "REAVER GREATAXE",
        1,
        WClass::Axe,
        WpnArt {
            len: 12.0,
            head: 5.0,
            steel: hex("#b0bac6"),
            edge: hex("#eef4ff"),
            wood: hex("#4a3524"),
            trim: hex("#8a6a3a"),
            ..Default::default()
        },
        Item {
            dmg: 26.0,
            ct: 0.46,
            arc: 1.05,
            knock: 2.2,
            mods: Mods {
                dmg: 1.08,
                ..Default::default()
            },
            ..Default::default()
        },
    ));
    v.push(weapon(
        "axe_carnage",
        "CARNAGE CLEAVER",
        2,
        WClass::Axe,
        WpnArt {
            len: 13.0,
            head: 6.0,
            steel: hex("#c8b0a8"),
            edge: hex("#ffd8d0"),
            wood: hex("#3a2018"),
            trim: hex("#a83232"),
            glow: Some(hex("#e05a3a")),
            ..Default::default()
        },
        Item {
            dmg: 34.0,
            ct: 0.46,
            arc: 1.1,
            knock: 2.6,
            mods: Mods {
                dmg: 1.15,
                ..Default::default()
            },
            ..Default::default()
        },
    ));

    // -- maces — heavy, stunning ---------------------------------------------
    v.push(weapon(
        "mace_bone",
        "BONE MAUL",
        0,
        WClass::Mace,
        WpnArt {
            len: 10.0,
            head: 4.0,
            steel: hex("#cfc7b2"),
            edge: hex("#efe8d4"),
            wood: hex("#5a5040"),
            trim: hex("#8e8672"),
            ..Default::default()
        },
        Item {
            dmg: 21.0,
            ct: 0.48,
            range: 1.7,
            arc: 1.1,
            knock: 2.2,
            stun: 0.25,
            ..Default::default()
        },
    ));
    v.push(weapon(
        "mace_star",
        "MORNING STAR",
        1,
        WClass::Mace,
        WpnArt {
            len: 11.0,
            head: 5.0,
            steel: hex("#a8b2be"),
            edge: hex("#e8f0f8"),
            wood: hex("#4a3a2a"),
            trim: hex("#8a6a3a"),
            ..Default::default()
        },
        Item {
            dmg: 28.0,
            ct: 0.5,
            range: 1.8,
            arc: 1.1,
            knock: 2.6,
            stun: 0.35,
            mods: Mods {
                dmg: 1.06,
                ..Default::default()
            },
            ..Default::default()
        },
    ));
    v.push(weapon(
        "mace_doom",
        "DOOMBRINGER MAUL",
        2,
        WClass::Mace,
        WpnArt {
            len: 12.0,
            head: 6.0,
            steel: hex("#b8a8c8"),
            edge: hex("#f0e0ff"),
            wood: hex("#2c2438"),
            trim: hex("#ffd24a"),
            glow: Some(hex("#ffd24a")),
            ..Default::default()
        },
        Item {
            dmg: 38.0,
            ct: 0.52,
            range: 1.8,
            arc: 1.15,
            knock: 3.2,
            stun: 0.5,
            mods: Mods {
                dmg: 1.1,
                ..Default::default()
            },
            ..Default::default()
        },
    ));

    // -- staves — weak swing, strong spells -----------------------------------
    v.push(weapon(
        "staff_oak",
        "OAKEN STAFF",
        0,
        WClass::Staff,
        WpnArt {
            len: 13.0,
            steel: hex("#8a7a5a"),
            edge: hex("#c8b88a"),
            wood: hex("#6b4a2a"),
            trim: hex("#8a6a3a"),
            glow: Some(hex("#bfe6ff")),
            ..Default::default()
        },
        Item {
            dmg: 10.0,
            ct: 0.36,
            range: 1.9,
            arc: 1.3,
            mods: Mods {
                spell: 1.18,
                mana: 20.0,
                ..Default::default()
            },
            ..Default::default()
        },
    ));
    v.push(weapon(
        "staff_soul",
        "SOULFIRE STAFF",
        1,
        WClass::Staff,
        WpnArt {
            len: 14.0,
            steel: hex("#9a8fa8"),
            edge: hex("#d8c8f0"),
            wood: hex("#463250"),
            trim: hex("#c86bff"),
            glow: Some(hex("#c86bff")),
            ..Default::default()
        },
        Item {
            dmg: 13.0,
            ct: 0.36,
            range: 2.0,
            arc: 1.3,
            mods: Mods {
                spell: 1.32,
                mana: 34.0,
                ..Default::default()
            },
            ..Default::default()
        },
    ));
    v.push(weapon(
        "staff_void",
        "VOIDCALLER STAFF",
        2,
        WClass::Staff,
        WpnArt {
            len: 15.0,
            steel: hex("#8fa8c8"),
            edge: hex("#d0eaff"),
            wood: hex("#20304a"),
            trim: hex("#6ad8ff"),
            glow: Some(hex("#6ad8ff")),
            ..Default::default()
        },
        Item {
            dmg: 16.0,
            ct: 0.34,
            range: 2.0,
            arc: 1.35,
            mods: Mods {
                spell: 1.5,
                mana: 50.0,
                ..Default::default()
            },
            ..Default::default()
        },
    ));

    // -- bows — draw and release, piercing arrows ------------------------------
    v.push(weapon(
        "bow_hunting",
        "HUNTING BOW",
        0,
        WClass::Bow,
        WpnArt {
            len: 12.0,
            wood: hex("#6b4a2a"),
            steel: hex("#c8c8b8"),
            edge: hex("#e8e8d8"),
            trim: hex("#8a6a3a"),
            ..Default::default()
        },
        Item {
            dmg: 16.0,
            ct: 0.46,
            hit_frac: 0.5,
            proj: Some(ProjKind::Arrow),
            pspd: 13.0,
            pierce: 1,
            ..Default::default()
        },
    ));
    v.push(weapon(
        "bow_yew",
        "YEW LONGBOW",
        1,
        WClass::Bow,
        WpnArt {
            len: 14.0,
            wood: hex("#4a6b2a"),
            steel: hex("#d8d8c8"),
            edge: hex("#f0f0e0"),
            trim: hex("#8a6a3a"),
            ..Default::default()
        },
        Item {
            dmg: 23.0,
            ct: 0.44,
            hit_frac: 0.5,
            proj: Some(ProjKind::Arrow),
            pspd: 15.0,
            pierce: 2,
            mods: Mods {
                dmg: 1.06,
                ..Default::default()
            },
            ..Default::default()
        },
    ));
    v.push(weapon(
        "bow_storm",
        "STORMRIDER BOW",
        2,
        WClass::Bow,
        WpnArt {
            len: 15.0,
            wood: hex("#2a4a6b"),
            steel: hex("#9be8ff"),
            edge: hex("#eafcff"),
            trim: hex("#6ad8ff"),
            glow: Some(hex("#6ad8ff")),
            ..Default::default()
        },
        Item {
            dmg: 30.0,
            ct: 0.4,
            hit_frac: 0.5,
            proj: Some(ProjKind::Arrow),
            pspd: 18.0,
            pierce: 3,
            mods: Mods {
                dmg: 1.12,
                speed: 1.06,
                ..Default::default()
            },
            ..Default::default()
        },
    ));

    // -- crossbows — hard-hitting snap shots, then a reload ---------------------
    v.push(weapon(
        "xbow_light",
        "LIGHT CROSSBOW",
        0,
        WClass::Crossbow,
        WpnArt {
            len: 11.0,
            wood: hex("#6b4a2a"),
            steel: hex("#a8b2be"),
            edge: hex("#e8f0f8"),
            trim: hex("#8a6a3a"),
            ..Default::default()
        },
        Item {
            dmg: 26.0,
            ct: 0.3,
            hit_frac: 0.3,
            proj: Some(ProjKind::Bolt),
            pspd: 19.0,
            pierce: 1,
            ammo: 3,
            reload: 0.85,
            ..Default::default()
        },
    ));
    v.push(weapon(
        "xbow_siege",
        "SIEGE CROSSBOW",
        1,
        WClass::Crossbow,
        WpnArt {
            len: 13.0,
            wood: hex("#4a3524"),
            steel: hex("#b8c2cd"),
            edge: hex("#f0f6ff"),
            trim: hex("#c8a05a"),
            ..Default::default()
        },
        Item {
            dmg: 38.0,
            ct: 0.32,
            hit_frac: 0.3,
            proj: Some(ProjKind::Bolt),
            pspd: 21.0,
            pierce: 2,
            ammo: 3,
            reload: 1.0,
            mods: Mods {
                dmg: 1.08,
                ..Default::default()
            },
            ..Default::default()
        },
    ));
    v.push(weapon(
        "xbow_widow",
        "WIDOWMAKER",
        2,
        WClass::Crossbow,
        WpnArt {
            len: 14.0,
            wood: hex("#2a1c2a"),
            steel: hex("#c8b0d8"),
            edge: hex("#f8e8ff"),
            trim: hex("#c86bff"),
            glow: Some(hex("#c86bff")),
            ..Default::default()
        },
        Item {
            dmg: 52.0,
            ct: 0.3,
            hit_frac: 0.28,
            proj: Some(ProjKind::Bolt),
            pspd: 24.0,
            pierce: 3,
            ammo: 4,
            reload: 1.0,
            mods: Mods {
                dmg: 1.15,
                ..Default::default()
            },
            ..Default::default()
        },
    ));

    // -- helms — `shape` picks the silhouette, `pal` recolours the head --------
    v.push(Item {
        id: "helm_hood",
        slot: SlotKind::Helm,
        name: "TATTERED HOOD",
        tier: 0,
        starter: true,
        shape: HelmShape::Hood,
        pal: PalOverride {
            hood: Some(hex("#2c3050")),
            hood_d: Some(hex("#1d2038")),
            ..Default::default()
        },
        ..Default::default()
    });
    v.push(Item {
        id: "helm_cap",
        slot: SlotKind::Helm,
        name: "LEATHER CAP",
        tier: 0,
        shape: HelmShape::Cap,
        pal: PalOverride {
            hood: Some(hex("#5a4632")),
            hood_d: Some(hex("#3a2c1e")),
            ..Default::default()
        },
        mods: Mods {
            life: 8.0,
            evasion: 30.0,
            armour: 12.0,
            ..Default::default()
        },
        ..Default::default()
    });
    v.push(Item {
        id: "helm_iron",
        slot: SlotKind::Helm,
        name: "IRON SALLET",
        tier: 0,
        shape: HelmShape::Helm,
        pal: PalOverride {
            hood: Some(hex("#8a929e")),
            hood_d: Some(hex("#5a626e")),
            ..Default::default()
        },
        mods: Mods {
            life: 16.0,
            armour: 55.0,
            ..Default::default()
        },
        ..Default::default()
    });
    v.push(Item {
        id: "helm_horned",
        slot: SlotKind::Helm,
        name: "HORNED WARHELM",
        tier: 1,
        shape: HelmShape::Horned,
        pal: PalOverride {
            hood: Some(hex("#7a828e")),
            hood_d: Some(hex("#4a525e")),
            ..Default::default()
        },
        mods: Mods {
            life: 26.0,
            dmg: 1.04,
            armour: 90.0,
            ..Default::default()
        },
        ..Default::default()
    });
    v.push(Item {
        id: "helm_great",
        slot: SlotKind::Helm,
        name: "GREAT HELM",
        tier: 1,
        shape: HelmShape::Great,
        pal: PalOverride {
            hood: Some(hex("#9aa4b0")),
            hood_d: Some(hex("#646c78")),
            ..Default::default()
        },
        mods: Mods {
            life: 34.0,
            armour: 140.0,
            ..Default::default()
        },
        ..Default::default()
    });
    v.push(Item {
        id: "helm_crown",
        slot: SlotKind::Helm,
        name: "CROWN OF THE FALLEN",
        tier: 2,
        shape: HelmShape::Crown,
        pal: PalOverride {
            hood: Some(hex("#3a2c50")),
            hood_d: Some(hex("#241a34")),
            eyes: Some(hex("#ffd24a")),
            ..Default::default()
        },
        mods: Mods {
            life: 30.0,
            spell: 1.15,
            mana: 20.0,
            es: 60.0,
            evasion: 40.0,
            ..Default::default()
        },
        ..Default::default()
    });

    // -- body armour — `style` adds pauldrons/plating, `pal` recolours ---------
    v.push(Item {
        id: "body_rags",
        slot: SlotKind::Body,
        name: "EXILE RAGS",
        tier: 0,
        starter: true,
        style: BodyStyle::Rags,
        pal: PalOverride {
            cloth: Some(hex("#39405e")),
            cloth_d: Some(hex("#252a44")),
            sleeve: Some(hex("#333a56")),
            belt: Some(hex("#6b4f2a")),
            trim: Some(hex("#a07a40")),
            ..Default::default()
        },
        ..Default::default()
    });
    v.push(Item {
        id: "body_leather",
        slot: SlotKind::Body,
        name: "BOILED LEATHERS",
        tier: 0,
        style: BodyStyle::Leather,
        pal: PalOverride {
            cloth: Some(hex("#5a4632")),
            cloth_d: Some(hex("#3d2f22")),
            sleeve: Some(hex("#4a3a2a")),
            belt: Some(hex("#2a2018")),
            trim: Some(hex("#8a6a3a")),
            ..Default::default()
        },
        mods: Mods {
            life: 18.0,
            speed: 1.03,
            evasion: 160.0,
            armour: 30.0,
            ..Default::default()
        },
        ..Default::default()
    });
    v.push(Item {
        id: "body_mail",
        slot: SlotKind::Body,
        name: "RINGMAIL HAUBERK",
        tier: 0,
        style: BodyStyle::Mail,
        pal: PalOverride {
            cloth: Some(hex("#4a5060")),
            cloth_d: Some(hex("#33384a")),
            sleeve: Some(hex("#3f4454")),
            belt: Some(hex("#3a2e20")),
            trim: Some(hex("#9aa4b0")),
            ..Default::default()
        },
        mods: Mods {
            life: 30.0,
            armour: 180.0,
            evasion: 40.0,
            ..Default::default()
        },
        ..Default::default()
    });
    v.push(Item {
        id: "body_plate",
        slot: SlotKind::Body,
        name: "CRUSADER PLATE",
        tier: 1,
        style: BodyStyle::Plate,
        pal: PalOverride {
            cloth: Some(hex("#6a7383")),
            cloth_d: Some(hex("#464e5e")),
            sleeve: Some(hex("#565f6f")),
            belt: Some(hex("#3a2e20")),
            trim: Some(hex("#c8a05a")),
            ..Default::default()
        },
        mods: Mods {
            life: 55.0,
            speed: 0.94,
            armour: 420.0,
            ..Default::default()
        },
        ..Default::default()
    });
    v.push(Item {
        id: "body_robe",
        slot: SlotKind::Body,
        name: "OCCULTIST ROBE",
        tier: 1,
        style: BodyStyle::Robe,
        robe: true,
        pal: PalOverride {
            cloth: Some(hex("#3c2438")),
            cloth_d: Some(hex("#2a1828")),
            sleeve: Some(hex("#332030")),
            belt: Some(hex("#2a1828")),
            trim: Some(hex("#7a3a5a")),
            ..Default::default()
        },
        mods: Mods {
            life: 10.0,
            spell: 1.22,
            mana: 28.0,
            es: 220.0,
            ..Default::default()
        },
        ..Default::default()
    });
    v.push(Item {
        id: "body_vaal",
        slot: SlotKind::Body,
        name: "VAAL REGALIA",
        tier: 2,
        style: BodyStyle::Plate,
        pal: PalOverride {
            cloth: Some(hex("#5a2a3a")),
            cloth_d: Some(hex("#3a1826")),
            sleeve: Some(hex("#4a2230")),
            belt: Some(hex("#2a1018")),
            trim: Some(hex("#ffd24a")),
            ..Default::default()
        },
        mods: Mods {
            life: 70.0,
            dmg: 1.08,
            spell: 1.12,
            armour: 300.0,
            es: 180.0,
            ..Default::default()
        },
        ..Default::default()
    });

    v
}

// ---------------------------------------------------------------------------
// equipping
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Equipment {
    pub helm: ItemId,
    pub body: ItemId,
    pub weapon: ItemId,
}

impl Equipment {
    pub fn starter() -> Equipment {
        Equipment {
            helm: item_by_name("helm_hood"),
            body: item_by_name("body_rags"),
            weapon: item_by_name("sword_worn"),
        }
    }
    pub fn get(&self, slot: SlotKind) -> ItemId {
        match slot {
            SlotKind::Helm => self.helm,
            SlotKind::Body => self.body,
            SlotKind::Weapon => self.weapon,
        }
    }
    pub fn set(&mut self, slot: SlotKind, id: ItemId) {
        match slot {
            SlotKind::Helm => self.helm = id,
            SlotKind::Body => self.body = id,
            SlotKind::Weapon => self.weapon = id,
        }
    }
    pub fn key(&self) -> (ItemId, ItemId, ItemId) {
        (self.helm, self.body, self.weapon)
    }
}

/// Fold every worn piece into the one multiplier set the rest of the game reads.
pub fn fold_mods(eq: &Equipment) -> Mods {
    let mut m = Mods::default();
    for slot in [SlotKind::Helm, SlotKind::Body, SlotKind::Weapon] {
        let it = item(eq.get(slot));
        m.dmg *= it.mods.dmg;
        m.spell *= it.mods.spell;
        m.speed *= it.mods.speed;
        m.life += it.mods.life;
        m.mana += it.mods.mana;
        m.armour += it.mods.armour;
        m.evasion += it.mods.evasion;
        m.es += it.mods.es;
    }
    m
}
