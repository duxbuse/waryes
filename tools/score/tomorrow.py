"""No Sun Tomorrow. A fugue for four string sections in C minor, 4/4 at 148."""

# The subject leaps up a fifth and recoils below its starting note. Catch
# the leading tone on a short up-bow. The answer shortens the leap to a fourth.
SUBJECT = (0, 7, 3, -1, 0, 8, 7, 5, 3, 2, 3, 5, 2, -1, 0)
ANSWER = (0, 5, 3, -2, 0, 8, 7, 5, 3, 2, 3, 5, 2, -2, 0)
RHYTHM = (0, .5, 1, 1.75, 2, 2.5, 3.5, 4, 4.5, 4.75, 5, 5.5, 6, 6.5, 7, 8)
BASS, CELLO, VIOLA, VIOLIN = 'Contrabass', 'CelloEns', 'ViolaEns', 'ViolinEns'


def _bow(note, section, at, key, span, force):
    short = span <= .5
    sustain = 'SusNV' if section == BASS else 'SusVib'
    patch = section + ('Spic' if short else sustain)
    length = span * (.82 if short else .91)
    note(patch, at, key, length, 83 if short else 70, force, 'accent' if span <= 1 else 'normal')


def _subject(note, section, at, tonic, level, *, answer=False, pace=1, count=15):
    pitches = ANSWER if answer else SUBJECT
    for i, step in enumerate(pitches[:count]):
        offset, end = RHYTHM[i:i+2]
        stress = 1 if i in (0, 1, 5, 14) else -2 if i in (3, 8, 9, 13) else -1
        _bow(note, section, at + offset*pace, tonic + step, (end-offset)*pace, level + stress)


def _counter(note, section, at, tonic, level):
    # Long suspensions over the two leaps. Run up in contrary motion
    # through the turn in the last bar.
    for off, key, length in ((0, 3, 1.5), (1.5, 2, .5), (2, 0, 1.5), (3.5, 3, 1),
                             (4.5, 0, .5), (5, -2, .5), (5.5, 0, .5), (6, 2, .5),
                             (6.5, 5, .5), (7, 3, 1)):
        _bow(note, section, at + off, tonic + key, length, level - (length < 1))


def _sequence(note, at, roots, voices, weight):
    # Cut away the start of the subject, exchanging just its tail. The
    # lower voice steals the next entry before its partner has finished.
    high, low = voices
    for i, root in enumerate(roots):
        t = at + i*4
        scale = (7, 5, 3, 2, 3, 5, 2, 0) if i % 2 == 0 else (3, 2, 0, -1, 0, 3, 7, 5)
        for j, key in enumerate(scale):
            force = weight if j in (0, 4, 6) else weight - 3
            _bow(note, high, t + j*.5, root + 24 + key, .5, force)
        for off, key, span in ((0, 0, 1.5), (1.5, 7, .5), (2, 3, .5), (2.5, 0, .5),
                               (3, 2, .25), (3.25, 3, .25), (3.5, 5, .5)):
            _bow(note, low, t + off, root + 12 + key, span, weight - 2)


def _pedal(note, at, roots, level, restless=False):
    for i, key in enumerate(roots):
        t = at + 4*i
        note('ContrabassSusNV', t, key, 3.93, 68, level, 'swell')
        if restless:
            for off in (0, 1.5, 2.5, 3.5):
                _bow(note, BASS, t + off, key, .5, level + (1 if off == 0 else -1))


def _stretto(note, at, voices, spacing, force):
    for i, (section, key) in enumerate(voices):
        _subject(note, section, at + spacing*i, key, force - (i == 0), answer=key % 12 == 7)


def arrange(note, drums):
    # Exposition. The opening cello has one bow to itself before
    # a sustained C emerges under the end of its run.
    start = .13
    _subject(note, CELLO, start, 48, 1)
    note('ContrabassSusNV', start + 3.44, 36, 4.91, 49, -7, 'rise')
    entries = ((VIOLA, 55, CELLO, 43), (VIOLIN, 60, VIOLA, 60), (BASS, 31, VIOLIN, 67),
               (CELLO, 48, VIOLA, 60), (VIOLA, 60, CELLO, 48), (VIOLIN, 67, VIOLA, 55))
    for i, (section, key, other, lower) in enumerate(entries):
        at = start + 8*(i+1)
        _subject(note, section, at, key, 1, answer=key % 12 == 7)
        _counter(note, other, at, lower, -3)
    _pedal(note, start + 8, (31, 31, 36, 36), -6)
    note('CelloEnsTrem', start + 22, 43, 7.67, 64, -6, 'rise')
    _pedal(note, start + 32, (36, 32, 36, 41, 31, 31), -5, True)
    _sequence(note, start + 56, (36, 31), (VIOLA, CELLO), 0)

    # Episode in the subdominant. The upper line evaporates into tremolo
    # and the turn keeps climbing through two desks.
    _sequence(note, start + 64, (41, 36, 41, 38), (VIOLIN, CELLO), 0)
    _pedal(note, start + 64, (41, 36, 41, 38, 31, 36, 41, 31), -5)
    for i, key in enumerate((60, 63, 65, 62)):
        note('ViolaEnsTrem', 63.22 + i*4, key, 4.46, 68, -7, 'swell')
    _sequence(note, start + 80, (31, 36, 41, 31), (VIOLA, CELLO), 0)
    note('ViolinEnsTrem', 90.22, 62, 6.87, 75, -6, 'rise')

    # Enter a bar apart, first from the bottom up, then in reverse.
    rising = ((BASS, 36), (CELLO, 43), (VIOLA, 60), (VIOLIN, 67))
    for i, voices in enumerate((rising, rising[::-1])):
        at = start + 96 + i*24
        _stretto(note, at, voices, 4, 1)
        _counter(note, VIOLA if i else CELLO, at + 12, 55 if i else 43, -3)
        _sequence(note, at + 20, (36 if i else 31,), (VIOLA, CELLO), -1)
    _pedal(note, start + 104, (36, 31, 31, 36, 36, 31, 36), -5, True)
    note('ViolinEnsTrem', 137.54, 60, 7.19, 67, -6, 'swell')

    # Augmentation. Slow the subject by half while the other players
    # continue counting in eighths. The last of the runs ducks inside
    # the held notes before the full-sized subject returns.
    for i, (section, key) in enumerate(((VIOLIN, 60), (VIOLA, 55), (CELLO, 48))):
        at = start + 144 + i*16
        _subject(note, section, at, key, 0, pace=2, answer=i == 1)
        desk = (VIOLA, CELLO, VIOLIN)[i]
        anchor = (60, 43, 60)[i]
        _counter(note, desk, at, anchor, -4)
        _counter(note, desk, at + 8, anchor, -3)
        shade = (CELLO, VIOLIN, VIOLA)[i]
        for j, step in enumerate((0, 3, 5, 2)):
            pitch = (48, 55, 60)[i] + step
            note(shade + 'Trem', at + 4*j, pitch, 4.17, 63, -8, 'rise')
    _pedal(note, start + 144, (36, 32, 41, 36, 31, 39, 31, 31, 36, 32, 36, 31), -6)

    for i, key in enumerate((48, 43, 41, 48)):
        at = start + 192 + i*8
        _subject(note, CELLO, at, key, 1, answer=i == 1)
        _counter(note, VIOLIN, at, key + 24, -4)
        _subject(note, VIOLA, at + 2, key + 12, -2, count=10)
    _pedal(note, start + 192, (36, 32, 31, 31, 41, 36, 36, 31), -5, True)
    _sequence(note, start + 224, (36, 41, 38, 43), (VIOLIN, CELLO), 0)
    _sequence(note, start + 240, (36, 31, 36, 31), (VIOLA, CELLO), 1)
    for i, key in enumerate((36, 31, 36, 31, 36, 31)):
        note('ContrabassTrem', 223.72 + i*5.4, key, 5.62, 80, -4, 'rise')

    # Stretto closes from a bar to a beat between entrances. Sustain
    # the last C at each desk as the next one starts to break free.
    for i, spacing in enumerate((3, 2, 1)):
        at = start + 256 + i*16
        _stretto(note, at, rising if i != 1 else rising[::-1], spacing, 1)
        if i == 1:
            _counter(note, VIOLIN, at + 8, 60, -3)
        else:
            _counter(note, CELLO, at + (11 if i == 0 else 9), 48, -3)
            _pedal(note, at + 8, (36, 31), -5, True)
        note('ViolaEnsTrem', at + 14, 60, 3.7, 71, -6, 'rise')
    # Catch the violin's last turn on a quiet bowed C. In the next
    # breath carry the dominant across the change of running desks.
    note('CelloEnsSusVib', 285.32, 48, 3.42, 61, -3, 'swell')
    note('ViolinEnsTrem', 300.78, 55, 3.86, 67, -5, 'rise')
    _sequence(note, start + 304, (36, 31), (VIOLA, CELLO), 0)
    _pedal(note, start + 304, (36, 31), -4, True)
    for i, (desk, key) in enumerate(((VIOLIN, 60), (VIOLA, 55), (CELLO, 48), (BASS, 36))):
        at = start + 312 + i*.5
        _subject(note, desk, at, key, -1, answer=i == 1, count=5)
        _bow(note, desk, at + 2.52, key, 5.31 - i*.5, -2)
