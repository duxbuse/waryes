"""Cold Abbey. Forty four-beat bars, with a reed hymn over the D toll."""

CHORDS = (
    -38, 34, -36, -38, 39, 34, 33, -38,
    -38, -38, 39, 34, -43, -38, 39, 33,
    -38, 34, -43, 33, 39, -38, 34, 33,
    -43, 39, 34, 33, -38, 39, 33, 33,
    -38, 34, 39, 33, -38, 39, -38, -38,
)
HYMN = (62, 65, 63, 62, 67, 65, 61, 62, 69, 70, 67, 65, 67, 62, 63, 61)


PICKUPS = {7: (65, 67), 11: (62, 65), 15: (64, 61), 19: (64, 65),
           23: (64, 69), 27: (69, 67), 31: (64, 61)}


def arrange(note):
    for bar, chord in enumerate(CHORDS):
        t, m = bar * 4, bar % 8
        root = abs(chord)
        third = root + 12 + (3 if chord < 0 else 4)
        fifth = root + 19
        full = 24 <= bar < 36
        level = (-3, -2, -1, 0, -1)[bar // 8]
        if bar % 8 == 0 or bar == 38:
            # The bell sounds in its natural octave. The piano gives it a
            # sympathetic low D underneath, shifting to A for the brass entrance.
            key = 69 if bar == 24 else 62
            note('TubularBells', t, key, 6.5, 82, -3 if bar == 38 else 0, 'pluck')
            note('UprightPiano', t + .008, key - 24, 4, 73, -2, 'pluck')

        # Keep the first and last two bars spare. The organ voices successively
        # enter above the pedal, with the viola taking the inner line at the peak.
        note('ContrabassSusNV', t, root, 3.82, 69 if full else 51,
             level - (5 if bar >= 38 else 2), 'swell')
        if bar == 0:
            note('CelloEnsSusVib', t + .45, 45, 3.4, 43, -6, 'rise')
            continue
        if bar == 39:
            continue
        organ = 'OrganLoud' if full else 'OrganQuiet'
        note(organ, t + .04, root + 12, 3.76, 60, level - 5, 'swell')
        if bar < 24 or bar >= 36:
            note(organ, t + .13, third, 3.54, 64, level - 4)
        else:
            note('ViolaEnsSusVib', t + .05, third, 3.77, 75, -5, 'swell')
        if bar < 16 or bar >= 32:
            note('CelloEnsSusVib', t + .08, root + 7, 3.62, 54, level - 4, 'swell')
        if bar < 4 or bar >= 36:
            if bar == 37:
                note('ClarinetSus', t + .19, 63, 2.82, 46, -4, 'swell')
                note('ClarinetSus', t + 3.1, 62, 3.49, 39, -6, 'swell')
            continue

        # Answer the hymn from the other side of the room. In the central
        # variation the strings take the fifth, then the third over the horns.
        melody = HYMN[bar % 16]
        if 16 <= bar < 24:
            melody = fifth
        elif 24 <= bar < 32:
            melody = third + 12
        lead = ('ClarinetSus' if bar < 8 else 'OboeSusVib' if bar < 16 else
                'ViolaEnsSusVib' if bar < 24 else 'ViolinEnsSusVib')
        length = (2.58, 3.11, 2.44, 2.03, 2.62, 3.22, 2.29, 2.08)[m]
        note(lead, t + .17, melody, length, 56 if bar < 16 else 73,
             -1 if m in (2, 5, 7) else 0, 'normal' if m % 2 else 'swell')
        if bar < 16:
            note('BassoonSus', t + .06, melody - 12, 3.31, 55, -6, 'swell')
        if bar in PICKUPS:
            # The flute anticipates the next phrase after the reed or bow lifts.
            a, b = PICKUPS[bar]
            note('FluteSusNV', t + 2.4, a, .67, 52, -5)
            note('FluteSusNV', t + 3.12, b, .76, 56, -4)
        if 9 <= bar < 24:
            note('Harp', t + 1.51, third + 12, 1.5, 62, -7, 'pluck')
            if bar % 2 == 0:
                note('Harp', t + 2, root + 24, 1.35, 57, -8, 'pluck')
        if m % 2 == 0:
            reply = melody + (1 if melody == 61 else 3 if melody == 62 else -2)
            note('SViolinVib' if reply >= 55 else 'CelloEnsSusVib', t + 2.79, reply, 1.11, 50, -3)
        else:
            note('Harp', t + 3, fifth, 1.63, 59, -4, 'pluck')
            if bar >= 16:
                note('Harp', t + 3.49, root + 24, 1.1, 56, -6, 'pluck')

        if 16 <= bar < 32:
            for offset, weight in ((0, -2), (1.5, -5), (2, -3), (3, -4)):
                key = root + (7 if offset == 1.5 else 0)
                note('CelloEnsSpic', t + offset, key if key >= 36 else key + 12,
                     .39, 73 if full else 57, weight, 'accent')
            if m in (3, 7):
                note('ViolinEnsTrem', t + 1.4, root + 31, 2.46, 61, -6, 'rise')
        if full:
            note('FHornSus', t, root + 7, 3.42, 86, -1.5)
            if bar >= 28:
                note('FluteSusVib', t + .22, melody + 12, 2.32, 62, -7, 'swell')
                note('TromboneSus', t + .07, root + 12, 3.06, 77, -5, 'swell')
