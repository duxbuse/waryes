"""Scorched Earth. The 88-bar score in score.cpp, orchestrated at 168 BPM."""

ROOTS = (33, 33, 34, 33, 39, 34, 36, 31)
RUN = (0, 0, 12, 0, 6, 0, 1, 0, 0, 0, 7, 0, 3, 0, 1, 0)
RUN_LEVELS = (-3, -6, -1, -5, -3, -7, -2, -5)


def tread(note, bar, t, root):
    """A low, lurching octave figure, heard again under a suspended fifth."""
    exposed = bar >= 40
    note("ContrabassPizz", t, root, 1.46, 78 if exposed else 101, -3, "pluck")
    note("CelloEnsPizz", t + 1.5, root + 12, .49, 76, -4, "pluck")
    if exposed:
        note("ContrabassSusNV", t + 2, root, 1.83, 58, -4, "swell")
        note("ViolaEnsSusVib", t, root + 19, 3.63, 56, -3, "swell")
        if bar >= 44:
            note("ViolinEnsTrem", t, root + 31, 3.78, 54, -12 + bar - 44, "rise")
    else:
        note("BassoonSus", t, root + 12, 1.32, 92, -4, "accent")
        note("CelloEnsTrem", t + .03, root + 12, 3.6, 79, -6, "rise")
        note("UprightPiano", t, root - 12 if root >= 33 else root, 2.3, 116, -2, "pluck")
        note("TubaSus", t + 2, root, 1.83, 76, -3, "swell")
        if bar >= 4:
            # The fixed B-flat stab cuts across the moving bass.
            note("TromboneStac", t + 2, 46, .8, 99, -2, "accent")
            note("CelloEnsSpic", t + 2, 53, .58, 90, -5, "accent")


def displaced(note, bar, t, root):
    """Cross the fast pairs between desks so each player can reset the bow."""
    half = 48 <= bar < 56
    mask = 0x4189 if half else (0x6363 if bar % 2 else 0x4B4B)
    # Cut the band with the drums two beats before the coda.
    stop = 8 if bar == 83 else 16
    if bar == 83:
        note("ContrabassSusNV", t, root, 1.56, 96, -4, "accent")
    elif bar >= 48:
        note("ContrabassSusNV", t, root, 3.7, 96, -4, "swell")
    elif bar % 2 == 0:
        note("UprightPiano", t, 33, 1.2, 114, -3, "pluck")
        note("ViolinEnsTrem", t + .05, root + 31, 6.7, 79, -9, "rise")
    for i in range(stop):
        if not mask & (1 << i):
            continue
        key = {6: 39, 9: root + 1, 14: root + 6}.get(i, 33)
        at = t + i * .25
        if i % 2 and bar < 16:
            # Keep the chug in one register until the first horn entrance.
            note("BassoonStac", at, key + 12, .18, 87, -4, "accent")
        elif i % 2:
            patch = "ViolaEnsPizz" if half else "ViolaEnsSpic"
            note(patch, at, key + 24, .19, 59 if i == 1 else 83, -5, "accent")
        else:
            weight = -2 if i in (0, 14) else -3
            note("CelloEnsSpic", at, key + 12, .44 if i == 14 else .2, 102, weight, "accent")
            if bar < 48:
                note("ContrabassSpic", at, key, .33, 98, weight - 2, "accent")
        if i == 14 or (i == 0 and bar >= 56) or (i == 6 and 16 <= bar < 24):
            note("TromboneStac", at, key + 12, .38, 105, -5, "accent")
    if 16 <= bar < 24:
        # Stretch the coming three-note clarinet call across each two-bar phrase.
        if bar % 2:
            note("FHornSus", t, ROOTS[bar % 8 - 1] + 19, 2.83, 87, -4, "swell")
        else:
            note("FHornSus", t, root + 24, 2.68, 86, -3, "rise")
            note("FHornStac", t + 3, root + 25, .63, 88, -4, "accent")
    if 52 <= bar < 64:
        # The tremolo climbs out of the break and passes into the sprint.
        if bar < 56:
            note("CelloEnsTrem", t, root + 12, 3.6, 60, -10 + bar - 52, "rise")
        elif bar % 2 == 0:
            note("ViolinEnsTrem", t, root + 31, 6.85, 89, -10 + (bar - 56) // 2, "rise")
        else:
            note("FHornSus", t, root + 24, 2.65, 96, -4, "swell")


def sprint(note, bar, t, root):
    """Leap on the third eighth. The returning run moves to a higher register."""
    reprise = bar >= 64
    call = 32 <= bar < 40 or bar >= 72
    patch = "ViolaEnsSpic" if reprise else "CelloEnsSpic"
    octave = 24 if reprise else 12
    for j in range(8):
        at = t + j * .5
        key = root + RUN[(bar % 2) * 8 + j]
        accent = j in (2, 6)
        note(patch, at, key + octave, .46 if accent else .34,
             105 if accent else 88, RUN_LEVELS[j] - int(call), "accent")
        if j in (0, 4):
            note("ContrabassSpic", at, root, .75, 107, -3, "accent")
            if reprise:
                note("CelloEnsSpic", at, root + 12, .42, 92, -3, "accent")
        if accent and not call:
            note("FHornStac", at, key + 24, .42, 89, -5, "accent")
        if reprise and j in (0, 2, 4, 6):
            note("TromboneStac", at, key + 12, .35, 97, -6, "accent")

    if call:
        # Rise a semitone, then let the bowed answer fall back to the fifth.
        lead = "TrumpetSus" if reprise else "ClarinetSus"
        short = "TrumpetStac" if reprise else "ClarinetStac"
        note(lead, t, root + 24, 1.4, 87, 0, "swell")
        note(short, t + 1.5, root + 25, .43, 94, -1, "accent")
        note("ViolaEnsSusVib", t + 2, root + 19, 1.75, 95, -1, "swell")
        if reprise:
            note("ViolinEnsSusVib", t + .02, root + 36, 1.36, 93, -4, "swell")
            note("ViolinEnsSpic", t + 1.5, root + 37, .43, 84, -4, "accent")
            note("ViolinEnsSusVib", t + 2, root + 31, 1.65, 97, -3, "rise")
            if bar >= 76:
                note("FHornSus", t, root + 12, 3.52, 105, -5, "accent")
    elif reprise:
        note("ViolinEnsSusVib", t, root + 31, 2.75, 91, -5, "rise")
    elif bar >= 28:
        note("ViolinEnsTrem", t, root + 31, 3.10, 80, -10 + bar - 28, "rise")


def coda(note, bar, t):
    """Three A strikes. Cut the high voices for the final anvil."""
    note("ContrabassSusNV", t, 33, 2.87, 104, -3, "accent")
    note("CelloEnsSpic", t, 45, .63, 113, -2, "accent")
    note("TromboneSus", t, 45, 2.64, 102, -2, "accent")
    if bar >= 85:
        note("FHornSus", t, 52, 2.42, 101, -4, "accent")
    if bar == 86:
        note("TrumpetSus", t, 57, 1.61, 104, -2, "accent")
        note("ViolinEnsTrem", t, 69, 1.78, 98, -6, "rise")


def arrange(note):
    for bar in range(87):  # Leave bar 88 to the natural tails.
        t = 4 * bar
        root = ROOTS[bar % 8]
        if bar < 8 or 40 <= bar < 48:
            tread(note, bar, t, root)
        elif bar >= 84:
            coda(note, bar, t)
        elif 24 <= bar < 40 or 64 <= bar < 80:
            sprint(note, bar, t, root)
        else:
            displaced(note, bar, t, root)
