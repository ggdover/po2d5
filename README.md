# ASHEN EXILE

A dark isometric action RPG in the spirit of Path of Exile and Diablo, rendered
in sharp Hyper Light Drifter–style pixel art. Everything — characters,
animations, effects, tiles, props, UI, and every sound — is generated
procedurally at load time. No art assets, no audio files.

An atlas of twenty-six maps across thirteen biomes — deserts under a white sun,
snowfields, lava caldera, rainforest, a glowing shore at night — each carved
into rooms and corridors you have to find your way through. Thirty-two active
skill gems, seventeen aura gems, a ninety-node passive tree, and a character
sheet that will tell you exactly what all of it added up to.

Written in Rust on the [Bevy](https://bevyengine.org) engine. The original
vanilla-JS/canvas build is kept in `js/` + `index.html` as the reference the
port is measured against (see **Parity** below).

## Run

```
cargo run --release
cargo test          # the handful of things worth pinning down
```

## Controls

| Input               | Action                                          |
|---------------------|-------------------------------------------------|
| `W A S D`           | Move                                            |
| Mouse               | Aim                                             |
| `LMB`               | Attack with the equipped weapon                 |
| `RMB Q E F C 1 2 3` | Skill gem slots                                 |
| `Space`             | Dash (brief invulnerability)                    |
| Walk over loot      | Pick it up into your pack                       |
| `R`                 | Inventory — what you wear, socket and carry     |
| `G`                 | The library — every item, skill gem and aura gem |
| `T`                 | Passive skill tree                              |
| `P`                 | Character sheet (a strip down the right edge)   |
| `M`                 | The area map, full screen and draggable         |
| `Esc`               | Menu, or close whatever panel is open           |
| `N`                 | Mute                                            |
| `Enter`             | Return to the atlas after death                 |

## The atlas

You do not play one map. You play the **atlas**: twenty-six nodes scattered over
a dead landscape, joined by roads. Click any node to drop into the map behind
it. Every node has a **biome**, a **tier** and a **quota** — kill the quota and
a portal tears open where you are standing. Step through it and you are back on
the atlas with that node struck through as cleared.

Difficulty rises with distance from where you started: the node in the middle is
tier 1, the ones at the rim are tier 8, and a node's tier scales monster life,
monster damage, experience and how often a rare shows up.

A node is a **place**, not a re-roll: each one carries its own seed, so walking
back into a map you have been in before finds the same ground.

`Esc` while in a map offers **abandon map**, which takes you back to the atlas
without clearing the node. Dying does the same thing — you keep the character,
the level and everything in your pack.

### Biomes

Thirteen of them, and they are not palette swaps. A biome decides the ground you
walk on and what it is made of, the colour and strength of the light falling on
it, whether that light is a dim smear or a hard noon glare, what is standing in
the way, what is swimming in it, what is trying to eat you, and the shape the
map is carved into.

| Biome | Ground | What lives there | What it is |
|-------|--------|------------------|------------|
| Ashen Moor | dark rock | the risen dead | Open ground under a dead sky. Graves and broken pillars. |
| Sunken Crypt | dark rock | skeletons, cultists | A maze of small chambers. Torchlight only goes so far. |
| Rotting Grove | leaf litter | zombies, bloaters, beetles | Trees that died standing. Thick cover, and things behind it. |
| **Scorched Desert** | rippled sand | scorpions, serpents, beetles | White sun, no shade. Saguaro, barrel cactus, dead scrub, and springs worth finding. |
| **Frozen Waste** | snow over black ice | frost wisps, skeletons | Snow falling, frosted conifers, ice spikes lit from inside. |
| **Volcanic Caldera** | fractured basalt | magma hounds | Black glass, rivers of fire and narrow bridges over them. |
| **Verdant Jungle** | wet undergrowth | stalkers, serpents | Broadleaf canopy, ferns and reeds, rivers cut across it with bridges. |
| **Luminous Shore** | pale sand | stalkers, serpents, wisps | Beach at night: glowing shallows, bioluminescent caps and flowers, fireflies over all of it. |
| Vaal Ruins | dark rock | cultists | Pillars and humming obelisks older than the empire. |
| Drowned Marsh | wet undergrowth | zombies, bloaters | Waterlogged and slow, watched from the reeds. |
| Ashfall Peak | drifted ash | archers, wisps | High, cold, open to the ash. |
| **Salt Flats** | cracked white salt | serpents, skeletons | A dry white pan. Every footprint shows, including theirs. |
| **Fungal Depths** | spore-dark stone | beetles, stalkers | A warren under the roots, lit by what grows on the walls. |

Bright biomes really are bright: the desert, the snow and the salt flats run a
near-white ambient light, barely any vignette, and turn the exile's own torch
down to almost nothing, so they read as daylight rather than a recoloured cave.
The HUD fades the top and bottom of the frame to dark behind itself so it stays
readable over them.

### Map layouts

No map is one open field. Every level is carved out of solid rock as rooms
joined by corridors, with the entrance at one end and the way out at the other,
so clearing a map means finding a path through it. What changes per biome is the
shape:

- **Open** (moor, desert, salt) — a handful of enormous basins and roads you
  could drive a cart down
- **Rooms** (frost, ruins) — proper rooms and deliberate corridors
- **Maze** (crypt, peak, fungal) — many small chambers, narrow winding ways,
  plenty of dead ends
- **Caves** (grove, volcano, jungle, shore, marsh) — rooms eaten into irregular
  caverns

On top of that skeleton go the liquids. Oases, lava lakes, swamp and glowing
shallows are all *solid* — you cannot walk into them — and biomes that carry a
river get one cut clean across the map with three plank bridges over it. The
generator floods from the entrance afterwards and guarantees the exit is
reachable, driving a bridged road through if a river ever cut the map in two.

### There is no edge of the world

Everywhere you cannot walk is landscape, not void. The solid tiles of a map and
everything past its border are drawn as one continuous raised plateau of the
biome's own rock, and the deep parts of it — anything a full tile away from
somewhere walkable — are covered in the biome's own scenery: saguaro and mesa
boulders in the desert, snow conifers and ice spikes in the frozen waste,
obsidian and charred trunks in the caldera, canopy in the jungle, glowing caps
and coral on the shore. So the reason you cannot go that way is something you
can see.

None of that is stored: the scenery beyond the map has no tiles to hang off, so
it comes from a hash of the tile coordinate and the world's seed, which makes it
free, infinite and the same every frame. Blocks whose faces are hidden behind
other blocks are drawn top-face-only, which is what keeps a screen that is
mostly plateau cheap.

## The area map

Maps are mazes now, so there is a plan of one in the top-right corner showing
everything the exile has walked past, where the way out is once it has opened,
and anything nearby that has noticed you. `M` throws that plan up full screen,
where it can be dragged around by holding the left mouse button. Nothing is
drawn that has not been seen.

## Inventory

`R` opens the pack. On the left is everything you are wearing or have socketed —
helmet, body armour, weapon, nine skill gems and five aura gems. On the right is
the pack: forty slots holding every piece of gear and every gem you have picked
up.

- **Click** something in the pack to put it on: gear goes to its slot, a skill
  gem to the first free socket, an aura gem to the first free aura socket.
- **Click** an aura socket to switch that aura on or off.
- **Right click** anything to take it off, unsocket it, or throw it on the
  ground.
- Hover anything for its full card — stats, tags, mana, cooldown, damage per
  use and damage per second at your current build.

## Character sheet

`P` puts a narrow strip down the right-hand edge of the screen and leaves it
there while you fight. It shows DPS and average hit for your best-scaling
socketed gem, crit chance and multiplier, attack and cast speed, every damage
multiplier that is not 1.0, life and life regeneration, energy shield, armour
(and what it is actually worth as a percentage against a typical hit), evasion
(and your chance to evade), resistance, mana, mana regeneration, how much mana
your auras are holding, movement speed, and your progress through the atlas.

## Passive skill tree

`T` opens it, and so does every level-up, because a level-up hands you a point.
Three arms — might, agility and arcana — radiate out of one origin, each a chain
of clusters of small nodes ending in a **notable**, with side branches hanging
off the middle. Around ninety nodes in all.

A node can be taken if it touches one you already own; the ones you could take
right now pulse gold. Points are never refunded, so the tree is the shape of a
build rather than a menu. Drag it about by holding the left mouse button — a
press that does not move is a click, so the same button pans and allocates —
and the button in the corner switches between the two zoom levels.

Spending the point closes the tree and puts you straight back in the fight,
since that is the only reason it opened.

Everything on the tree feeds the same stat block the character sheet prints and
the damage code reads, so `+35% SLAM DAMAGE` really does make Earthshatter hit
harder, and `+140 ARMOUR` really does make big hits glance off.

## Gear

Helmets, body armour and weapons drop from monsters (rares always drop a piece).
Walking over a piece puts it in your pack; putting it on is a click in the
inventory (`R`), and the piece it replaces goes back in the pack. Armour is not
just a name any more — helms and body armour carry armour, evasion and energy
shield, and those are what stand between you and the hit.
Everything you wear is drawn on the character: the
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

### How the exile moves

The exile faces wherever the mouse is, so where they are *travelling* is a
separate thing from where they are looking, and the walk shows it. There are
four gaits, picked from the angle between the aim and the `WASD` direction:

| Movement, relative to the aim | Gait |
|-------------------------------|------|
| within 67.5 degrees | run — long stride along the facing, leaning into it |
| more than 112.5 degrees off | backpedal — short wary steps, weight back, guard up |
| the 90 degrees either side | side-step — feet crossing across the facing |

Each is a real animation in all eight facings, so backing away from something
while still pointing a crossbow at it looks like backing away, and circling a
pack looks like circling. That is thirty-two combinations — eight directions to
face, four directions to travel — and all thirty-two are drawn.

## The exile is rendered, not drawn

Every other actor in the game is baked out of code at boot. The player is not.
Their sheet comes from **Great Sword Pack**: a 3D character run through
fifty-one motion-captured clips, shot on an isometric camera, and rasterised
down to sprites. The rig that does it is in `tools/spritegen/`.

```
pip install bpy                                                      # Blender, headless
python3 tools/spritegen/render.py "Great Sword Pack" assets/player   # 760 poses, x2 passes
python3 tools/spritegen/sheet.py assets/player                       # -> player.png
python3 tools/spritegen/demo3d.py "Great Sword Pack" demo.png        # the 3D grid
python3 tools/spritegen/check_facing.py "Great Sword Pack"           # prove the maths
python3 tools/spritegen/rootmotion.py "Great Sword Pack"             # which clip goes which way
```

The pack itself is not in the repo — it is third-party FBX with its own licence
terms, and only the pipeline needs it. Put it back at `Great Sword Pack/` to
re-render. The sheet it produces *is* committed, because the build compiles it
straight into the binary.

**The camera is the game's own projection.** The game maps world to screen with
`sx=(x-y)*16, sy=(x+y)*8`, which is a 2:1 dimetric view: azimuth 45 degrees and
an elevation whose sine is exactly one half, so 30 degrees. The render camera is
orthographic at exactly that, which is why the sprites sit in the world instead
of on top of it.

**The sword is not in the pack.** Mixamo ships the animations but the Y Bot
carries nothing, so every clip is miming. A greatsword is built out of boxes and
fitted into the right fist each frame — measured, not guessed: through every
clip the hands stay a fixed 0.20 m apart along the grip, and that axis lines up
with the hand bone's -Z, so the blade runs along it and the left hand falls onto
the grip below the right.

**Root motion comes out.** A run clip travels a couple of metres; a sprite has
to stay under the camera. Each frame is recentred on the hips — horizontally
only, so a jump still leaves the ground.

**Two render passes, not one.** Every frame is shot twice: once lit, and once
with every material replaced by a flat identifying colour. Matching them up
means a pixel's material is *known* rather than guessed from its hue, so a dark
fold of cloth cannot quantise into the leather ramp.

**The shading bands are global.** Each palette group's luminance is measured
across all 760 frames at once and split into bands there, rather than per frame.
A surface that keeps the same shade from frame to frame is what stops the sprite
boiling as it animates.

**Gear still changes how you look.** The sheet is stored as palette *indices*,
not colours, in groups — cloth, hood, leather, steel, gold, grip. Putting on
crusader plate retints the cloth ramp, a great helm retints the hood, and a vaal
blade retints the steel and puts its glow on the edge of the blade. A gear swap
is a pass through a 22-entry lookup, not a re-render.

The sheet is compiled into the binary, so the game is still a single file with
nothing to lose. If it ever fails to decode, the old procedural baker is still
there and still draws the exile.

### Which clip plays what

| Animation | Frames | Clip |
|-----------|--------|------|
| idle | 8 | great sword idle |
| run | 10 | great sword run (2) — measured *forward* |
| run backward | 10 | great sword run — measured *backward* |
| side-step left | 10 | great sword strafe (3) |
| side-step right | 10 | great sword strafe (4) |
| melee | 9 | great sword slash |
| cast | 8 | spell cast |
| slam | 9 | great sword jump attack |
| leap | 8 | great sword jump |
| dash | 6 | great sword slide attack |
| draw | 7 | draw a great sword 1 |

Mixamo's names do not say which way a clip travels, so `rootmotion.py` measures
where the hips actually go and reports forward, backward or which side.

`--anim-demo` plays the whole set in every facing, in the game's own blitter.

### The library
### The library

Press `G` in-game for the library: every modular component in the game on one
screen, in three tabs — **gear**, **skill gems** and **aura gems**. Hover
anything to read what it actually does, in full, at the bottom of the screen;
click it to drop one at your feet and close the menu, so any piece or any gem
can be tried in a couple of seconds. The world is frozen while it is open, and
what you already wear or have socketed is outlined in gold.

## Skill gems

You begin with one random gem in your pack. The rest drop from monsters (rares
always drop one). Picking up a gem you already own raises its level; picking up
one you do not goes into the pack for you to socket. Thirty-two of them, and
every one carries **tags** — attack or spell, slam, area, projectile, and its
element — which decide what on the passive tree and which auras make it hit
harder.

**Attacks** — these swing whatever is in your hands, so the weapon matters:

- **Cleave** — two sweeping cuts through a wide arc
- **Double Strike** — two fast stabs at one foe, very happy to crit
- **Molten Strike** — a burning swing that spits four exploding balls of magma
- **Lightning Strike** — throws three piercing, shocking bolts along the swing
- **Cyclone** — spin through the pack, cutting everything, moving faster
- **Flicker Strike** — teleport to the nearest foe and cut it on arrival
- **Split Arrow** — five arrows in a spread
- **Rain of Arrows** — a volley high into the air that falls across a circle

**Slams** — drive a weapon into the ground, and the ground answers:

- **Ground Slam** — a wave of broken earth in a cone; knocks back and stuns
- **Sunder** — a fracture that runs forward in three growing, erupting steps
- **Earthshatter** — spikes of rock erupt out of the ground in a fan
- **Tectonic Slam** — four burning fissures tear out around you
- **Ice Crash** — three widening rings of shattering cold
- **Glacial Hammer** — a heavy cold blow that chills everything it touches
- **Infernal Blow** — a burning slam; what you kill with it detonates
- **Leap Slam** — leap through the air and come down weapon-first

**Spells**:

- **Fireball** — exploding orb of flame, ignites
- **Firestorm** — meteors rain on the ground you picked, for two seconds
- **Frostbolt** — slow piercing shard, chills
- **Ice Nova** — ring of frost around you
- **Freezing Pulse** — a cone of shards that lose their bite with distance
- **Frost Bomb** — a crystal that drinks the heat, then detonates
- **Vortex** — an implosion of cold that leaves chilled ground behind
- **Arc** — lightning that chains between foes, shocks
- **Spark** — five erratic sparks that skitter off and linger
- **Ball Lightning** — a slow orb pulsing lightning into everything near it
- **Storm Call** — marks the ground; a column of lightning answers it
- **Discharge** — a huge nova of fire, ice and lightning at once
- **Ethereal Knives** — a fan of seven piercing spectral blades
- **Bladefall** — three widening waves of blades out of nothing
- **Blade Vortex** — blades orbit you for six seconds, shredding all nearby

Ailments: **ignite** burns over time, **chill** slows, **shock** amplifies
damage taken. Ailment effect scales with the tree and with Malevolence.

### Slams put a hole in the ground

Every slam plays the same animation — overhead, then driven down — and every one
leaves the same evidence: a dust cloud, a crack decal, an expanding shockwave
ring, a shove of the camera and a spray of dirt. What differs is what comes up
afterwards, and each of those is its own effect drawn on the ground: Sunder's
fracture stepping forward, Earthshatter's spikes of rock, Tectonic Slam's
burning fissures, Ice Crash's rings.

Leap Slam and Flicker Strike get an animation of their own — crouch, launch,
tuck at the top of the arc, then drive the weapon down and land on it — and the
exile really does leave the ground: the shadow stays behind and shrinks while
the sprite rises.

## Aura gems

The other half of the library. An aura gem is socketed into one of five aura
sockets and then switched **on**, at which point it holds a slice of your
maximum mana for as long as it runs and changes what you are. Seventeen of them,
and they work the way their Path of Exile namesakes do.

**Heralds** — cheap, and they turn your kills into a chain reaction:

- **Herald of Ash** — adds fire damage; what you kill bursts into flame
- **Herald of Ice** — adds cold damage; what you kill shatters in a nova
- **Herald of Thunder** — adds lightning damage; bolts fall on foes near the
  one you struck

**Offence** — Hatred (+40% cold and adds cold), Anger (fire), Wrath (lightning),
Precision (+4% crit, +10% attack damage), Zealotry (+30% spell damage),
Malevolence (+40% ailment effect), and **Righteous Fire**, which sets you alight:
everything near you burns, your fire damage goes up by half, and it burns your
own life away as long as it runs.

**Defence and utility** — Determination (+320 armour), Grace (+380 evasion),
Discipline (+150 energy shield and a much faster recharge), Haste (+15% attack
and cast speed, +12% movement), Clarity (mana regeneration), Vitality (life
regeneration), Purity of Elements (+25% elemental resistance).

Aura gems level like skill gems, and the tree's **aura effect** nodes scale
every one of them at once. Reservation is real: run Hatred, Determination and
Grace together and you have 10% of your mana left to cast with, which is exactly
the trade the game wants you to think about. The running auras orbit the exile
as coloured motes and sit next to your gear on the HUD.

## The bestiary

Zombies, skeleton warriors, skeleton archers, cultist casters and gas bloaters
(they explode — keep your distance) hold the gloomy biomes. The bright ones have
their own:

- **Scorpions** — fast, pincered, and they lead with the tail
- **Sand serpents** — hooded, and they spit venom from across the room
- **Carrion beetles** — armoured, slow, and they take a great deal of killing
- **Frost wisps** — hovering, trailing, and they throw ice
- **Magma hounds** — four-legged, very fast, and burning inside
- **Jungle stalkers** — the only thing on the list still shaped like a person

Packs roam every map and new ones crawl out of the dark over time. Rare monsters
have names, auras, far more life — and guaranteed gem drops.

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
- `--ui <panel>` — open a panel on the first frame, for headless screenshots:
  `inventory`, `library`, `skills`, `auras`, `tree`, `stats`, `map` or `menu`
- `--biome <short>` — force every atlas node to one biome, so a screenshot can
  be aimed at it: `moor crypt grove desert frost magma jungle lumen ruins marsh
  peak salt fungal`
- `--fps <n>` — render `n` frames with vsync off, print the frame time and quit.
  The renderer is a CPU rasteriser, so this is the only honest way to find out
  what a change to it cost. A busy volcanic map runs about 8.5 ms/frame against
  a 16.7 ms budget.

## How it is put together

| Module | What lives there |
|--------|------------------|
| `main.rs` | the Bevy app: window, camera, input gathering, systems, audio mixer |
| `canvas.rs` | a CPU pixel canvas implementing the slice of the 2d context the game uses |
| `sprites.rs` | every sprite, baked procedurally at boot |
| `items.rs` | modular gear: stats *and* the pixel-art parameters it is drawn from |
| `world.rs` | carving rooms, corridors, liquids and bridges; collision |
| `atlas.rs` | the atlas of nodes, the biome table, the map being run |
| `minimap.rs` | the corner plan and the full-screen area map |
| `skills.rs` | skill gems, aura gems, projectiles, damage, ailments |
| `passives.rs` | the passive tree: its layout, and folding it into modifiers |
| `stats.rs` | the character sheet: level + gear + passives + auras in one place |
| `entities.rs` | the player, monsters and their AI, XP, loot |
| `ui.rs` | which panel has the mouse; the escape menu and character sheet |
| `inventory.rs` | the `R` panel: worn gear, sockets and the pack |
| `tree_ui.rs` | drawing and driving the passive tree |
| `gearmenu.rs` | the `G` library: gear, skill gems and aura gems |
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

The export writes 407 images — every actor sheet, effect, projectile, decal,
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

`js/` is the original vanilla-JS build, kept as the reference the *rendering*
port was measured against. It is a single endless map with nine gems and no
atlas, inventory, tree or auras — everything above is Rust-only, and the JS
build is frozen as the thing the pixel work was checked against rather than a
second copy of the game.

For what both builds do have, the port is checked by rendering both and diffing
the pixels. Baked art is compared by running the same fixed layout through each:

| Compared | Result |
|----------|--------|
| Player, zombie and skeleton sheets + explosion, frost nova, slam dust | 0 of 129,600 pixels differ |
| A modular loadout (horned warhelm, crusader plate, carnage cleaver) | 0 differ |
| Tiles, props, skill icons, item icons, gem sprites, projectiles, decals, orbs | 82 differ, all by 1/255 |
| The lighting pass (light buffer + multiply composite) | 82% exact, rest within 1/255 |

Everything that still differs is a semi-transparent pixel — a weapon's glow, a
blade's trail — where the browser rounds its premultiplied 8-bit blend one step
differently. Nothing is visible on screen.
