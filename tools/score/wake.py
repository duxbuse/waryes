"""Red Wake. A rowing chant in E, 112 bars of 6/8 at dotted quarter = 104."""

# Count twelve eighths. Hold the first pull, then lean on the pickup to
# bar two. Two different endings carry the same pull across the deck.
# Each row gives onset, drum pitch, brass duration and stroke weight.
PULL = ((0, 40, 1.20, 1.), (1.5, 43, .71, .68), (2.5, 45, .39, .61))
PORT = PULL + ((3, 48, .81, .98), (4, 47, 1.07, .84))
STARBOARD = PULL + ((3, 41, .81, .98), (4, 40, 1.07, .91))

# A variation in three against two. Start with the top of the call,
# linger on the A, then dig back down to the low drum.
CROSS = ((0, 48, .72, 1.), (1, 47, .69, .72), (2, 45, 1.67, .85),
         (4, 43, .63, .69), (5, 40, .75, .90))
CREST = ((0, 45, 1.14, .93), (1.5, 48, .71, .65), (2.5, 47, .41, .66),
         (3, 52, .82, .99), (4, 48, 1.32, .87))
# A single chant gathers weight with each pass. Let it circle on the
# same cadence several times before dropping to the low E.
# One line per eight bars. The middle break and final collision are freer.
WAVES = (
    (PORT, PORT, PORT, STARBOARD),
    (PORT, PORT, CREST, CROSS),
    (CROSS, CREST, CROSS, STARBOARD),
    (PORT, PORT, CREST, STARBOARD),
    (CROSS, CROSS, CREST, CROSS),
    (CROSS, CREST, PORT, STARBOARD),
    (PORT, STARBOARD, PORT, STARBOARD),
    (STARBOARD, PORT, CROSS, STARBOARD),
    (PORT, PORT, PORT, CREST),
    (PORT, PORT, PORT, STARBOARD),
    (CROSS, CREST, CROSS, STARBOARD),
    (CREST, CROSS, CREST, STARBOARD),
    (PORT, STARBOARD, PORT, STARBOARD),
)
FORCE = (.83, .87, .91, .97, .87, .95, .76, .78, .86, .97, .92, .99, 1.)


def _skins(drums, t, line, wave, turn):
    force = FORCE[wave]
    port = turn % 2 == 0
    pan = -.31 if port else .31
    # The leading timpani plays the whole melody at the tuba's pitch.
    # A pair of low strokes pulls the rowers into the next bar.
    for off, key, span, weight in line:
        length = .39 if span < .55 else .88 if weight > .90 else .55
        drums.timp(t + off, key, force * weight, length)
    drums.drum(t, force * .84, 1.09, pan)
    if port:
        drums.drum(t + 5.23, force * .49, .28, -pan)
        drums.drum(t + 5.50, force * .80, .42, -pan)
    if wave == 0 and turn < 2:
        return
    # Add a second pull under the opening leap as the drums build.
    drums.drum(t + 3, force * .73, .78, -pan)
    if wave in (2, 3, 5, 9, 10, 11) or turn == 2:
        drums.drum(t + 1, force * .37, .34, pan)
        drums.drum(t + 1.5, force * .55, .53, -pan)
        drums.drum(t + 3.5, force * .33, .41, pan)
    if wave in (3, 5, 9, 11):
        drums.timp(t + .5, 40, force * .38, .36)
        drums.drum(t + 2.25, force * .29, .32, -pan)
        if not port and turn == 1:
            drums.drum(t + 4.5, force * .65, .42, pan)
    if turn == 3 and wave not in (3, 8, 12):
        # Carry the roll through the bar line underneath the next attack.
        drums.timp(t + 4.47, 47 if wave % 2 else 40, force * .52, .67, roll=True)


def _voice(note, t, line, desk, level, velocity, *, answers_only=False):
    for i, (off, key, span, _) in enumerate(line):
        if answers_only and i < 3:
            continue
        short = span < .50
        patch = desk + ('Stac' if short else 'Sus')
        pitch = key + (12 if desk == 'Trombone' else 0)
        stress = 1 if i in (0, 3) else -2 if short else 0
        note(patch, t + off, pitch, span, velocity + 3 * stress, level + stress,
             'accent' if short or i == 0 else 'normal')


def _crew(note, t, line, wave, turn):
    # Keep the trombone out front throughout. The low instrument moves
    # underneath it in long breaths, then adds attacks to the same tune.
    strong = wave in (3, 9, 12)
    _voice(note, t, line, 'Trombone', 1 if strong else 0, 94 if strong else 88)
    if wave == 0 and turn == 0:
        return
    if wave == 12 or (wave in (3, 9, 11) and turn >= 2):
        _voice(note, t + .016, line, 'Tuba', -2, 90)
        return

    # The same held E supports both the rise through G and the drop
    # from C to B. Introduce the moving bass one degree at a time.
    if wave in (0, 1, 2, 4, 8):
        root = 33 if line == CREST else 36 if line == STARBOARD else 40
        note('TubaSus', t + .05, root, 5.97, 72, -6 if wave == 0 else -4, 'swell')
    else:
        roots = {PORT: (36, 40), STARBOARD: (40, 33), CREST: (33, 36), CROSS: (40, 36)}
        first, second = roots[line]
        note('TubaSus', t + .03, first, 2.78, 79, -4, 'normal')
        note('TubaSus', t + 2.96, second, 3.05, 79, -4, 'swell')


def _trough(note, drums, t, second):
    # Stretch the chant across four bars. The timpani still knock in the
    # old gaps. One long breath and a rising fifth round off the transition.
    line = STARBOARD if second else PORT
    for off, pitch, span, weight in line:
        drums.timp(t + off * 2, pitch, .74 * weight, min(1.45, span * 1.4))
    for off, gain in ((0, .63), (3, .38), (6, .61), (9, .42)):
        drums.drum(t + off, gain, 1.21, -.23 if off < 6 else .23)
    drums.drum(t + 5.23, .32, .34, .2)
    drums.drum(t + 5.50, .48, .44, .2)
    key = 41 if second else 40
    drums.timp(t + 9.11, key, .39, 1.22, roll=True)
    note('TubaSus', t + .56, key, 10.72, 72, -4, 'swell')
    note('TromboneSus', t + 8.19, key + 7, 4.16, 68, -4, 'rise')


def _rebuild(note, drums, t, line, turn):
    _skins(drums, t, line, 7, turn)
    if turn < 2:
        note('TubaSus', t + .5, 36 if not turn else 40, 5.48, 70, -5, 'swell')
        _voice(note, t, line, 'Trombone', -3, 72, answers_only=True)
    else:
        _voice(note, t, line, 'Trombone', -2, 84)
        note('TubaSus', t + .12, 36 if turn == 3 else 40, 5.96, 73, -5, 'rise')


def _wreck(note, drums, t):
    # The brass locks into octaves. Only the drums move ahead of the
    # pulse, squeezing the distance between the heavy strokes.
    for bar, lag in enumerate((3, 1.5, .5)):
        at = t + bar * 6
        _voice(note, at, PORT, 'Trombone', 0, 92)
        _voice(note, at + .02, PORT, 'Tuba', -2, 93)
        for off, key, _, weight in PORT:
            drums.timp(at + off, key, weight * .90, .72)
        drums.drum(at, .94, 1.03, -.29)
        drums.drum(at + lag, .81, .67, .29)
        drums.drum(at + lag + 1.5, .53, .5, .29)
    # Three final syllables in unison. Let F scrape against the rolling E.
    drums.timp(t + 16.56, 40, .59, 1.21, roll=True)
    for off, key, length in ((18, 45, .73), (19, 41, 1.33), (20.5, 40, 3.03)):
        drums.drum(t + off, .96, 1.62)
        drums.timp(t + off + .02, key, .97, 1.45)
        note('TubaSus', t + off, key, length, 102, -2, 'accent')
        note('TromboneSus', t + off + .02, key + 12, length, 92, -1, 'accent')


def arrange(note, drums):
    for wave, lines in enumerate(WAVES):
        start = .14 + 24 * wave
        if wave == 6:
            _trough(note, drums, start, False)
            _trough(note, drums, start + 12, True)
            continue
        for turn, line in enumerate(lines):
            t = start + 6 * turn
            if wave == 7:
                _rebuild(note, drums, t, line, turn)
            else:
                _skins(drums, t, line, wave, turn)
                _crew(note, t, line, wave, turn)
    _wreck(note, drums, .14 + 24 * len(WAVES))
