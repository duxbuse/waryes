"""Iron Procession, 60 bars of 4/4 at 112 BPM. Bar numbers start at zero."""

# Signed chord roots and the long-short brass call from score.cpp.
MARCH = (-35, 36, -35, 38, 31, 36, 30, -35)
CALL = (59, 60, 59, 54, 55, 52, 58, 59)


def _riff(bar, root):
    """The original B pedal gives way to moving roots under the calls."""
    base = root if 16 <= bar < 24 or bar >= 40 else 35
    m = bar % 8
    yield 0, base, .69
    yield .75, base, .20
    yield 1, base, .35
    yield 1.5, 36 if m == 6 else base, .44
    if m % 2:
        yield 2, root, 1.29
        yield 3.5, 30 if m == 7 else 36, .43
    else:
        yield 2.25, root, .38
        yield 2.75, root, .21
        yield 3, root + 7, .70


def _low_strings(note, bar, root):
    half_time = 24 <= bar < 32
    for offset, key, length in _riff(bar, root):
        attack = bar * 4 + offset
        strong = length > .6
        if half_time:
            note('ContrabassPizz', attack, key, length, 91 if strong else 54,
                 -3 if strong else -7, 'pluck')
            if strong:
                note('BassoonStac', attack, key + 12, .37, 85, -4, 'accent')
            else:
                note('CelloEnsPizz', attack, key + 12, length, 58, -6, 'pluck')
            continue

        level = -1 if strong else (-6 if length < .25 else -4)
        if offset == 2:
            note('ContrabassSusNV', attack, key, length, 88, -3)
            note('CelloEnsSusVib', attack, key + 12, length - .12, 72, -4)
        else:
            note('ContrabassSpic', attack, key, length, 88 if strong else 58, level, 'accent')
            note('CelloEnsSpic', attack + .012, key + 12, length,
                 96 if strong else 71, level - 1, 'accent')
        if strong and (bar < 16 or bar >= 48):
            note('TubaStac', attack, key, .46, 84, -4, 'accent')
        if strong and (12 <= bar < 16 or bar >= 48):
            note('ViolaEnsSpic', attack, key + 19, .36, 86, -5, 'accent')


def _call(note, bar, m):
    t = bar * 4
    lead, answer = CALL[m], CALL[(m + 1) % 8]
    # The first call stays low. A brighter voice takes each answering pickup
    # on the return, then the last eight bars put the trumpet in front.
    if bar < 24:
        note('FHornSus', t, lead - 12, 2.43, 81, 0)
        note('TromboneSus', t + 2.55, answer - 12, 1.14, 76, -2)
        if m in (3, 7):
            note('FHornStac', t + 3.51, answer, .29, 79, -4, 'accent')
    elif bar < 48:
        note('TromboneSus', t, lead - 12, 2.32, 91, -2)
        note('FHornSus', t + .025, lead, 2.43, 84, -1)
        note('TrumpetSus', t + 2.55, answer, 1.14, 60, -1)
        if m % 2:
            note('TrumpetStac', t + 2.03, lead, .31, 76, -4, 'accent')
    else:
        note('TrumpetSus', t, lead + 12, 2.43 if m % 2 == 0 else 1.52, 80, -1)
        note('FHornSus', t + 2.55, answer, 1.14, 94, 0)
        if m % 2:
            note('TrumpetStac', t + 1.78, lead + 12, .31, 83, -3, 'accent')
        if m in (2, 5, 7):
            note('TrumpetStac', t + 2.55, answer + 12, .36, 94, -3, 'accent')


def arrange(note):
    for bar in range(60):
        t, m = bar * 4, bar % 8
        chord = MARCH[m]
        root = abs(chord)
        third = 3 if chord < 0 else 4
        if bar >= 56:
            # Three impacts, then just the unison B fading into the room.
            if bar < 59:
                key = 36 if bar == 56 else 35
                note('TubaSus', t, key, 2.8, 97, -2)
                note('TromboneSus', t, key + 7, 2.6, 96, -3)
                note('CelloEnsSpic', t, key + 12, .58, 97, -3, 'accent')
                note('FHornSus', t, key + 24, 2.57, 95, -1)
                if bar == 58:
                    note('TrumpetSus', t, key + 36, 2.28, 86, -2)
            note('ContrabassSusNV', t, 35, 3.94, 58, -9 if bar == 56 else -5)
            continue

        march = bar < 8 or 32 <= bar < 40
        calls = 16 <= bar < 24 or bar >= 40
        if march:
            note('ContrabassPizz', t, root, 1.32, 93, -2, 'pluck')
            note('ContrabassPizz', t + 1.5, root, .38, 58, -6, 'pluck')
            note('TubaSus', t + 2, root, 1.77, 72, -4, 'swell')
            if bar < 4:
                note('ContrabassSusNV', t, 35, 3.91, 48, -7)
            else:
                note('TromboneSus', t, root + 7, 1.35, 75, -2)
            if bar >= 32:
                for beat in range(t, t + 4):
                    if beat % 5 == 0:
                        note('ViolaEnsPizz', beat, root + 19, .65, 81, -4, 'pluck')
                if m in (1, 3, 5, 7):
                    note('FHornSus', t + 2.55, CALL[(m + 1) % 8], 1.19, 73, -3, 'rise')
            if bar in (7, 39):
                note('CelloEnsTrem', t + 2.04, 47, 1.86, 82, -5, 'rise')
        else:
            _low_strings(note, bar, root)

        if calls or 32 <= bar < 40:
            # A bowed choir. Keep the thirds close to middle C and give
            # the fifth to a higher desk when the trumpet takes the call.
            note('ViolaEnsSusVib', t + .035, root + third + (24 if root < 32 else 12), 3.59, 58, -7, 'swell')
            note('CelloEnsSusVib', t + .02, root + 7, 3.55, 59, -8, 'swell')
            if bar >= 40:
                note('ViolinEnsSusVib', t + .09, root + 31, 3.45, 55, -8, 'swell')
                note('TromboneStac', t, root + 7, .58, 72, -5, 'accent')
        if calls:
            _call(note, bar, m)
        elif 8 <= bar < 16 and m % 2:
            note('FHornStac', t + 2, CALL[m], .5, 75, -4, 'accent')
            note('FHornStac', t + 2.75, CALL[(m + 1) % 8], .38, 62, -6, 'accent')
        elif 24 <= bar < 32:
            # The straight mute recalls the first two pitches over the
            # plucked half-time passage. Let the bassoon finish the phrase.
            if m < 3:
                note('TrumpetStraightMuteSus', t + .08, CALL[m], 1.94, 54, -3, 'swell')
            elif m < 7:
                note('BassoonSus', t + .05, CALL[m], 2.26, 74, -2)
            else:
                note('CelloEnsTrem', t + .08, 47, 3.65, 84, -5, 'rise')
