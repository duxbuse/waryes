"""Scorched Earth. 88 bars of 4/4 at 156 BPM. Times are quarter beats."""

KNOCKS = ((0, 50, .32), (.5, 50, .31), (1, 51, 1.19),
        (2.5, 50, .34), (3, 46, .32), (3.5, 45, 1.86))
OATH = ((0, 51, 1.34), (1.5, 50, 1.32), (3, 46, .4), (3.5, 45, 1.31))
ANSWER = ((5, 48, .37), (5.5, 51, .39), (6, 50, 1.39))


def _knocks(note, drums, at, weight, joined=False):
    t = at + .16
    for i, (offset, key, span) in enumerate(KNOCKS):
        if at == 24 and i == 5:
            continue
        if joined and i == 5:
            span = 1.18
        short = span < .5
        pos = t + offset
        gain = (1, -1, 3, 1, 0, 3)[i] + weight
        shape = 'accent' if short else 'normal'
        note('CelloEnsSpic' if short else 'CelloEnsSusVib', pos, key, span,
             64 if at == 24 else 101 if short else 78, gain, shape)
        if at != 24:
            note('BassoonStac' if short else 'BassoonSus', pos - .008, key, span,
                 87 if short else 76, gain - 4, shape)
        if at not in (0, 24):
            note('FHornStac' if short else 'FHornSus', pos + .013, key, span,
                 86, gain - (3.3 if joined else 2), shape)
        if at >= 112 or (at in (16, 88) and not short):
            note('TromboneStac' if short else 'TromboneSus', pos + .016, key, span,
                 84, gain - (6.3 if joined else 5), 'accent')
        if not short and (at in (0, 16) or joined and i == 2):
            drums.timp(pos, key, .57, .69)
    if joined:
        _answer(note, drums, t, weight - .6)
    elif at != 24:
        for j, off in enumerate((6, 6.5)):
            drums.drum(t + off, .79 if not j else .59, .51)
            note('CelloEnsSpic', t + off, 50, .28, 93, -2 - j, 'accent')
            note('TubaStac', t + off + .01, 38, .35, 92, -3 - j, 'accent')
            note('ContrabassSpic', t + off - .009, 38, .32, 85, -3 - j, 'accent')
        if at == 8:
            note('CelloEnsTrem', t + 6.93, 51, .96, 70, -7, 'rise')


def _answer(note, drums, t, weight):
    # Shorten the A in the lead so the C of the brass answer comes through.
    for i, (offset, key, span) in enumerate(ANSWER):
        pos = t + offset
        gain = weight + (0, 0, 2)[i]
        pick = 'Stac' if i < 2 else 'Sus'
        note('CelloEnsSpic' if i < 2 else 'CelloEnsSusVib', pos, key, span,
             90, gain, 'accent' if i < 2 else 'normal')
        note('Trombone' + pick, pos + .007, key, span, 85, gain - 1, 'accent')
        note('Bassoon' + pick, pos - .006, key, span, 82, gain - 3, 'accent')
        if t > 39:
            note('Tuba' + pick, pos + .018, key - 12, span, 85, gain - 5, 'accent')
        if t > 47 and int(t) != 80:
            force = .54 if int(t) in (56, 96) else 1
            drums.drum(pos, force * (.42 if i < 2 else .8), .39 if i < 2 else .85)


def _oath(note, drums, at, weight):
    t = at + .16
    for i, (offset, key, span) in enumerate(OATH):
        pos = t + offset
        gain = weight + (2, 1, -1, 2)[i]
        shape = 'accent' if i == 2 else 'normal'
        note('CelloEnsSusVib', pos, key, span, 59 if at == 104 else 80, gain, shape)
        if at != 104:
            note('FHornSus', pos + .012, key, span, 78 if at < 56 else 84, gain - 1, shape)
        if at in (48, 56, 96) or at >= 288:
            note('ViolaEnsSusVib', pos + .021, key + 12, span, 57, gain - 8, 'swell')
        if at in (56, 96) or at >= 288:
            note('BassoonSus', pos - .011, key, span, 86, gain - 4)
    if at == 104:
        note('BassoonVib', t + 3.59, 45, 2.59, 53, -5, 'swell')
    else:
        _answer(note, drums, t, weight)


def _motor(note, drums, start, basses, weight=0):
    """Running sixteenths. Hand the accents to the basses in groups of 3, 3, 2."""
    for b, root in enumerate(basses):
        bar = start + b * 4
        t = bar + .13
        if bar in (28, 108):
            note('ContrabassTrem', t + .03, 38, 3.72, 82, -3.65, 'rise')
            note('ViolaEnsTrem', t + .97, 51, 2.85, 62, -8, 'rise')
            drums.timp(t + 2.03, 50, .5, .72, roll=True)
            continue
        if bar in (24, 104):
            drums.drum(t, .56, 1.63)
            note('ContrabassPizz', t, 38, 1.4, 92, -1.65, 'pluck')
            continue
        brief = bar in (124, 340)
        note('ContrabassSusNV', t, root, 1.6 if brief else 3.67, 76, weight - 4.65)
        if bar in (12, 44, 60, 84, 100, 116):
            note('ViolaEnsTrem', t + .12, 58, 3.62, 59, weight - 9, 'rise')
        for i, offset in enumerate((0, .5, .75, 1, 1.5, 2, 2.5, 2.75, 3, 3.5)):
            if bar == 0 or (b % 2 and i in (2, 5, 7)) or (brief and offset >= 1.5):
                continue
            accent = i in (0, 4, 6)
            bow = root if i in (0, 6, 8) else 38
            note('ContrabassSpic', t + offset, bow, .41 if accent else .19,
                 88 if accent else 68, weight - (2.65 if accent else 6.65), 'accent')
            if i in (0, 3, 4, 6, 8) and not (bar < 8 or 32 <= bar < 40):
                note('ViolaEnsSpic', t + offset, root + 19, .31, 85 if accent else 73,
                     weight - (9 if accent else 12), 'accent')
            if accent and bar % 8 == 0 and bar != 32:
                note('TubaStac', t + offset, root, .35, 87, weight - 6, 'accent')
        # Taper the battery before the slower responses. Let the snare
        # fall away first and add it back after the string pickup.
        force = {20: .82, 32: .60, 56: .88, 60: .50, 80: .68, 100: .52, 112: .73,
                 288: .7, 316: .76, 340: .67}.get(bar, 1)
        drums.drum(t, .81 * force, .73)
        drums.snare(t + 1, .52 * force, flam=bar in (16, 48, 56, 88, 96, 112, 288, 320))
        if brief:
            continue
        drums.drum(t + (1.75 if b % 2 else 1.5), .54 * force, .52)
        drums.timp(t + 2, root + 12, .49 * force, .5)
        drums.drum(t + 2.5, .58 * force, .67)
        if bar not in (60, 100):
            drums.snare(t + 3, .66 * force)
        if b % 2 == 0:
            drums.snare(t + 2.75, .1)
        if bar in (12, 44, 60, 84, 100, 116):
            drums.roll(t + 4.01, .96, .37)


def _opening(note, drums):
    for start, weight in [(0, 0), (8, 0), (16, 1), (24, -3)]:
        _knocks(note, drums, start, weight)
    _motor(note, drums, 0, (38, 38, 38, 33, 38, 34, 38, 38))
    for start, weight in [(32, -.5), (40, -.5), (48, 0), (56, 1.5)]:
        _oath(note, drums, start, weight)
    _motor(note, drums, 32, (38, 38, 38, 33, 38, 34, 38, 31), -.5)
    note('OrganQuiet', 32.2, 45, 7.58, 61, -12, 'swell')
    note('OrganQuiet', 48.2, 50, 6.1, 68, -11, 'swell')

    _break(note, drums)
    _motor(note, drums, 80, (38, 33, 38, 34, 38, 31, 38, 38, 38, 31, 38, 33))
    for start, weight in [(80, 0), (88, 1), (112, 1), (120, 0)]:
        _knocks(note, drums, start, weight, joined=True)
    _oath(note, drums, 96, 2)
    for off, key in [(0, 39), (.5, 39), (2.5, 38), (3, 34)]:
        note('TubaStac', 96.16 + off, key, .35, 89, -4, 'accent')
        drums.drum(96.16 + off, .49, .54)
    _oath(note, drums, 104, -3)
    for off in (0, .5):
        note('CelloEnsSpic', 110.16 + off, 50, .34, 77, -2.6, 'accent')
        note('ContrabassSpic', 110.14 + off, 38, .4, 88, -2, 'accent')
        drums.drum(110.15 + off, .34, .48)


def _break(note, drums):
    # Four bars at half time. Space the knocks twice as far apart, then
    # bring forward the plucked strings beneath the horn's long D.
    drums.drum(64.13, .43, 1.72)
    note('ContrabassSusNV', 64.15, 38, 7.41, 54, -6, 'swell')
    for off, level in [(0, -4), (1, -6)]:
        note('CelloEnsPizz', 64.16 + off, 50, .66, 79, level, 'pluck')
        note('UprightPiano', 64.14 + off, 38, 2.33, 66, level - 2, 'pluck')
    for off, key, length, level in [(2, 51, 2.54, 0), (4.83, 50, .83, -2),
                                    (5.9, 46, .82, -2), (6.95, 45, 3.15, 0)]:
        note('CelloEnsSusVib', 64.16 + off, key, length, 56, level,
             'swell' if length > 1 else 'normal')
    note('OrganQuiet', 70.3, 45, 6.67, 64, -9, 'swell')
    note('ContrabassSusNV', 72.2, 33, 5.58, 62, -7, 'rise')
    for off, key, length in [(0, 48, .78), (1, 51, .75), (2, 50, 2.8)]:
        note('BassoonVib', 74.16 + off, key, length, 63, -1)
        note('FHornSus', 74.19 + off, key, 4.56 if off == 2 else length, 63, -5, 'swell')
    note('ViolaEnsTrem', 75.85, 51, 4.61, 59, -11, 'rise')
    note('ContrabassTrem', 76.1, 38, 4.57, 69, -8, 'rise')
    for at in (78.14, 78.64):
        drums.drum(at, .34, .51)
        note('TubaStac', at, 38, .37, 77, -6.6, 'accent')
        note('CelloEnsSpic', at, 50, .38, 77, -4.6, 'accent')
    drums.roll(79.99, 2.77, .4)


def _first_movement(play, drums):
    # Let each lead breathe into the next. Drop the short bows first,
    # then tie the sustained parts over the piano and the returning pulse.
    def note(patch, at, key, length, velocity, gain, shape='normal'):
        if 22 <= at < 24:
            gain -= 1
        if 28 < at < 32 and patch.endswith('Trem'):
            length += .76
            gain -= 1.5
        if 32 < at < 32.3 and patch == 'FHornSus':
            at, length, gain, velocity, shape = 31.64, 1.85, -2, 72, 'swell'
        if 32 < at < 36:
            gain -= (36 - at) * .67
        if 56 < at < 64 or 100 < at < 104:
            end = 64 if at < 64 else 104
            distance = end - at
            if patch == 'ContrabassSusNV':
                gain -= 1.6
            elif 1 < distance < 2 and key == 50 and patch == 'CelloEnsSusVib':
                length = 3.13 if end == 64 else 2.09
                gain -= 5.5 if end == 64 else 4.3
                velocity, shape = 65, 'swell'
            elif 1 < distance < 2 and key == 50 and patch == 'BassoonSus':
                length, gain, velocity, shape = 2.68, -5.5, 61, 'swell'
            else:
                amount = max(0, 1 - distance / 8) ** 2
                gain -= amount * (10 if patch.endswith(('Spic', 'Trem', 'Stac')) else 6.3)
        if 104 < at < 105 and patch in ('ContrabassPizz', 'CelloEnsSusVib'):
            gain -= 1.2
        if 108 < at < 111 and patch.endswith('Trem'):
            length += .96
            gain -= 1
        for start in (80, 112):
            if start < at < start + 3.5:
                gain -= .67 * (start + 3.5 - at) + (.65 if start == 112 else 0)
        play(patch, at, key, length, velocity, gain, shape)

    _opening(note, drums)
    _handoff(play, drums)
    _dissolve(play, drums)
    _build(play, drums)
    _last_return(play, drums)


def _handoff(note, drums):
    # Carry the bass under the fourth call instead of leaving the cello isolated.
    note('ContrabassSusNV', 22.32, 38, 6.1, 61, -5, 'normal')
    note('CelloEnsTrem', 22.98, 50, 1.95, 60, -6, 'swell')
    note('ViolaEnsSusVib', 22.83, 57, 4.93, 50, -11, 'swell')
    note('BassoonSus', 25.18, 51, 1.34, 62, -6, 'swell')
    note('CelloEnsSusVib', 27.66, 45, 2.98, 63, -3, 'swell')
    note('OrganQuiet', 26.74, 45, 6.19, 55, -11, 'rise')
    # The brass reply is heard in the distance before The Oath begins.
    for beat, key, span, weight in [(29.16, 48, .39, -6), (29.66, 51, .38, -5), (30.16, 50, 1.37, -2)]:
        note('FHornSus', beat, key, span, 71, weight, 'normal')
        note('BassoonSus', beat + .024, key, span, 63, weight - 2, 'normal')
    for off, weight in [(0, -8), (1, -9), (1.5, -8), (2.5, -9), (3, -6), (4, -8), (5, -7),
                       (5.5, -7), (6, -4), (6.5, -7), (7, -4), (7.5, -5)]:
        note('ContrabassSpic', 24.13 + off, 38, .33, 75, weight, 'accent')
    for at, level in [(25.63, .24), (26.63, .36), (28.13, .38), (29.63, .26), (30.13, .51), (31.13, .39), (31.63, .25)]:
        drums.drum(at, level, .61)
    drums.roll(32.06, 1.89, .32)


def _dissolve(note, drums):
    # Echo the low A, already present in the tune. D stays in the room while
    # the brass withdraws and the piano slows to the break's wider pulse.
    note('OrganQuiet', 57.7, 50, 8.32, 62, -9, 'swell')
    note('FHornSus', 62.22, 50, 3.81, 58, -7, 'swell')
    for beat, key, weight in [(60.14, 31, -7), (61.16, 36, -8), (61.66, 39, -7), (62.16, 38, -5), (63.16, 38, -6)]:
        note('UprightPiano', beat, key, 1.91, 60, weight, 'pluck')
    for at, weight in [(62.17, -7), (63.16, -6), (64.16, -5), (65.16, -6), (66.16, -7), (68.16, -9)]:
        note('ContrabassPizz', at, 38, .78, 63, weight, 'pluck')
    for at, level in [(63.16, .31), (65.16, .25), (66.16, .22), (68.16, .15)]:
        drums.drum(at, level, .79)


def _build(note, drums):
    # The half-time accents sprout eighth notes. The held D crosses the
    # downbeat, the full strings returning over the next bar.
    for at, key, level in [(71.14, 33, -13), (72.15, 33, -11), (73.15, 33, -10), (74.15, 36, -8), (75.15, 39, -7)]:
        note('ContrabassPizz', at, key, .77, 64, level, 'pluck')
        drums.drum(at, .12 if at < 74 else .2, .73)
    for beat, key in [(72.16, 45), (73.16, 45), (74.16, 48), (75.16, 51)]:
        note('CelloEnsPizz', beat, key, .54, 58, -11 if beat < 74 else -8, 'pluck')
    for off, weight in [(0, -7), (1, -6), (1.5, -8), (2, -5), (2.5, -6), (2.75, -9), (3, -4), (3.5, -5)]:
        note('ContrabassSpic', 76.13 + off, 38, .36, 76, weight, 'accent')
    for off, level in [(0, .33), (1, .24), (1.5, .28), (3, .43), (3.5, .46)]:
        drums.drum(76.13 + off, level, .61)
    note('CelloEnsSusVib', 76.14, 50, 1.79, 69, -6, 'rise')
    note('OrganQuiet', 76.22, 50, 5.96, 60, -8, 'swell')
    note('ViolaEnsSusVib', 77.13, 57, 5.45, 58, -9, 'swell')
    note('ContrabassSusNV', 78.19, 38, 2.6, 67, -5, 'rise')
    drums.timp(78.31, 50, .48, .72, roll=True)


def _last_return(note, drums):
    # A shorter version of the same exchange at the final breath.
    note('OrganQuiet', 93.14, 50, 5.6, 55, -10, 'swell')
    note('ViolaEnsTrem', 94.14, 51, 2.7, 57, -8, 'rise')
    note('OrganQuiet', 100.12, 50, 7.46, 57, -10, 'swell')
    note('ContrabassSusNV', 102.23, 38, 6.44, 71, -5, 'swell')
    note('FHornSus', 104.19, 51, 1.37, 67, -6, 'swell')
    note('FHornSus', 105.63, 50, 1.45, 66, -6, 'swell')
    note('CelloEnsTrem', 108.76, 50, 3.91, 70, -5, 'rise')
    note('BassoonSus', 110.23, 50, 2.53, 68, -3, 'swell')
    note('FHornSus', 109.16, 48, .43, 67, -6, 'accent')
    note('FHornSus', 109.66, 51, .42, 69, -5, 'accent')
    note('FHornSus', 110.16, 50, 2.33, 70, -3, 'swell')
    for off, weight in [(1, -8), (1.5, -9), (2.5, -7), (3, -7), (4, -7), (5, -6), (5.5, -7), (7, -4), (7.5, -4)]:
        note('ContrabassSpic', 104.13 + off, 38, .32, 74, weight, 'accent')
    for off, level in [(1.5, .22), (2.5, .23), (4, .31), (5.5, .34), (7, .46), (7.5, .34)]:
        drums.drum(104.13 + off, level, .78)
    drums.roll(112.04, 2.17, .38)
    note('ContrabassSusNV', 109.47, 38, 3.75, 67, -4, 'rise')
    note('ViolaEnsSusVib', 126.48, 57, 2.39, 57, -10, 'swell')
    note('ContrabassTrem', 126.33, 38, 2.49, 73, -7, 'rise')


# The slow horn line reaches over two turns of the bass. On its return
# the violas take just the top half while the horns join the chant.
LAMENT = ((0, 50, 2.3), (2.5, 53, .7), (3.5, 57, 3.4), (7, 55, .79),
          (8, 51, 2.33), (10.5, 50, 1.97), (13, 48, .47), (13.5, 51, .46),
          (14, 50, 2.15))


def _pursuit(note, drums):
    # The first ending turns into a moving bass. Keep the pair of knocks
    # steady as the bassoon starts answering the horn a little earlier.
    note('FHornSus', 126.21, 50, 4.3, 68, -5, 'swell')
    note('OrganQuiet', 127.23, 45, 7.6, 59, -9, 'swell')
    roots = (39, 38, 34, 33, 31, 34, 36, 38, 39, 38, 36, 34, 31, 33, 34, 38)
    for bar, root in enumerate(roots):
        t = 128.13 + 4 * bar
        gain = (-.5, -1, 0, -1)[bar // 4]
        note('ContrabassSusNV', t, root, 3.85, 74, gain - 4)
        note('UprightPiano', t, root, 1.66, 78, gain - 5, 'pluck')
        # Let the low bows breathe between pairs. The violas complete the turn.
        for j, off in enumerate((0, .5, 1, 1.75, 2, 2.5, 3.5)):
            accent = j in (0, 2, 4)
            pitch = (root, root, root + 7, root, root + 12, root + 7, root)[j]
            note('CelloEnsSpic', t + off, pitch + 12, .31 if not accent else .42,
                 91 if accent else 74, gain - (3 if accent else 7), 'accent')
            if accent:
                note('ContrabassSpic', t + off, root, .39, 87, gain - 5, 'accent')
        if bar % 2 == 0:
            for pos, key, span in KNOCKS:
                note('FHornStac' if span < .5 else 'FHornSus', t + pos + .03,
                     key - (5 if bar in (4, 12) else 0), span, 79, gain, 'accent')
        else:
            for j, key in enumerate(((43, 46, 45) if bar % 4 == 3 else (48, 51, 50))):
                at = t + .65 + .5 * j
                note('BassoonSus', at, key, (.32, .36, 2.23)[j], 79, gain + 1, 'accent')
                if bar >= 7:
                    note('TromboneSus', at + .02, key, (.29, .37, 2.19)[j], 77, gain - 2)
        drums.drum(t, .66, .83)
        drums.drum(t + .5, .31, .38)
        drums.timp(t + 2, root + 12, .47, .65)
        if bar < 14:
            drums.snare(t + 1.5, .44, flam=bar % 4 == 0)
            drums.snare(t + 3, .51)
        if bar % 4 == 3:
            note('ViolaEnsTrem', t + 1.1, 57, 3.46, 63, -7, 'rise')
    for start in (143.68, 175.68):
        for off, key, span in LAMENT:
            note('ViolaEnsSusVib', start + off, key, span, 72, -2, 'swell')
    note('ContrabassTrem', 188.11, 38, 5.39, 67, -5, 'rise')
    drums.roll(192, 2.83, .39)


def _slow_bows(note, drums):
    # From 1:14 the horn finally owns the countermelody. Stretch the knocks
    # across it, pull back to just piano and reeds, then rebuild in triplets.
    roots = (38, 34, 39, 38, 31, 34, 36, 38, 34, 31, 39, 38, 33, 34, 39, 38)
    for bar, root in enumerate(roots):
        t = 192.12 + bar * 4
        thin = 8 <= bar < 12
        note('ContrabassSusNV', t, root, 4.05, 61, -7 if thin else -4, 'swell')
        note('UprightPiano', t, root, 2.86, 68, -5 if not thin else -3, 'pluck')
        note('UprightPiano', t + .99, root + 12, 1.62, 51, -6, 'pluck')
        if bar % 4 == 0:
            for off, key, span in LAMENT:
                note('BassoonVib' if thin else 'FHornSus', t + off + .03, key, span,
                     62 if thin else 84, 0 if thin else 2, 'normal' if span < 1 else 'swell')
                if bar == 4:
                    note('OrganQuiet', t + off, key, span, 60, -6)
        if bar in (0, 4, 12):
            for off, key, span in KNOCKS:
                note('CelloEnsSusVib', t + 2 * off, key, 1.88 * span, 71, -2, 'normal')
        if not thin:
            drums.drum(t, .55, 1.71)
            drums.timp(t + 2, root + 12, .43, .9)
            for off in (0, .5, 2, 2.5):
                note('ContrabassPizz', t + off, root, .62, 81, -4, 'pluck')
        else:
            note('CelloEnsPizz', t + 2.61, root + 12, .83, 64, -5, 'pluck')
        if bar >= 12:
            for j in range(3 * (bar - 11)):
                note('ViolaEnsSpic', t + j / 3, root + 19, .24,
                     83 if j % 3 == 0 else 63, -10 + bar - 12, 'accent')
    for start in (191.56, 206.83, 221.12, 237.66, 252.14):
        note('OrganQuiet', start, 50, 7.31, 51, -8, 'swell')
    # Let the last two notes of the reed phrase call the low bows back in.
    note('CelloEnsTrem', 237.58, 50, 3.34, 68, -4, 'rise')
    note('ContrabassPizz', 239.13, 33, 1.12, 72, -5, 'pluck')
    drums.roll(256.08, 3.43, .43)


def _last_charge(note, drums):
    # The answer starts before the second group of three has finished.
    for bar, root in enumerate((38, 38, 39, 38, 34, 31, 33, 38)):
        t = 256.12 + 4 * bar
        note('ContrabassSusNV', t, root, 3.73, 76, -4)
        for j in range(12):
            accent = j % 3 == 0
            note('CelloEnsSpic' if accent else 'ViolaEnsSpic', t + j / 3,
                 root + (12 if accent else 19), .28, 93 if accent else 69,
                 -3 if accent else -9, 'accent')
        for off, key, span in (KNOCKS if bar % 2 == 0 else ANSWER):
            play = t + off + .04 if bar % 2 == 0 else t + off - 3.96
            note('TromboneSus', play, key, span, 81, 1, 'accent')
            if bar >= 4:
                note('FHornSus', play + .02, key, span, 83, -1)
        drums.drum(t, .79, .72)
        drums.snare(t + 1, .52)
        drums.drum(t + 2.33, .56, .55)
        drums.timp(t + 3, root + 12, .5, .69)
    note('ViolaEnsTrem', 284.05, 57, 5.83, 67, -6, 'rise')
    drums.roll(288.03, 2.38, .42)

    _motor(note, drums, 288, (38, 34, 31, 38, 39, 38, 34, 33, 38, 31, 38, 34, 38, 33))
    for start in (288, 296, 304, 312):
        _oath(note, drums, start, 1 if start < 312 else 0)
        note('OrganQuiet', start - .25, 50, 8.36, 68, -8, 'swell')
    for start in (320, 328, 336):
        _knocks(note, drums, start, 2 if start == 328 else 1, joined=True)
    for off, key, span in LAMENT:
        note('ViolaEnsSusVib', 319.67 + off, key, span, 83, -2, 'swell')
    note('BassoonSus', 339.71, 45, 4.12, 77, -5, 'swell')
    note('ContrabassTrem', 340, 38, 4.58, 71, -6, 'rise')
    drums.roll(344.11, 1.57, .39)
    # One last pair of knocks, the flat second, then a bare D.
    for off, key, length in [(0, 38, .34), (.5, 38, .34), (1, 39, 1.68), (3, 38, 3.75)]:
        t = 344.16 + off
        note('TromboneSus', t, key + 12, length, 93, 0, 'accent')
        note('CelloEnsSpic', t, key + 12, .47, 104, 0, 'accent')
        note('ContrabassSpic', t, key, .61, 93, -2, 'accent')
        drums.drum(t, .89, 1.25)
        drums.timp(t, key + 12, .71, .91)
    note('ContrabassSusNV', 347.19, 38, 5.1, 83, -2)


def arrange(note, drums):
    _first_movement(note, drums)
    _pursuit(note, drums)
    _slow_bows(note, drums)
    _last_charge(note, drums)
