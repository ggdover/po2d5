# ASHEN EXILE

A dark isometric action RPG in the spirit of Path of Exile and Diablo, rendered
in sharp Hyper Light Drifter–style pixel art. Everything — characters,
animations, effects, tiles, props, UI — is procedurally baked into spritesheets
at load time. No dependencies, no build step.

## Run

Open `index.html` in any browser (works from `file://`), or serve the folder:

```
python3 -m http.server 8000
# then visit http://localhost:8000
```

## Controls

| Input            | Action                          |
|------------------|---------------------------------|
| `W A S D`        | Move                            |
| Mouse            | Aim                             |
| `LMB`            | Attack with the equipped weapon |
| `RMB Q E R F 1 2 3` | Skill gem slots              |
| `Space`          | Dash (brief invulnerability)    |
| Walk over gear   | Equip it (the old piece drops)  |
| `G`              | Gear test menu (`Esc` closes)   |
| `M`              | Mute                            |
| `Enter`          | Resurrect after death           |

## Gear

Helmets, body armour and weapons drop from monsters (rares always drop a piece)
and are equipped by walking over them — the piece you were wearing drops at your
feet so you can swap back. Everything you wear is drawn on the character: the
sheet is re-baked per gear combination, so a horned warhelm, crusader plate and
a greataxe all show up on the sprite in every animation and all eight facings.

Weapons decide what your default attack *is*:

- **Greatswords** — quick, wide two-handed arc
- **Axes** — slower wind-up, heavier hit, narrow arc
- **Maces** — heaviest, knock back and stun
- **Staves** — feeble swing, but a large spell-damage and mana bonus
- **Bows** — draw, hold and loose a piercing arrow
- **Crossbows** — hard-hitting snap shots with recoil, then a reload once the
  magazine runs dry (the HUD shows bolts remaining)

Axes and maces also carry a `head` — how much mass is hung on the end of the
haft. The rarer, harder-hitting version of a class swings a visibly bigger bit
or ball and drags a fatter arc behind it, so a Carnage Cleaver reads as heavy
next to a Rusted Woodaxe rather than just being the same shape in another
colour.

### Gear test menu

Press `G` in-game for a menu listing every modular component — all helmets, body
armours and weapons — with its icon, tier colour and stats. Clicking one drops it
at your feet and closes the menu, so any piece can be tried on in a couple of
seconds. The world is frozen while the menu is open, and the gear you are
currently wearing is outlined in gold.

## Skill gems

You begin with one random gem. The rest drop from monsters (rares always drop
one). Picking up a duplicate raises that gem's level for more damage.

- **Fireball** — exploding orb of flame, ignites
- **Frostbolt** — slow piercing shard, chills
- **Ice Nova** — ring of frost around you
- **Arc** — lightning that chains between foes, shocks
- **Ground Slam** — shatters the earth, knocks back and stuns
- **Ethereal Knives** — fan of piercing spectral blades
- **Firestorm** — meteors rain on the target area
- **Blade Vortex** — orbiting blades shred everything nearby

Ailments: **ignite** burns over time, **chill** slows, **shock** amplifies
damage taken.

## The bestiary

Zombies, skeleton warriors, skeleton archers, cultist casters and gas bloaters
(they explode — keep your distance). Packs roam the moor and new ones crawl
out of the dark over time. Rare monsters have names, auras, far more life —
and guaranteed gem drops.

## Debug flags (URL query)

- `?auto` — skip the title screen
- `?demo` — self-playing demo (grants all gems, spawns packs, auto-fights)
- `?demo&warp=30` — simulate 30 seconds instantly before rendering
- `?sheets` — spritesheet inspector
