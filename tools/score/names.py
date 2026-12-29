"""Names in Stone. A lament in A minor, thirty-six bars of 4/4 at 66 BPM."""

# The first low A searches for C, slips down to B, then reaches all the
# way to E. The E remains over the change of bass to F.
NAME = ((0, 57, 1.36), (1.41, 60, .64), (2.11, 59, .73), (2.91, 64, 3.28),
        (6.26, 65, 1.04), (7.35, 64, 2.52))
UNFINISHED = ((9.93, 62, 1.79), (11.87, 57, .86), (12.79, 59, 3.03))
HOME = ((10.02, 60, .93), (11.02, 59, .81), (11.91, 57, 3.79))

# As the bow lets go, a muted horn remembers the top of its arc.
HORN = ((0, 53, 1.18), (1.28, 52, 1.87), (3.24, 47, .81), (4.11, 48, 2.22))
SECOND = ((0, 60, 2.82), (2.89, 65, .89), (3.86, 69, 2.79),
          (6.73, 67, 1.26), (8.06, 65, 2.32), (10.47, 62, 1.42),
          (12, 64, 3.82))
PRAYER = ((0, 65, 1.39), (1.48, 64, 2.61), (4.22, 57, 2.66),
          (6.98, 60, 1.09), (8.16, 59, 2.14), (10.41, 56, 1.42),
          (11.94, 57, 3.96))

# Bass, cello, viola and upper strings. Let each common tone sound
# through the harmony change. Open the top of the chord only gradually.
HARMONY = (
    ((33, 52, 60, 64), (29, 48, 57, 64), (38, 45, 53, 60), (40, 47, 56, 62)),
    ((36, 45, 52, 60), (29, 48, 57, 64), (38, 45, 53, 60), (33, 52, 60, 64)),
    ((29, 48, 57, 65), (38, 45, 53, 60), (34, 41, 50, 62), (40, 47, 56, 62)),
    ((29, 48, 57, 64), (38, 45, 53, 60), (40, 47, 56, 62), (33, 52, 60, 64)),
    ((33, 45, 52, 60), (31, 43, 52, 60), (29, 48, 57, 64), (40, 47, 56, 62)),
    ((33, 52, 60, 64), (29, 48, 57, 64), (38, 45, 53, 62), (40, 47, 56, 62)),
    ((38, 45, 53, 60), (35, 41, 50, 62), (29, 48, 57, 60), (40, 47, 56, 62)),
    ((33, 45, 52, 60), (29, 48, 57, 64), (38, 45, 53, 60), (40, 47, 56, 62)),
    ((33, 45, 52, 60), (29, 48, 57, 64), (38, 45, 53, 60), (33, 45, 52, 57)),
)
# The desks enter and leave successively. The soloist keeps the first bow.
DEPTH = (1, 2, 2, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 3, 3, 2,
         2, 2, 2, 3, 3, 3, 4, 4, 4, 4, 4, 4, 3, 3, 3, 3, 3, 2, 2, 2)
LEVEL = (-6, -5, -4, -5, -7, -4, -2, -5, -7)


def _strings(note):
    desks = ('CelloEnsSusVib', 'ViolaEnsSusVib', 'ContrabassSusNV', 'ViolinEnsSusVib')
    order = (1, 2, 0, 3)
    for bar, depth in enumerate(DEPTH):
        phrase, step = divmod(bar, 4)
        harmony = HARMONY[phrase][step]
        for i in range(depth):
            # Begin the next bow a fraction early. Stagger the releases
            # and allow a little time before the bass reaches full weight.
            t = 4*bar + (.04, -.11, .18, -.21)[i]
            if bar == 0:
                t = .52
            span = (4.31, 4.26, 4, 4.42)[i]
            level = LEVEL[phrase] - (1, 2, 2, 4)[i]
            if bar in (15, 16, 28, 34):
                level -= 1
            note(desks[i], t, harmony[order[i]], min(span, 144 - t),
                 65 if phrase in (5, 6) else 48, level, 'swell')


def _solo(note, start, line, strength, octave=0):
    for offset, key, span in line:
        peak = span > 2.1
        velocity = 71 if strength >= 2 else 52
        note('SViolinVib', start + offset, key + octave, span, velocity,
             strength + (1 if peak else -1), 'swell' if peak else 'normal')


def _horn(note, start, line, strength):
    for offset, key, span in line:
        note('FHornMute', start + offset, key, span, 53, strength, 'swell' if span > 1 else 'normal')


def arrange(note, drums):
    _strings(note)
    _solo(note, .16, NAME + UNFINISHED, 0)
    _horn(note, 8.87, HORN[:3], -5)
    _solo(note, 16.17, NAME + HOME, 1)
    _horn(note, 24.51, HORN, -4)

    # The answering sixth moves to the violin. The horn stays below
    # the last two sustained notes before the violin drops into its low range.
    _solo(note, 32.15, SECOND, 1)
    _horn(note, 39.91, ((0, 50, 2.73), (2.86, 53, 1.02), (4.12, 52, 3.8)), -3)
    _solo(note, 48.17, PRAYER, 0)
    _horn(note, 54.48, ((0, 53, 1.58), (1.72, 52, 2.07), (3.95, 47, 2.04),
                       (6.08, 48, 3.82)), -4)

    # Lower the bow for four bars. The stopped horn now takes the entire
    # phrase, leaving the high note of its answer to the returning soloist.
    _horn(note, 64.17, NAME[:4] + ((6.26, 60, 1.59), (7.99, 57, 3.57),
                                (11.74, 56, 1.82), (13.68, 59, 2.91)), -1)
    _solo(note, 73.65, ((0, 60, 2.29), (2.44, 59, 1.89), (4.38, 64, 2.02)), 0)

    # The original opening rises an octave, spilling into the second
    # tune. Keep the three moving inner parts below the solo violin.
    _solo(note, 80.13, NAME, 2, 12)
    _solo(note, 90.13, ((0, 74, 2.24), (2.31, 71, 1.43), (3.81, 68, 2.06)), 2)
    _horn(note, 87.91, HORN[:3] + ((4.24, 52, 3.86),), -4)
    _solo(note, 96.17, ((0, 69, 2.29), (2.36, 72, 1.59), (4.03, 74, 3.13),
                        (7.27, 69, .71), (8.07, 65, 2.62), (10.76, 62, 1.11),
                        (12.02, 64, 3.89)), 2)
    _horn(note, 101.04, ((0, 50, 2.87), (2.96, 53, 2.78), (5.84, 52, 2.1),
                        (8.17, 47, 3.42)), -3)

    # Withdraw by degrees. The final E resolves to A on the lowest
    # string of the violin, with neither a bass attack nor a third below.
    _solo(note, 112.21, NAME + UNFINISHED, 0)
    _horn(note, 120.74, HORN[:3], -6)
    _solo(note, 128.31, ((0, 57, 2.21), (2.32, 60, .78), (3.19, 59, 1.01),
                         (4.27, 64, 3.48), (7.91, 62, 1.87), (9.89, 64, 1.63),
                         (11.78, 57, 3.78)), -2)
