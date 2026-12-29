"""The Hollow City. Fifty-six bars of syncopated 4/4 at 101 BPM."""

# From the ground up: plucked bass, three cello strings and a muted high
# pluck. The inner notes keep moving across the changes in the bass.
F_SHARP = (30, 42, 49, 45, 54)
D = (26, 38, 45, 42, 57)
B_MINOR = (35, 47, 54, 50, 59)
C_SHARP = (37, 49, 56, 52, 61)
E = (28, 40, 47, 44, 56)
A = (33, 45, 52, 49, 57)

# Pizzicato rhythm in the bass. The first two dotted quarters leave one
# beat to pull the next bar forward. A second cycle starts an eighth late.
PULSE = ((0, .94, 0), (1.5, .63, -2), (3, .51, -3))
RUN = ((.5, 2), (1, 3), (1.75, 1), (2.25, 2), (2.75, 3), (3.5, 2))
GATES = (F_SHARP, D, B_MINOR, C_SHARP)
STREETS = (D, E, F_SHARP, C_SHARP)
ROOFS = (B_MINOR, D, A, E)

# A single bowed line riding above the short notes. The first A starts
# between plucks and keeps returning there, even when the bass changes.
ARC = ((.75, 57, 1.45), (2.25, 61, .71), (3, 66, 2.37),
       (5.38, 64, .52), (5.93, 62, 1.79), (7.75, 59, 2.46),
       (10.25, 62, .72), (11, 61, 2.42), (13.5, 59, .65), (14.25, 56, 2.36))
RISE = ((.75, 57, 1.45), (2.25, 61, .71), (3, 66, 2.34),
        (5.38, 64, .53), (5.94, 62, 1.76), (7.75, 59, 1.37),
        (9.25, 62, 1.46), (10.75, 66, 1.21), (12, 64, 2.86), (14.96, 61, 1.56))
UNDER = ((0, 54, 2.69), (2.75, 57, 1.12), (4, 56, 2.67),
         (6.75, 59, 1.04), (7.87, 61, 3.28), (11.21, 57, .67),
         (12, 56, 1.64), (13.75, 52, 2.11))
SPIRAL = ((.32, 59, 1.34), (1.75, 62, 1.46), (3.25, 66, 1.32),
          (4.71, 69, 1.48), (6.25, 66, 1.56), (7.92, 64, 2.32),
          (10.38, 61, 1.51), (12, 59, 2.23), (14.25, 56, 1.67))
FADE = ((.75, 57, 1.45), (2.25, 61, .71), (3, 66, 2.37),
        (5.38, 64, .52), (5.93, 62, 1.79), (7.75, 59, 2.39),
        (10.25, 57, 1.67), (12, 54, 3.68))

# Four-bar spans. Strip back the moving inner notes twice, leaving the
# pulse ticking through the whole piece. The final descent gives it up.
SECTIONS = (
    (GATES, ARC, 0), (GATES, RISE, 1), (GATES, ARC, 1), (ROOFS, SPIRAL, 2),
    (STREETS, UNDER, 1), (STREETS, UNDER, 0), (ROOFS, SPIRAL, 1),
    (STREETS, UNDER, 2), (GATES, ARC, 2), (GATES, RISE, 2),
    (ROOFS, SPIRAL, 2), (STREETS, UNDER, 1), (GATES, ARC, 1),
    ((F_SHARP, D, B_MINOR, F_SHARP), FADE, 0),
)


def _plucks(note, t, chord, bar, density):
    root = chord[0]
    for i, (off, span, gain) in enumerate(PULSE):
        if bar == 55 and i:
            break
        note('ContrabassPizz', t + off, root, span if bar < 55 else 3.81,
             86 if not i else 72, gain - 2 if 18 <= bar < 24 else gain, 'pluck')
    if bar == 55:
        return

    for i, (off, place) in enumerate(RUN):
        if not density and i in (1, 4):
            continue
        if bar % 4 == 3 and i == 5:
            off -= .25
        # Keep the lower voice moving as the broad tune crosses bar lines.
        note('CelloEnsPizz', t + off, chord[place], .46 if i in (0, 3, 5) else .29,
             77 if i in (0, 3) else 67, -2 if i in (0, 3) else -5, 'pluck')

    if density:
        # Delay the same 3+3+2 accents on a second string.
        for i, off in enumerate((.5, 2, 3.5)):
            if i == 2 and bar % 4 == 3:
                continue
            note('ViolaEnsPizz', t + off + .012, chord[4], .36, 70,
                 -7 if density == 1 else -4, 'pluck')
    if density == 2:
        for off in (.74, 2.49, 3.74):
            note('CelloEnsPizz', t + off, chord[1], .22, 62, -7, 'pluck')


def _bows(note, t, part, melody):
    # Dip below the plucks for eight bars. On the ascent the line rises
    # through the viola's register and keeps climbing over the same bass.
    lower = part in (4, 5)
    level = (1, 1, 2, 1, 0, 0, 1, 2, 2, 2, 1, 0, 1, 0)[part]
    for off, key, span in melody:
        short = span < .84
        note('CelloEnsSusVib' if lower else 'ViolaEnsSusVib', t + off, key - 12 if lower else key,
             span, 60 if short else 70, level - (2 if short else 0),
             'swell' if span > 2.5 else 'normal')


def arrange(note, drums):
    for section, (harmony, melody, density) in enumerate(SECTIONS):
        start = .13 + 16 * section
        for i, chord in enumerate(harmony):
            _plucks(note, start + 4 * i, chord, 4 * section + i, density)
        _bows(note, start, section, melody)

    # The flute holds common tones through the two changes of register.
    # At the peak a low bow carries the pedal for two bars at a time.
    for at, key, span in ((45.1, 64, 3.08), (48.06, 66, 7.84),
                          (62.18, 64, 2.13), (64.16, 66, 3.86),
                          (72.17, 61, 7.74), (80.14, 66, 3.73),
                          (84.08, 64, 3.87), (88.1, 61, 7.98),
                          (96.11, 66, 7.91), (104.11, 64, 7.92),
                          (120.2, 61, 7.96), (128.2, 66, 7.51),
                          (152.11, 66, 3.84), (156.1, 64, 3.87),
                          (160.09, 66, 7.88), (168.11, 64, 8.12),
                          (184.21, 61, 7.93), (192.13, 66, 7.53)):
        note('FluteSusNV', at, key, span, 46, -7, 'swell')
    for at, key in ((120, 49), (128, 42), (144, 42), (160, 42),
                    (168, 40), (184, 49), (192, 42)):
        note('CelloEnsSusVib', at + .09, key, 7.97, 60, -6, 'swell')
    for at in (136, 152):
        note('CelloEnsSusVib', at + .09, 47, 3.94, 60, -6, 'swell')
        note('CelloEnsSusVib', at + 4.12, 49, 3.95, 60, -6, 'swell')
