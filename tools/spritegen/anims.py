"""Which clip in the Great Sword Pack plays which of the game's animations, and
how many sprite frames each one is worth.

Frame counts are chosen per animation rather than uniformly: a locomotion cycle
needs enough frames that the feet do not stutter, a one-shot attack needs enough
that the swing reads, and an idle needs very few because almost nothing moves.
"""

# name, clip, (start, end) as fractions of the clip, frames, fps, looping
ANIMS = [
    # --- the eight-way locomotion set -------------------------------------
    # forward, backward and both side-steps, so the exile can walk any of the
    # four WASD directions while facing any of the eight
    ("idle",       "great sword idle.fbx",        0.00, 1.00,  8,  8.0, True),
    ("run",        "great sword run (2).fbx",     0.00, 1.00, 10, 16.0, True),
    ("run_back",   "great sword run.fbx",         0.00, 1.00, 10, 14.0, True),
    ("run_side_l", "great sword strafe (3).fbx",  0.00, 1.00, 10, 15.0, True),
    ("run_side_r", "great sword strafe (4).fbx",  0.00, 1.00, 10, 15.0, True),
    # --- what the exile does when it arrives -------------------------------
    ("melee",      "great sword slash.fbx",       0.00, 1.00,  9, 20.0, False),
    ("cast",       "spell cast.fbx",              0.00, 1.00,  8, 14.0, False),
    ("slam",       "great sword jump attack.fbx", 0.18, 0.86,  9, 16.0, False),
    ("leap",       "great sword jump.fbx",        0.00, 1.00,  8, 16.0, False),
    ("dash",       "great sword slide attack.fbx",0.00, 0.55,  6, 22.0, False),
    ("reload",     "draw a great sword 1.fbx",    0.00, 1.00,  7, 12.0, False),
]

# every sprite is drawn in all eight facings
DIRS = 8
