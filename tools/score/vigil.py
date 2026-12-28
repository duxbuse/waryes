"""Blackwater Vigil. A piano and harp waltz with four bars for winds alone."""

CHANGES = (-40, 36, 31, 35, -40, -33, 36, 35, -40, 38, 36, 31, -33, -40, 35, 35)
TUNE = (71, 72, 71, 66, 67, 69, 67, 66, 64, 66, 67, 62, 64, 59, 63, 66)


def broken_chord(note, bar, root, third):
    t = bar * 3
    # Carry the weight on one, then let the right hand lag a little behind
    # the harp. Swap hands on the way out of the unaccompanied quartet.
    first, second = 'UprightPiano', 'Harp'
    if 36 <= bar < 48:
        first, second = second, first
    weight = -2 if bar < 4 else -4 if bar < 36 else -5 if bar < 56 else -3 - 2 * (bar - 56)
    note(first, t, root + (12 if bar >= 36 else 0), 2.68, 55, weight, 'pluck')
    if bar >= 57:
        return
    note(second, t + .525, root + 7, 1.77, 58, weight - 1, 'pluck')
    note(first, t + 1.012, third, 1.76, 69 if 16 <= bar < 32 else 53, weight, 'pluck')
    if bar % 2 or bar >= 24:
        note(second, t + 1.49, root + 19, 1.38, 66, weight - 1, 'pluck')
    if bar >= 8:
        note(second, t + 2.05, root + 12, 1.07, 61, weight - 2, 'pluck')
    if bar % 4 == 1:
        note(first, t + 2.52, root + 19, .86, 48, weight - 3, 'pluck')


def arrange(note):
    for bar in range(60):
        t, m = bar * 3, bar % 16
        chord = CHANGES[m] if bar < 56 else -40
        root, tune = abs(chord), TUNE[m]
        third = root + 12 + (3 if chord < 0 else 4)
        if not 32 <= bar < 36:
            broken_chord(note, bar, root, third)
            if bar < 58:
                note('ContrabassPizz', t + .02, root, 1.92, 76 if bar < 32 else 54,
                     -5 if bar < 8 or bar >= 48 else -3, 'pluck')
                if bar % 4 == 3 or 16 <= bar < 32:
                    note('CelloEnsPizz', t + 2, root + (7 if bar % 4 == 3 else 12),
                         .76, 55, -6, 'pluck')
        if bar == 56:
            note('TubularBells', t, 64, 7.6, 63, -3, 'pluck')
            note('CelloEnsSusVib', t + .09, 52, 6.96, 42, -7, 'swell')
        if bar < 4 or bar >= 56:
            continue

        # The tune rises from the cello to the solo violin. For the last
        # statement, let the cello finish each phrase by itself again.
        if bar < 16 or bar >= 48:
            lead, key = 'CelloEnsSusVib', tune - 12
        elif 32 <= bar < 40:
            lead, key = 'ClarinetSus', tune
        else:
            lead, key = 'SViolinVib', tune
        strong = 24 <= bar < 32 or 40 <= bar < 48
        note(lead, t + .06, key, 2.1 if m % 2 else 2.63, 76 if strong else 55,
             0 if bar < 52 else -2, 'normal' if m % 2 else 'swell')
        if m % 2:
            pickup = TUNE[(m + 1) % 16]
            note(lead, t + 2.06, pickup + key - tune, .83, 53, -2)
        if 12 <= bar < 32 or 40 <= bar < 52:
            middle = third if third >= 48 else third + 12
            note('ViolaEnsSusVib', t + .08, middle, 2.68, 52, -6 if strong else -9, 'swell')
            if bar >= 16:
                note('CelloEnsSusVib', t + .013, root + 7, 2.74, 58, -6, 'swell')
        if 32 <= bar < 40:
            note('BassoonSus', t + .04, root + 12, 2.74, 45, -5, 'swell')
            note('OboeSusNV', t + .13, third + 12, 2.54, 52, -6, 'swell')
            if m % 2:
                note('FluteSusNV', t + 1.47, root + 31, 1.36, 53, -7, 'swell')
        if 36 <= bar < 52:
            note('ContrabassSusVB', t, root, 2.75, 54, -7, 'swell')
        if strong:
            note('ViolinEnsSusVib', t + .08, root + 31, 2.53, 57, -6, 'swell')
            if bar >= 40:
                note('FluteSusVib', t + .14, tune + 12, 1.72, 66, -6, 'swell')
                note('FluteSusNV', t + 2.03, TUNE[(m + 1) % 16] + 12, .86, 54, -7)
                note('Harp', t + 2.51, third + 12, 1.03, 58, -7, 'pluck')
        if 24 <= bar < 32 or bar >= 40:
            bell = bar % 4 == 0
            note('TubularBells' if bell else 'Harp', t, tune, 3.6 if bell else 1.8,
                 66, -7 if bell else -6, 'pluck')
