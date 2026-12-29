"""Iron Procession. A crooked funeral march in B-flat minor, 36 bars of 5/4."""

# One long stride and a quick catch of the heel, then the two-beat answer.
# The initial F falls a fifth and the answer takes us back to it.
STRIDE = ((0, 65, 1.04), (1.25, 58, .21), (1.5, 61, .98))
TURN = ((3, 60, .39), (3.5, 65, 1.04))
HALT = ((3, 60, .39), (3.5, 58, 1.25))
SALUTE = STRIDE + TURN

# The second strain turns the opening leap upside down. The first half
# still fits the same snare drag, even as the phrase spills over the bar.
INSPECTION = ((0, 58, 1.04), (1.25, 65, .21), (1.5, 63, 1.26),
              (3.07, 61, .96), (4.16, 60, 1.92), (6.25, 59, .21),
              (6.5, 61, .99), (8, 60, .38), (8.5, 58, 1.21))
MUTINY = ((0, 61, 2.16), (2.3, 63, .43), (3, 66, 2.48),
          (5.67, 65, .32), (6, 63, .35), (6.5, 60, 1.32),
          (8, 61, .43), (8.7, 58, 1.33))

# Root, fifth and passing note. Leave the ground still until the ear
# has had both statements of the first call.
COLUMN = ((34, 41, 32), (34, 41, 32), (30, 37, 31), (29, 36, 33))
DISPUTE = ((39, 46, 38), (37, 44, 37), (35, 42, 36), (29, 36, 33))
ROUT = ((30, 37, 38), (39, 46, 36), (37, 44, 35), (34, 41, 33))

# The footsteps recede into silence. Leave a full two bars clear of
# the bass drum, then build to the downbeat under the snare roll.
STEPS = {10: .91, 11: .68, 12: .42, 13: .20, 16: .22, 17: .48, 18: 1., 19: .91}


def _call(note, t, phrase, level, horn=False):
    patch = 'FHornMute' if horn else 'TrumpetHarmonMuteSus'
    for off, key, length in phrase:
        short = length < .6
        note(patch, t + off, key - 12 if horn else key, length, 72 if short else 74,
             level - (1 if short else 0), 'accent' if short else 'normal')


def _cadence(drums, t, force, bar):
    # A single bare snare learns the signal. The extra strokes arrive in
    # the gaps, never on top of the quick trumpet pickup.
    for off, volume in ((0, .67), (1.25, .25), (1.5, .52), (3, .61), (3.5, .52)):
        drums.snare(t + off, volume * force, flam=off == 3 and bar % 2 == 1, seconds=.26)
    if bar >= 4 and bar % 4 in (1, 2):
        for off in (.75, 2.5, 2.75, 4.5):
            drums.snare(t + off, .2 * force, seconds=.19)
    if bar % 4 == 3:
        drums.roll(t + 4.9, 1.16, force * .4)
    drums.drum(t, (.89 if bar in (8, 18, 28) else .72) * force, .77)
    drums.drum(t + 3, .5 * force, .51)


def _step(note, drums, t, chord, bar, level):
    root, fifth, approach = chord
    if 12 <= bar < 18:
        level -= (0, 1, 3, 3, 2, 1)[bar - 12]
        note('ContrabassSusNV', t, root, 3.32, 68, level - 5, 'swell')
        note('ContrabassPizz', t + 3, root, 1.39, 72, level - 1, 'pluck')
        note('ContrabassPizz', t + 4.5, approach, .41, 67, level - 4, 'pluck')
        if bar in STEPS:
            drums.drum(t, .72 * STEPS[bar], .67)
            drums.snare(t, .53 * STEPS[bar], seconds=.26)
            drums.snare(t + 3, .17, seconds=.27)
            drums.snare(t + 3.5, .25, seconds=.23)
        return

    _cadence(drums, t, STEPS.get(bar, .67 if bar < 4 else 1.), bar)
    note('ContrabassPizz', t, root, 1.83, 80, level, 'pluck')
    note('ContrabassPizz', t + 3, root, 1.43, 80, level, 'pluck')
    if bar >= 2:
        note('ContrabassPizz', t + 2.55, fifth, .36, 72, level - 5, 'pluck')
        note('ContrabassPizz', t + 4.64, approach, .29, 69, level - 4, 'pluck')
    if bar < 2:
        return

    # Brass feet fill the spaces after each part of the salute. During
    # the mutiny their accents turn round into two plus three.
    offsets = (.5, 2, 3.5) if 20 <= bar < 26 else (2.59, 4.66)
    for off in offsets:
        note('TromboneStac', t + off, root + 12, .24, 72, level - 4, 'accent')
        if bar % 4 != 3:
            note('FHornStac', t + off + .021, fifth + 12, .23, 70, level - 7, 'accent')


def _refrain(note, start, force, full=False):
    # The first two calls stay on the same mute. Now cut the third in
    # half, letting the lower voice answer before it takes the whole line.
    t = start + .16
    _call(note, t, SALUTE, force)
    _call(note, t + 5, SALUTE, force)
    _call(note, t + 10, STRIDE, force)
    _call(note, t + 10, TURN, force + 1, True)
    _call(note, t + 15, STRIDE + HALT, force, True)
    if full:
        _call(note, t + .02, TURN, force - 3, True)
        _call(note, t + 5.02, SALUTE, force - 4, True)
        _call(note, t + 15.02, HALT, force - 1)


def _overlaps(note):
    # Let the incoming player take a breath of the outgoing phrase.
    # Enter on a shared pitch, well below the solo, before changing
    # register. Leave the gaps between the first two salutes untouched.
    for at, key, span in (
        (11.74, 46, 1.82), (28.72, 53, 2.38), (51.74, 46, 1.82),
        (78.89, 53, 2.32), (151.74, 46, 1.82),
    ):
        note('FHornMute', at, key, span, 58, -10, 'swell')
    for at, key, span in (
        (18.72, 58, 1.31), (38.72, 58, 2.31), (68.89, 58, 2.27),
        (88.72, 58, 2.31), (161.77, 65, 1.69),
    ):
        note('TrumpetHarmonMuteSus', at, key, span, 56, -12, 'swell')

    # Keep a low note across the bar while the two mutes cross above it.
    for at, key, span in ((18.72, 41, 2.25), (108.77, 46, 2.68),
                          (118.77, 46, 2.68), (158.73, 41, 2.93)):
        note('TromboneVib', at, key, span, 56, -9, 'swell')


def arrange(note, drums):
    for block, chords in enumerate((COLUMN, DISPUTE, COLUMN, ROUT, DISPUTE, ROUT, ROUT, COLUMN, DISPUTE)):
        for i, chord in enumerate(chords):
            bar = block * 4 + i
            if bar == 35:
                break
            _step(note, drums, .13 + bar * 5, chord, bar, (-1, -1, 0, -2, -1, 0, 1, 0, 0)[block])

    _refrain(note, 0, 1)
    _call(note, 20.16, INSPECTION, 1)
    _call(note, 30.16, INSPECTION, 1, True)
    _refrain(note, 40, 1, full=True)
    # The snare recedes. Keep the low F under the first trumpet note
    # when the march returns, then clear the way for the plucked bass.
    _call(note, 60.16, MUTINY, -1.5, True)
    _call(note, 70.16, MUTINY, -4)
    _call(note, 80.16, INSPECTION[:4], -4, True)
    _call(note, 80.16, INSPECTION[4:], -2, True)
    for at, key, duration, level in (
        (58.7, 46, 5.99, -5), (65, 51, 3.9, -7), (69, 49, 5.7, -9),
        (75.2, 46, 4.3, -9), (79.6, 51, 4.63, -8), (84.3, 44, 3.8, -7),
        (88.17, 41, 3.14, -5),
    ):
        note('TromboneVib', at, key, duration, 56, level, 'swell')
    drums.roll(90.12, 2.47, .37)
    _call(note, 90.16, SALUTE, 1)
    _call(note, 95.16, STRIDE + HALT, 1)
    for start in (100, 110, 120):
        _call(note, start + .16, MUTINY, 2, horn=start == 110)
        # Let the partner catch the last two pitches in the other octave.
        _call(note, start + .18, MUTINY[-2:], -3, horn=start != 110)
    _call(note, 130.16, INSPECTION, 2)
    _refrain(note, 140, 2, full=True)
    _call(note, 160.16, STRIDE, 2, True)
    _call(note, 160.16, TURN, 2)
    _call(note, 165.16, SALUTE, 2)
    _call(note, 170.16, STRIDE + HALT, 2)
    _call(note, 170.18, STRIDE + HALT, -2, True)
    # The tune has gone but the boots keep its exact rhythm.
    for off, key, span in STRIDE + HALT:
        t = 175.13 + off
        final = off == 3.5
        note('ContrabassPizz', t, key - 24, 1.53 if final else .51, 86, 1, 'pluck')
        note('TromboneSus', t + .014, key - 12, span, 74, 0, 'accent')
        drums.snare(t, .68, flam=final)
        drums.drum(t, .81 if final else .58, .89)
    _overlaps(note)
