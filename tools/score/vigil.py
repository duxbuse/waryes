"""Blackwater Vigil. A B minor waltz for harp, oboe and low cello at 64 BPM."""

# The harp plays the tune alone before the oboe takes it up. F-sharp leans
# into G, folds back on itself, then drops a third. Wait for the low B.
SIGH = ((0, 66, 1.21), (1.38, 67, .49), (2.02, 66, .77),
        (2.93, 62, 1.61), (4.72, 61, 1.73), (6.81, 59, 2.37))
ANSWER = ((0, 64, 1.04), (1.29, 66, .57), (2.04, 64, .81),
          (3.01, 61, 1.38), (4.56, 62, 1.53), (6.23, 61, 1.42), (7.94, 58, 1.75))
# A second, wider arch. On its return the top note gives way to a rest.
ARCH = ((0, 59, .82), (.97, 62, .79), (2.03, 67, 2.08),
        (4.31, 66, .63), (5.12, 64, 1.52), (6.82, 62, 2.11))

# The left hand walks through inversions. The right picks out the changing
# inner voice, leaving the high strings free for the tune.
CHORDS = {
    'Bm': (35, 42, 47, 50, 54), 'Bm/F#': (30, 35, 42, 47, 50),
    'G': (31, 38, 43, 47, 50), 'G/B': (35, 38, 43, 47, 50),
    'Em': (28, 35, 40, 43, 47), 'Em/G': (31, 35, 40, 47, 52),
    'D/A': (33, 38, 45, 50, 54), 'D': (38, 45, 50, 54, 57),
    'C#dim': (37, 43, 49, 52, 55), 'F#7': (30, 37, 42, 46, 52),
    'F#sus': (30, 37, 42, 47, 49), 'A': (33, 40, 45, 49, 52),
}
# Each row is four bars. Alter the picking pattern across a phrase rather
# than resetting both hands at every downbeat.
VERSES = (
    (('Bm', 'G', 'Bm/F#', 'F#sus'), '0110', -2),
    (('Bm', 'G', 'Em', 'Bm/F#'), '1221', -1),
    (('Em', 'A', 'F#sus', 'F#7'), '2120', -1),
    (('Bm', 'G/B', 'D/A', 'F#7'), '1233', 0),
    (('Em', 'G', 'Bm/F#', 'D/A'), '3343', 0),
    (('Em/G', 'F#sus', 'G', 'F#7'), '4342', 1),
    (('Bm', 'G', 'Em/G', 'F#sus'), '2101', -1),
    (('C#dim', 'G/B', 'F#sus', 'F#7'), '0012', -2),
    (('Bm', 'G/B', 'Em/G', 'D/A'), '3434', 1),
    (('G', 'Em', 'C#dim', 'F#7'), '3321', 0),
    (('Bm/F#', 'G', 'Em/G', 'F#sus'), '1210', -1),
    (('Bm', 'G/B', 'Bm/F#', 'Bm'), '1000', -3),
)
# (beat within bar, string in chord). A thumb just behind the fingers on
# the second beat makes the line breathe. Only the middle passage runs in triplets.
PICKING = {
    '0': ((0, 0), (.73, 1), (1.94, 3)),
    '1': ((0, 0), (.49, 1), (1.05, 2), (1.58, 4), (2.12, 3)),
    '2': ((0, 0), (.47, 2), (1.03, 3), (1.51, 4), (2.06, 2), (2.54, 1)),
    '3': ((0, 0), (.36, 1), (.68, 2), (1.02, 3), (1.54, 4), (2.07, 3), (2.58, 2)),
    '4': ((0, 0), (.4, 2), (.75, 3), (1.06, 4), (1.41, 3),
          (1.73, 1), (2.02, 2), (2.32, 3), (2.67, 4)),
}


def _harp(note):
    for verse, (harmony, strokes, level) in enumerate(VERSES):
        for bar, (symbol, stroke) in enumerate(zip(harmony, strokes)):
            at = 12 * verse + 3 * bar + .09
            # Let the left hand gather strength before the oboe reenters.
            lift = {(7, 3): 2, (8, 0): -1}.get((verse, bar), 0)
            for offset, string in PICKING[stroke]:
                if verse == 11 and bar == 3 and string == 3:
                    continue
                key = CHORDS[symbol][string]
                duration = (2.91, 1.81, 1.42, 1.23, 1.09)[string]
                accent = (1, -4, -2, -3, -1)[string]
                note('Harp', at + offset, key, duration, 48 + 3 * level + accent,
                     level + lift + accent, 'pluck')
    # Stagger the last bass chord and let the fifth decay first.
    note('Harp', 141.22, 47, 2.71, 40, -5, 'pluck')


def _sing(note, patch, at, melody, gain):
    cello = patch == 'CelloEnsSusVib'
    for offset, key, span in melody:
        quiet = span < .7
        shape = 'swell' if span > 1.9 else 'normal'
        note(patch, at + offset, key - 12 if cello else key, span,
             49 + gain - (3 if quiet else 0), gain - (2 if quiet else 0), shape)


def _solo_harp(note, at, melody, gain):
    for offset, key, span in melody:
        note('Harp', at + offset, key, span + .41, 55, gain, 'pluck')


def arrange(note, drums):
    _harp(note)
    _solo_harp(note, .16, SIGH, 1)
    # The oboe starts its inhalation over the tail of the last harp note.
    note('CelloEnsSusVib', 8.07, 42, 5.44, 40, -8, 'rise')
    _sing(note, 'OboeSusVib', 11.84, SIGH, -2)
    note('CelloEnsSusVib', 14.7, 43, 3.27, 47, -5, 'swell')
    note('CelloEnsSusVib', 18.03, 40, 2.83, 47, -5, 'swell')
    _solo_harp(note, 21.17, ((0, 62, 1.1), (1.37, 61, 1.59)), -1)
    _sing(note, 'OboeSusVib', 24.19, ANSWER, -1)
    _sing(note, 'CelloEnsSusVib', 31.43, ((0, 59, 1.32), (1.54, 58, 3.06)), -4)

    # Cross the voices. The cello sings the first phrase while the oboe
    # waits for a place to enter on its last syllable.
    _sing(note, 'CelloEnsSusVib', 36.16, SIGH, -2)
    _sing(note, 'OboeSusVib', 42.94, ((0, 62, 1.37), (1.53, 61, 1.66),
                                      (3.49, 58, 1.49)), -3)
    _sing(note, 'OboeSusVib', 48.21, ARCH, 0)
    _sing(note, 'CelloEnsSusVib', 51.16, ((0, 59, 2.68), (2.93, 61, 2.52),
                                         (5.84, 62, 3.27), (9.32, 59, 2.45)), -5)
    _sing(note, 'OboeSusVib', 59.85, ANSWER, 0)
    _solo_harp(note, 68.61, ((0, 62, .84), (1.01, 61, .91), (2.13, 58, 1.11)), -2)

    # A verse without the reed. The slow lower melody rubs against the
    # top notes of the harp before the third wind entrance.
    _sing(note, 'CelloEnsSusVib', 71.96, ARCH, -2)
    _solo_harp(note, 77.91, SIGH, 0)
    _sing(note, 'OboeSusVib', 83.93, ((0, 64, 2.52), (3.28, 62, 1.19),
                                      (4.72, 59, 1.58), (6.58, 61, 2.76)), -2)
    note('CelloEnsSusVib', 89.64, 42, 5.12, 53, -5, 'rise')
    note('CelloEnsSusVib', 94.91, 46, 1.38, 49, -2)

    # The fastest fingerwork sits under the broadest breath. Let the
    # cadence descend through the three players, losing a note each time.
    _sing(note, 'OboeSusVib', 96.1, SIGH, 1)
    _sing(note, 'CelloEnsSusVib', 96.21, ((0, 59, 2.77), (2.97, 62, 2.84),
                                         (5.97, 64, 2.76), (8.93, 62, 3.15)), -3)
    _sing(note, 'OboeSusVib', 106.42, ARCH[:4], 0)
    _sing(note, 'CelloEnsSusVib', 111.56, ANSWER, -3)
    _solo_harp(note, 115.13, ((0, 64, 1.26), (1.58, 61, 1.17), (3.05, 58, 1.72)), -2)
    _sing(note, 'OboeSusVib', 120.13, SIGH[:5], -2)
    _sing(note, 'CelloEnsSusVib', 126.28, SIGH[:4], -4)
    _solo_harp(note, 132.11, SIGH[:3], -2)
    _sing(note, 'OboeSusVib', 135.36, ((0, 62, 1.83), (2.31, 61, 2.91)), -5)
    note('CelloEnsSusVib', 140.85, 47, 3.22, 41, -6, 'swell')
