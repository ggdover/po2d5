# ASHEN EXILE

A dark isometric action RPG in the spirit of Path of Exile and Diablo, rendered
in sharp Hyper Light Drifter–style pixel art. Everything — characters,
animations, effects, tiles, props, UI, sound — is procedurally baked at load
time. Written in Rust on [macroquad](https://macroquad.rs); the original
JavaScript version is kept in `js/` + `index.html`.

## Run

```
cargo run --release
```

The window scales the fixed 480x270 pixel scene by the largest integer factor
that fits.

To run the original browser version instead, open `index.html` in any browser
(works from `file://`), or serve the folder:

```
python3 -m http.server 8000
# then visit http://localhost:8000
```

## Controls

| Input            | Action                          |
|------------------|---------------------------------|
| `W A S D`        | Move                            |
| Mouse            | Aim                             |
| `LMB`            | Default attack (sword swing)    |
| `RMB Q E R F 1 2 3` | Skill gem slots              |
| `Space`          | Dash (brief invulnerability)    |
| `M`              | Mute                            |
| `Enter`          | Resurrect after death           |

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

## Sprite editor

Every sprite and spritesheet in the game can be repainted in the browser-based
pixel-art editor (no dependencies beyond python3):

```
cargo run -- --export-sprites          # bake all sprites to assets/sprites/generated/ + manifest.json
python3 tools/sprite-editor/serve.py   # then open http://127.0.0.1:8123/
```

The editor lists every game object — actor sheets (all animations × 8
directions), effects, projectiles, gems, tiles, props, decals, icons — with
frame-grid overlay, anchor markers, animation preview, palette, flood
fill / color replace, undo/redo, and PNG import/export. Saving writes an
override to `assets/sprites/<name>.png`, which the game loads instead of the
procedurally baked version on the next start. "Revert" deletes the override.
Overrides must keep the original sheet dimensions (mismatches are skipped with
a warning at boot).

## Debug flags

Rust build (CLI flags):

- `--auto` — skip the title screen
- `--demo` — self-playing demo (grants all gems, spawns packs, auto-fights)
- `--warp N` — simulate N seconds instantly before rendering
- `--sheets` — spritesheet inspector
- `--shot PATH` — save a screenshot after a few frames and exit (headless QA)
- `--lightmap` — present the raw light map instead of the composited scene
- `--export-sprites` — write all baked sprites + manifest for the sprite editor, then exit

JS build (URL query): `?auto`, `?demo`, `?demo&warp=30`, `?sheets` — same
meanings as above.
