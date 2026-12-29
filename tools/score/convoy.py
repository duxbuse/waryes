"""The Last Convoy. Thirty-six pairs of 7/8 and 4/4, quarter note = 124."""


# Bass, open fifth, octave, third and fifth. Keep the thirds above the
# bass register. Each chord lasts a full turn of both sets of wheels.
G_SHARP = (32, 39, 44, 47, 51)
E = (28, 35, 40, 44, 47)
C_SHARP = (37, 44, 49, 52, 56)
B = (35, 42, 47, 51, 54)
D_SHARP = (39, 46, 51, 54, 58)

# The whistle climbs a minor sixth and falls back in thirds. Its last
# pitch always belongs to the *next* chord too, carrying the melody over
# the bass change. The second bar has no separate answering instrument.
WHISTLE = (0, .5, 2.5, 3.5, 5, 6.5)
ARC = (0, 1.5, 2.5, 4.5, 5.5)
TURN = (0, 1, 2, 3.5, 5.5, 6.5)
GLIDE = (0, 2, 3, 5)
LONG = (0, 2.5, 5)
THEME = (51, 59, 56, 51, 56, 59)
# One continuous line. The stretch in the middle moves down to bowed
# cellos, then rises through the muted horn into the full section.
LINE = (
    (G_SHARP, WHISTLE, THEME,                      -3),
    (E,       ARC,     (56, 52, 56, 59, 56),       -3),
    (C_SHARP, ARC,     (52, 49, 56, 61, 56),       -2),
    (G_SHARP, LONG,    (59, 56, 51),               -2),

    (B,       TURN,    (54, 59, 63, 59, 54, 51),   -2),
    (D_SHARP, GLIDE,   (54, 58, 54, 51),           -1),
    (G_SHARP, ARC,     (56, 59, 63, 59, 56),       -1),
    (E,       GLIDE,   (52, 56, 59, 56),            0),

    (G_SHARP, WHISTLE, THEME,                       0),
    (E,       ARC,     (56, 52, 56, 59, 56),        0),
    (C_SHARP, TURN,    (52, 56, 61, 56, 52, 56),   -1),
    (E,       LONG,    (59, 56, 52),               -2),

    (C_SHARP, GLIDE,   (49, 52, 49, 44),           -3),
    (E,       LONG,    (47, 52, 47),               -4),
    (G_SHARP, GLIDE,   (44, 47, 51, 47),           -4),
    (B,       LONG,    (42, 47, 51),               -3),

    (G_SHARP, GLIDE,   (47, 51, 56, 59),           -3),
    (E,       ARC,     (56, 52, 47, 52, 56),       -3),
    (C_SHARP, GLIDE,   (49, 52, 56, 52),           -2),
    (E,       LONG,    (47, 52, 56),               -2),

    (G_SHARP, ARC,     (51, 59, 56, 59, 63),       -2),
    (B,       TURN,    (59, 54, 51, 54, 59, 54),   -1),
    (D_SHARP, ARC,     (51, 54, 58, 63, 58),        0),
    (D_SHARP, LONG,    (54, 58, 51),                0),

    (G_SHARP, WHISTLE, THEME,                       0),
    (E,       ARC,     (56, 52, 56, 59, 56),        1),
    (C_SHARP, ARC,     (52, 49, 56, 61, 56),        1),
    (G_SHARP, GLIDE,   (59, 63, 59, 51),            0),

    (G_SHARP, TURN,    (56, 59, 63, 59, 56, 59),    1),
    (B,       GLIDE,   (63, 59, 54, 51),            1),
    (D_SHARP, ARC,     (54, 58, 63, 58, 54),        0),
    (D_SHARP, LONG,    (51, 54, 51),               -1),

    (G_SHARP, WHISTLE, THEME,                      -2),
    (E,       LONG,    (56, 52, 56),               -3),
    (C_SHARP, GLIDE,   (49, 52, 49, 56),           -4),
    (G_SHARP, LONG,    (51, 59, 56),               -5),
)


# Inner voice of the reprise. Keep it close to the horn, crossing below
# on the high notes. It drops out before each tie across the chord change.
CLARINET = {
    25: (59, 56, 59, 56),
    26: (56, 52, 52, 52),
    27: (56, 59, 56),
    28: (59, 56, 59, 56, 59),
    29: (59, 63, 63),
}


def _wheels(note, drums, at, chord, db, pair):
    root, fifth, octave, _, high_fifth = chord
    quiet = 12 <= pair < 18 or pair >= 32
    climbing = 4 <= pair < 12 or 20 <= pair < 32
    full = 8 <= pair < 11 or 24 <= pair < 31
    power = 10 ** (db / 20)
    low_fifth = fifth if fifth >= 36 else high_fifth
    # Short-short-long, then long-long-short. Let even the slow plucked
    # releases finish before the next chord. The last axle uses a short bow.
    for i, off in enumerate((0, 1, 2, 3.5, 5, 6.5)):
        t = at + off
        down = i in (0, 3)
        if down:
            note('ContrabassPizz', t, root, 1.48, 77, db - 5, 'pluck')
            drums.drum(t, (.28 if quiet else .51) * power, .61, pan=-.21 if not i else .21)
        if quiet and not down and i != 2:
            continue
        if not quiet:
            note('ContrabassSpic', t, root, .38, 78, db - 6, 'accent')
            note('CelloEnsSpic', t + .013, octave if down else low_fifth, .33, 82, db - 5, 'accent')
            if full and down:
                note('TubaStac', t + .024, octave if root < 29 else root,
                     .48, 73, db - 8, 'accent')
        if off <= 5:
            note('CelloEnsPizz' if quiet else 'ViolaEnsPizz', t + .02,
                 octave if quiet else octave + 12, .45, 77, db - 7, 'pluck')
        if climbing and i in (2, 4):
            drums.timp(t, octave, .4, .55)
        if not quiet and i in (2, 5):
            drums.snare(t, (.34 if climbing else .21) * power, seconds=.27)
    if not quiet:
        # A light offbeat under the tune. These are string strokes, not
        # extra pitches stepping between the notes of the triad.
        for off in (1.5, 3, 4.5, 6) if climbing else (3, 6):
            note('ViolaEnsSpic', at + off, fifth + (24 if fifth < 36 else 12), .24, 68, db - 10, 'accent')
            if full:
                note('BassoonStac', at + off + .015, octave, .26, 69, db - 11, 'accent')
        if climbing:
            for off, gain in ((2.98, .14), (3.25, .22), (3.5, .3)):
                drums.snare(at + off, gain, seconds=.17)
    if pair in (7, 23, 27):
        drums.roll(at + 7.49, 1.38, .39)


def _harmony(note, at, chord, db, pair, tie):
    root, fifth, octave, third, _ = chord
    # The bassoon is inside the chord, a sustained voice below the horn.
    # Leave the first run of the whistle open, then grow inwards.
    if pair in (0, 1, 32, 34):
        return
    if 12 <= pair < 20:
        note('ContrabassSusNV', at, root, 5.96, 61, db - 8, 'swell')
        note('ViolaEnsSusVib', at + .04, third + 12, 5.96, 55, db - 10, 'swell')
    else:
        note('BassoonSus', at + .06, third, 5.94, 62, db - 7, 'swell')
        if 8 <= pair < 11 or 24 <= pair < 31:
            note('TromboneSus', at + .02, fifth, 5.91, 68, db - 9, 'swell')
            note('CelloEnsSusVib', at + .04, octave, 5.86, 64, db - 8, 'swell')
    # Bow through the change on a shared note, never the departing root
    # unless it also fits the chord we are about to land on.
    if pair in (3, 7, 11, 15, 19, 23, 27, 31):
        patch = 'ViolaEnsTrem' if pair in (11, 19, 31) else 'CelloEnsTrem'
        note(patch, at + 4.62, tie, 3.94, 58, db - 9, 'rise')
        if pair in (7, 23):
            note('ContrabassTrem', at + 3.5, root, 3.06, 60, db - 9, 'rise')


def arrange(note, drums):
    for pair, (chord, rhythm, melody, db) in enumerate(LINE):
        at = .12 + pair * 7.5
        if pair == 35:
            note('ContrabassSusNV', at, 32, 7.16, 61, -6, 'swell')
            note('CelloEnsSusVib', at, 44, 6.9, 56, -6, 'swell')
            note('ContrabassPizz', at, 32, 3.94, 82, -5, 'pluck')
            drums.drum(at, .3, 2.45)
        else:
            _wheels(note, drums, at, chord, db, pair)
            _harmony(note, at, chord, db, pair, melody[-1])

        voice = 'FHornSus'
        if 12 <= pair < 16:
            voice = 'CelloEnsSusVib'
        elif 16 <= pair < 20 or pair in (33, 34):
            voice = 'FHornMute'
        for i, (key, off, end) in enumerate(zip(melody, rhythm, rhythm[1:] + (7.5,), strict=True)):
            pickup = rhythm == WHISTLE and i == 0
            length = end - off - (.29 if i == len(melody)-1 else .18)
            note('FHornStac' if pickup else voice, at + off, key, length,
                 83 if pickup else 75, db + (3 if pickup or i == 1 else 2),
                 'accent' if pickup else 'normal')
            if pair in CLARINET and i < len(melody)-1:
                note('ClarinetSus', at + off + .024, CLARINET[pair][i],
                     min(length, 6.42 - off), 54, db - 8, 'normal')
