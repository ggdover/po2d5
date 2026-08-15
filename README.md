# ASHEN EXILE

A dark isometric action RPG in the spirit of Path of Exile and Diablo, rendered
in sharp Hyper Light Drifter–style pixel art. Everything — characters,
animations, effects, tiles, props, UI, and every sound — is generated
procedurally at load time. No art assets, no audio files.

Written in Rust on the [Bevy](https://bevyengine.org) engine. The original
vanilla-JS/canvas build is kept in `js/` + `index.html` as the reference the
port is measured against (see **Parity** below).

## Run

```
cargo run --release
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

## Debug flags

The JS build's `?query` flags, as command line arguments:

- `--auto` — skip the title screen
- `--demo` — self-playing demo (grants all gems, spawns packs, auto-fights)
- `--demo --warp 30` — simulate 30 seconds instantly before rendering
- `--sheets` — spritesheet inspector
- `--pack <name>` — run on an art pack; `--loadout helm_iron,body_plate,axe_reaver`
  starts wearing that gear
- `--shot out.png` — save a screenshot and quit (headless QA)
- `--fullscreen` — fill the monitor instead of the 960x540 window

## How it is put together

| Module | What lives there |
|--------|------------------|
| `main.rs` | the Bevy app: window, camera, input gathering, systems, audio mixer |
| `canvas.rs` | a CPU pixel canvas implementing the slice of the 2d context the game uses |
| `sprites.rs` | every sprite, baked procedurally at boot |
| `items.rs` | modular gear: stats *and* the pixel-art parameters it is drawn from |
| `world.rs` | map generation, props, collision |
| `skills.rs` | skill gems, projectiles, damage, ailments |
| `entities.rs` | the player, monsters and their AI, XP, loot |
| `gearmenu.rs` | the `G` test menu |
| `game.rs` | the simulation step, isometric rendering, lighting and UI |
| `sfx.rs` | the WebAudio graphs the JS patched live, rendered to PCM at boot |
| `sprite_assets.rs` | naming, export and re-import of every sprite, for the editor |

Bevy runs the show — window, event loop, input, state, asset and audio
plumbing — while the frame itself is rasterised into a 480x270 buffer and handed
to Bevy as a texture drawn by a single pixel-snapped sprite. Drawing on the CPU
is what makes the port *exact*: canvas semantics the original leans on (the
`lighter` light buffer, the `multiply` composite that lays it over the frame,
`source-atop` tinting, nearest-neighbour rotation) come across unchanged instead
of being approximated by a shader.

## Editing the art

All the art is generated by code, but none of it has to stay that way. The game
can write every sprite out as a PNG, a browser editor lets you paint them and
re-colour their palettes, and the game reads them back at boot.

```
cargo run --release -- --export-sprites     # writes assets/sprites/base/
python3 tools/sprite-editor/serve.py        # http://127.0.0.1:8123/
```

The export writes 96 images — every actor sheet, effect, projectile, decal,
tile, prop, icon, gem, item icon and pickup — plus a `manifest.json` giving each
one its frame size, anchor point, direction count and animation table, which is
what lets the editor show frames and play animations rather than a flat bitmap.

### Packs are versions

A **pack** is a complete folder of art under `assets/sprites/<name>/`. `base` is
the pristine baked set; any other pack is a copy you paint over. In the editor:

- **+ new** — start a version as a copy of the pack you are on
- **use in game** — write `assets/sprites/active`, so the game boots that pack
  (with no such file the game boots `base`, so editing the exported pack works
  straight away; the button turns gold when you are painting a pack the game
  would *not* load)
- **▶ play** — launch the game on it right now
- **compare** — put another pack side by side, with a pixel count of what
  differs and a **diff** overlay that lights up the changed pixels on the canvas
- a dot next to a sprite marks it as changed from `base`

Nothing is destructive: packs are separate folders, so switching between them is
switching a name in one file, and **revert** copies a single sprite back out of
`base`. Run the game on any pack directly with `--pack <name>`.

### The editor

Pencil, eraser, flood fill, colour replace, line, rectangle and a picker, with
undo/redo, a pixel grid, frame-cell borders and anchor markers. The right-hand
panel plays the sprite's animations — pick the animation, the facing and the
frame, watch it loop at its real fps, and jump the canvas to the frame you want
to fix.

The **palette** panel lists every colour in the sprite with its pixel count.
Clicking a swatch draws with it; the small picker beside it recolours *every*
pixel of that colour at once — and with **recolour across the whole pack**
ticked, in every sprite of the pack, which is how you shift a whole tileset or
re-tint the entire game in one go.

Sizes are fixed: an edited PNG has to keep the dimensions it was exported with,
or the game skips it with a warning rather than corrupting the atlas maths.

What the editor does *not* cover is the handful of things the game draws without
a sprite at all: the 3x5 pixel font, the light buffer and vignette, arc
lightning, the life/mana orbs and the bars and sockets of the HUD. Those are
drawn straight onto the frame by code in `game.rs` and `canvas.rs`.

### Painting a weapon

`weapon_*` is a weapon on its own, in a fixed pose: 32x32, grip near the left
edge, haft running right. Paint one and the game stops drawing that weapon and
starts **stamping yours** — rotated onto the grip in every frame and facing, so
one drawing covers all 288 frames of a character sheet.

What the game keeps drawing over it: a bow's string and arrow, a crossbow's
string and bolt, and the smear a heavy swing drags behind it. So the draw-and-
loose animation still animates over your limbs.

Two things follow from stamping one image at many angles. Rotation is
nearest-neighbour, so a design with fine detail reads rougher at 30 degrees than
the drawn-from-geometry weapon does — chunky shapes hold up best. And an
untouched reference pose is ignored: every pack ships one, and stamping a
rotated copy of the weapon the game was going to draw anyway would only make it
worse, so the game keeps drawing it until you actually paint over it.

The **item icon follows the weapon**: save a `weapon_*` sprite and its `item_*`
icon is redrawn from that same painting, put into the pose the icon uses, so
what is lying on the ground is what the exile swings. An icon you painted by
hand is never overwritten — your drawing beats a derived one — and
`--sync-icons` redoes the derivation for a whole pack.

Selecting a weapon's icon gives you an **icon from** dropdown: *my drawing* or
*weapon_x*. Switching costs nothing either way — a drawing is copied into the
pack's `hand/` folder the first time it would be replaced, so it is always there
to switch back to, byte for byte. Keeping both is worth it because the derived
icon is a rotated downscale: it loses single-pixel detail like a blade highlight
or the white centre of a staff's orb, which a 16x16 drawn by hand can keep.

The choice lives in the pack, in `icon-modes.txt`:

```
axe_carnage = weapon
sword_vaal  = hand
```

so it travels with the pack, survives copying it into a new version, and is
re-applied after a full `--export-sprites` rather than being re-baked away. The
game reads it at boot: on `weapon`, the icon is derived from the weapon sprite
as it loads, so it is right even if the file on disk is stale. `--icon-status`
prints the report and `--icon-mode axe_carnage=hand` sets it from the shell.

After painting, re-bake the character sheets that use the weapon: **+ gear
sheet** with the re-bake box ticked, or `--add-loadout <gear> --force`.

### Gear is two different sprites

An `item_*` sprite is only the 16x16 **icon** — the thing lying on the ground, in
the equipment panel, and in the `G` menu. It is not what you see while playing:
a weapon in hand comes from its `weapon_*` sprite (above), and armour is drawn
into the character sheet, and because the sheet is baked per
gear combination it is stored per combination: `actor_player` is the starter kit,
anything else is `actor_player__<helm>__<body>__<weapon>`. Painting an axe icon
does not change the axe in the exile's hands, and vice versa.

Colours cross that line automatically: a character sheet is baked using whatever
you repainted the icons of the worn pieces to, so re-tinting an axe icon
re-tints the axe in the exile's hands. A *shape* painted into a 16x16 icon
cannot cross it — the gear on the character is drawn by geometry at 8 facings,
frame by frame — so for anything beyond a re-tint, paint the character sheet.

Only the starter sheet is exported by default, so bake the combination you want
before you can paint it — **+ gear sheet** in the editor, or:

```
cargo run --release -- --add-loadout axe_carnage          # bake that sheet into the pack
cargo run --release -- --loadout axe_carnage              # play wearing it
```

`--add-loadout` only writes the sheet it is asked for and leaves everything else
in the pack alone, so it is safe on a pack you have painted — unlike
`--export-sprites`, which re-bakes the lot. A sheet that already exists is left
as it is; add `--force` (or tick the box in the dialog) to re-bake it, which is
how a sheet picks up a palette you repainted after baking it. Slots left out of a loadout fall back
to the starter kit, so `axe_carnage` means hood + rags + cleaver.

Packs are gitignored — re-export `base` any time, and `git add -f` a pack you
want to keep in history.

## Parity

The port is checked against the JS build by rendering both and diffing the
pixels. Baked art is compared by running the same fixed layout through each:

| Compared | Result |
|----------|--------|
| Player, zombie and skeleton sheets + explosion, frost nova, slam dust | 0 of 129,600 pixels differ |
| A modular loadout (horned warhelm, crusader plate, carnage cleaver) | 0 differ |
| Tiles, props, skill icons, item icons, gem sprites, projectiles, decals, orbs | 82 differ, all by 1/255 |
| The lighting pass (light buffer + multiply composite) | 82% exact, rest within 1/255 |

Everything that still differs is a semi-transparent pixel — a weapon's glow, a
blade's trail — where the browser rounds its premultiplied 8-bit blend one step
differently. Nothing is visible on screen.
