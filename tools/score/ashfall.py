"""Ashfall. A duet in F minor for clarinet and upright piano, 48 bars of 6/8.

The quarter note is 66. Count two slow beats to each bar.
"""

PIANO = 'UprightPiano'
REED = 'ClarinetSus'

# The reed catches on the same C twice. The piano's answer reaches past
# that note by a semitone before falling back. The last note of each line
# keeps sounding under the first few notes of its partner.
SIGH = (60, 60, 56, 55, 53)
REACH = (58, 61, 60, 56, 55, 53, 52)
SIGH_TIMES = ((0, .33), (.53, .83), (1.46, .91), (2.5, .43), (3.03, 2.57))
REACH_TIMES = ((4.54, .84), (5.51, .4), (6.02, 1.34), (7.51, .4),
               (8.01, .91), (9.06, .81), (10.04, 2.13))

# The left hand walks from F to D-flat to B-flat to C. Avoid returning
# to the tonic at the end of each phrase. The fifth line starts its climb
# with the quiet low B-flat that would usually come in the third bar.
BASS = (
    (41, 37, 34, 36), (41, 37, 34, 36), (37, 34, 41, 36), (41, 37, 39, 36),
    (34, 37, 41, 39), (37, 34, 30, 36), (41, 37, 34, 36), (37, 34, 41, 39),
    (34, 37, 41, 36), (41, 37, 34, 36), (37, 34, 36, 36),
)
THIRD = {41: 56, 37: 53, 34: 49, 36: 52, 39: 55, 30: 46}
WEIGHT = (-2, -1, 0, -1, -2, -2, 0, 1, 0, 0, -2)


def _left_hand(note, at, phrase):
    # The wrist falls on the dotted beats, rocking back to the thumb.
    # Let the middle of the phrase thin out as the right hand enters.
    for bar, root in enumerate(BASS[phrase]):
        t = at + 3*bar
        weight = WEIGHT[phrase] - (1 if bar in (1, 3) else 0)
        note(PIANO, t, root, 3.16, 49, weight - 4, 'pluck')
        if phrase in (0, 4, 10) and bar == 3:
            continue
        if phrase in (1, 2, 3, 7, 8, 9):
            note(PIANO, t + .54, root + 7, 1.49, 42, weight - 8, 'pluck')
        note(PIANO, t + 1.52, root + (7 if phrase in (0, 4, 5) else 12), 1.67,
             46, weight - 6, 'pluck')
        if phrase in (6, 7, 8) or (phrase == 9 and bar < 2):
            note(PIANO, t + 2.01, THIRD[root], 1.47, 43, weight - 8, 'pluck')
            if bar < 3:
                note(PIANO, t + 2.53, root + 7, .76, 44, weight - 9, 'pluck')


def _sing(note, at, voice, keys, rhythm, weight, octave=0):
    for j, (key, (off, span)) in enumerate(zip(keys, rhythm)):
        accent = (0, 1, 1, -2, 0, -2, -1)[j]
        if voice == PIANO:
            hold = span if j == 0 and keys[0] == keys[1] else span + .42
            # The high F rings through the reed even at a lighter touch.
            gain = weight + accent - (4 if key + octave >= 77 else 2)
            note(PIANO, at + off, key + octave, hold, 55 + accent, gain, 'pluck')
        else:
            shape = 'swell' if span > 1.5 else 'normal'
            note(REED, at + off, key + octave, span, 52 + accent, weight + accent, shape)


def _interlude(note, at, phrase):
    # In the middle eight the clarinet stretches the reach across four
    # bars. The piano anticipates the turn at the top of each breath.
    first = phrase == 4
    keys = (58, 61, 60, 56, 55, 53, 51) if first else (56, 61, 65, 63, 61, 58, 55)
    rhythm = ((0, 1.71), (2.02, .91), (3.07, 2.26), (5.5, .37),
              (6, 1.39), (7.58, 1.44), (9.21, 2.79))
    _sing(note, at, REED, keys, rhythm, -1 if first else 0)
    for offset, key, span in ((.93, 65, .38), (1.5, 65, 1.31), (3.62, 61, 1.69),
                              (5.01, 60, 1.84), (7.99, 56, 1.49), (9.06, 55, 1.14),
                              (10.41, 53 if first else 52, 2.04)):
        note(PIANO, at + offset, key, span, 49, -5, 'pluck')


def arrange(note, drums):
    # The two players exchange lines. Keep the upper piano part an octave
    # from the reed until both reach the high F in the ninth phrase.
    falling = (60, 60, 56, 53, 51)
    lifting = (60, 60, 61, 63, 65)
    lower = (58, 61, 60, 56, 55, 53, 51)
    turning = (58, 61, 60, 58, 56, 55, 53)
    high = (61, 65, 63, 61, 60, 58, 55)
    lines = {
        0: (REED, SIGH, REACH),
        1: (REED, SIGH, turning),
        2: (PIANO, SIGH, lower),
        3: (PIANO, falling, REACH),
        6: (REED, SIGH, turning),
        7: (REED, lifting, high),
        8: (PIANO, (65, 65, 61, 60, 58), high),
        9: (REED, SIGH, REACH),
        10: (PIANO, SIGH, REACH),
    }
    for phrase, weight in enumerate(WEIGHT):
        at = phrase*12 + .13
        _left_hand(note, at, phrase)
        if phrase in (4, 5):
            _interlude(note, at + .08, phrase)
            continue
        first, call, answer = lines[phrase]
        second = PIANO if first == REED else REED
        octave = 12 if first == PIANO and phrase != 8 else 0
        _sing(note, at + .07, first, call, SIGH_TIMES, weight, octave)
        _sing(note, at + .06, second, answer, REACH_TIMES, weight, 12 if second == PIANO else 0)
        if first == PIANO:
            # The reed holds a single note under the borrowed tune.
            anchor = {2: 53, 3: 56, 8: 53, 10: 56}[phrase]
            note(REED, at + .51, anchor, 3.9, 48, weight - 4, 'swell')
            if phrase != 10:
                note(PIANO, at + 8.56, 65, .71, 49, weight - 4, 'pluck')
                note(PIANO, at + 9.12, 64 if phrase == 3 else 67, 2.83, 48, weight - 5, 'pluck')
        else:
            # The clarinet's last breath grows longer on each return.
            if phrase > 0:
                note(REED, at + 6.11, 53 if phrase != 7 else 60, 2.38, 49, weight - 3, 'swell')
            note(REED, at + 9.11, 55, 1.33, 48, weight - 3)
            note(REED, at + 10.55, 51 if phrase == 7 else 52, 1.42, 49, weight - 2, 'swell')

    # The last answer comes short of its high note. Leave only the fifth
    # below the reed until the right hand lets go.
    _sing(note, 132.23, REED, SIGH, SIGH_TIMES, -3)
    for at, key, span, gain in ((132.13, 41, 3.76, -6), (133.7, 48, 2.41, -7),
                                (135.19, 37, 3.29, -6), (136.71, 70, 1.24, -5),
                                (138.28, 60, 3.16, -6), (139.75, 56, 1.96, -6),
                                (141.22, 41, 2.74, -6), (141.39, 48, 2.28, -9)):
        note(PIANO, at, key, span, 44, gain, 'pluck')
    note(REED, 138.66, 55, 2.06, 43, -5, 'swell')
    note(REED, 141.13, 53, 2.79, 39, -5, 'swell')
