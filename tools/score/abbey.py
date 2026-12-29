"""Cold Abbey. A passacaglia in C-sharp minor for organ, bassoon and flute."""

# The four pedal notes outline a descent from C-sharp to G-sharp.
# On the third descent the inner voices start changing twice as fast.
GROUND = ((37, 44, 52), (47, 42, 51), (45, 49, 52), (44, 48, 51))
SHADOW = ((42, 49, 57), (40, 47, 56), (38, 45, 54), (44, 48, 51))
TURN = ((45, 52, 56), (42, 49, 54), (38, 45, 54), (37, 44, 52))
# The fifth hangs in the air. The two little steps after it land half
# a beat early, then the whole tune plunges back beneath its first note.
BREATH = ((0, 56, 3.08), (3, 59, .56), (3.5, 61, 2.54),
          (6, 63, .58), (6.5, 64, 2.81), (9.25, 56, 1.92),
          (11, 54, 1.64), (12.5, 52, 1.03), (13.5, 51, 2.44))
RESPONSE = ((0, 49, 1.64), (1.5, 52, .64), (2, 54, 2.86),
            (4.76, 56, 2.79), (7.5, 57, 1.56), (9, 54, 1.02),
            (10, 50, 2.11), (12, 49, 1.89), (13.75, 48, 2.34))
ASCENT = ((0, 61, 2.43), (2.33, 59, .74), (3, 57, 1.08), (4, 56, 2.14),
          (6, 57, 1.64), (7.5, 61, .61), (8, 62, 2.47), (10.33, 66, .75),
          (11, 64, .59), (11.5, 63, 1.72), (13.12, 61, 2.89))
RESOLVE = ((0, 56, 3.11), (3, 59, .55), (3.5, 61, 4.02), (7.5, 62, 1.64),
           (9, 57, 1.93), (10.87, 56, 1.32), (12, 49, 3.91))


def _sing(note, voice, start, melody, gain, transpose=0):
    for off, pitch, span in melody:
        note(voice, start + off, pitch + transpose, span, 54 if span < 1 else 66,
             gain - (1.7 if span < 1 else 0), 'swell' if span > 2.3 else 'normal')


def _ground(note, verse, chords, weight):
    for bar, (pedal, tenor, alto) in enumerate(chords):
        at = .12 + 16 * verse + 4 * bar
        loud = verse in (6, 7) or (verse == 8 and bar < 2)
        foot = 'OrganLoudPedal' if loud else 'OrganQuietPedal'
        note(foot, at, pedal, 4.12, 60, weight - 3, 'swell')
        if verse == 4 and bar < 2:
            continue
        note('OrganQuiet', at + .07, alto, 4.06, 62, weight - 4, 'normal')
        if verse in (0, 9) and bar < 2:
            continue
        note('OrganQuiet', at + .04, tenor, 4.14, 53, weight - 6, 'swell')
        if verse in (2, 3, 5, 6, 7):
            # Four contrary suspensions. They resolve just before the bass moves.
            upper = ((61, 59), (59, 54), (57, 56), (54, 51))[bar]
            if chords is SHADOW:
                upper = ((57, 56), (54, 52), (57, 54), (52, 51))[bar]
            for i, key in enumerate(upper):
                note('OrganQuiet', at + .11 + 2.58 * i, key, 2.68 if i == 0 else 1.62,
                     53, weight - 6, 'swell')


def arrange(note, drums):
    for verse, (chords, gain) in enumerate((
        (GROUND, -1), (SHADOW, -1), (GROUND, 0), (SHADOW, 0), (TURN, -2),
        (SHADOW, -1), (GROUND, 0), (SHADOW, 1), (GROUND, 0), (TURN, -1),
    )):
        _ground(note, verse, chords, gain)

    _sing(note, 'OrganQuiet', .16, BREATH, 2)
    _sing(note, 'BassoonVib', 15.95, RESPONSE, 1)
    _sing(note, 'FluteSusNV', 23.69, ((0, 69, 4.1), (4, 68, 4.27)), -3)
    _sing(note, 'FluteSusNV', 32.12, BREATH, 1, 12)
    _sing(note, 'OrganQuiet', 32.2, BREATH, -4)
    _sing(note, 'BassoonSus', 40.2, ((0, 45, 3.26), (3, 47, 1.17), (4, 48, 4)), -4)
    _sing(note, 'OrganQuiet', 48.21, RESPONSE, 1, 12)
    _sing(note, 'BassoonVib', 47.85, ((0, 42, 5.81), (5.67, 44, 2.92),
                                     (8.46, 45, 3.8), (12, 44, 4.1)), -2)

    # Leave the two soloists on opposite sides of the pedal. The bassoon
    # climbs through the missing middle voice before the principal enters.
    _sing(note, 'BassoonVib', 63.92, ASCENT, 1, -12)
    _sing(note, 'FluteSusNV', 66.16, ((0, 64, 4.32), (4.18, 66, 3.86),
                                     (8, 62, 2.72), (10.61, 61, 3.6)), -2)
    _sing(note, 'OrganQuiet', 80.07, RESPONSE, 1, 12)
    _sing(note, 'BassoonSus', 86.82, ((0, 40, 1.46), (1.3, 42, 1.98),
                                     (3.14, 45, 2.2), (5.25, 44, 4.88)), -2)
    note('OrganLoud', 92.08, 51, 5.2, 58, -5, 'rise')
    _sing(note, 'OrganLoud', 96.14, BREATH, 0)
    _sing(note, 'FluteExpVib', 96.22, BREATH, -2, 12)
    _sing(note, 'BassoonVib', 112.13, RESPONSE, 1)
    _sing(note, 'OrganLoud', 112.23, RESPONSE, -3, 12)
    _sing(note, 'FluteSusNV', 117.69, ((0, 68, 2.37), (2.23, 69, 3.97),
                                       (6.11, 66, 2.43), (8.4, 63, 2.17)), -1)
    _sing(note, 'BassoonVib', 128.18, BREATH, 1)
    _sing(note, 'OrganQuiet', 128.14, BREATH, -3)
    _sing(note, 'OrganQuiet', 144.18, RESOLVE, 1)
    _sing(note, 'FluteSusNV', 147.72, ((0, 61, 3.96), (3.83, 62, 4.41),
                                       (8.11, 61, 4.04)), -2)
