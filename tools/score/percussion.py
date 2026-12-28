"""Recorded VSCO percussion for the first four scores. Bar indices start at zero."""

import random
from collections import Counter
from functools import cache

import numpy as np

from ensemble import RATE, recording

LOW = "Timpani and drum"
SNARE = "Field snare"
METAL = "Cymbals and gong"


def _recording(path, semitones):
    audio = recording(path, semitones * 100)[:8 * RATE]
    peak = abs(audio).max()
    # Leave a few milliseconds of air ahead of the stick. Match the loudest
    # 40 ms of each take, with some weight on peaks to protect sharp attacks.
    onset = np.argmax(abs(audio).max(axis=1) > .035 * peak)
    audio = audio[max(0, onset - 140):]
    window = RATE // 25
    blocks = audio[:len(audio) // window * window].reshape(-1, window, 2)
    loudest = np.sqrt((blocks ** 2).mean(axis=(1, 2))).max()
    return audio / (3.6 * loudest + .38 * peak)


class _Battery:
    def __init__(self, library, frames, tempo):
        self.folder = library / "Percussion"
        self.frames = frames
        self.beat = 60 / tempo
        self.rng = random.Random(tempo)
        self.takes = Counter()
        self.buses = {}
        self.read = cache(_recording)

    def alternate(self, name):
        self.takes[name] += 1
        return 2 - self.takes[name] % 2

    def play(self, bus, at, name, gain, pan, seconds, pitch=0, roll=False):
        """Place a take at a beat offset. Rolls use changing sections of live recordings."""
        if bus not in self.buses:
            self.buses[bus] = np.zeros((self.frames, 2), np.float32)
        audio = self.read(self.folder / (name + ".wav"), pitch)
        if roll:
            audio = audio[round(self.rng.uniform(.32, 1.5) * RATE):]
        start = max(0, round((at * self.beat + self.rng.uniform(-.005, .005)) * RATE))
        n = min(len(audio), round(seconds * RATE), self.frames - start)
        if n < 3:
            return
        take = audio[:n].copy()
        if roll:
            take *= np.linspace(.06, 1, n, dtype=np.float32)[:, None] ** 1.4
        attack = min(n // 3, round(RATE * (.025 if roll else .001)))
        release = min(n // 3, round(RATE * (.08 if roll else .45 * seconds)))
        take[:attack] *= np.linspace(0, 1, attack)[:, None]
        take[-release:] *= np.linspace(1, 0, release)[:, None]
        pan += self.rng.uniform(-.035, .035)
        take *= gain * self.rng.uniform(.94, 1.06) * np.sqrt([1 - pan, 1 + pan])
        self.buses[bus][start:start + n] += take

    def timp(self, at, note, gain, seconds=.9, roll=False):
        # Recorded centers in MIDI semitones, estimated from the low partials.
        centers = (42, 46.7, 49.3, 52.1)
        drum = min(range(1, 5), key=lambda i: abs(centers[i - 1] - note))
        if roll:
            layer = 3 if gain < .5 else 5
            name = f"Timpani/Rolls/Timpani{drum}_Roll_v{layer}_rr1_Sum"
        else:
            layer = 1 if gain < .38 else 3 if gain < .73 or drum == 1 else 4
            take = self.alternate((drum, layer))
            name = f"Timpani/Timpani{drum}_Hit_v{layer}_rr{take}_Sum"
        self.play(LOW, at, name, gain, -.23 + .09 * drum, seconds, note - centers[drum - 1], roll)

    def drum(self, at, gain, seconds=1.2, pan=0):
        layer = max(1, min(7, round(gain * 7.5)))
        take = self.alternate(("bass", layer))
        self.play(LOW, at, f"BDrumNewhit_v{layer}_rr{take}_Sum", gain, pan, seconds)

    def snare(self, at, gain, flam=False, seconds=.59):
        if flam:
            self.snare(at - .028 / self.beat, .31 * gain, seconds=seconds)
        layer = 1 + 2 * min(4, int(gain * 6))
        take = self.alternate(("snare", layer))
        self.play(SNARE, at, f"Snare2-HitSN_v{layer}_rr{take}_Sum", gain, -.17, seconds)

    def roll(self, end, beats, gain):
        layer = 1 if gain < .32 else 3 if gain < .52 else 5
        self.play(SNARE, end - beats, f"Snare2-rollSN_v{layer}_rr1_Sum",
                  gain, -.2, beats * self.beat + .045, roll=True)

    def crash(self, at, gain):
        layer = "mp" if gain < .4 else "mf" if gain < .63 else "ff"
        take = self.alternate(layer)
        self.play(METAL, at, f"cymbal-crash1_{layer}_rr{take}", gain, .24, 3.2)


def _abbey(p):
    # The bell and voices have the first eight and last four bars to themselves.
    roots = (50, 50, 51, 46, 43, 50, 51, 45, 50, 46, 43, 45, 51, 50, 46, 45,
             43, 51, 46, 45, 50, 51, 45, 45, 50, 46, 51, 45)
    for bar, note in enumerate(roots, 8):
        t = 4 * bar
        gain = .45 if bar < 16 else .63 if bar < 24 else .8 if bar < 32 else .58
        p.timp(t, note, gain, 1.63)
        if bar in (8, 24, 32):
            p.crash(t, .47 if bar == 24 else .31)
            p.play(METAL, t, "gongHit_p", .28, -.19, 5.5)
        if 16 <= bar < 32:
            p.drum(t + .01, gain, 1.73)
            p.timp(t + 1.5, note - 5 if note >= 47 else note + 7, .4 * gain, .61)
            p.timp(t + 2.5, note, .6 * gain, .76)
            if bar % 4 == 3:
                p.timp(t + 3, note, .52 * gain, p.beat, roll=True)


def _procession(p):
    roots = (47, 48, 47, 50, 43, 48, 42, 47)
    for bar in range(59):
        t = bar * 4
        note = roots[bar % 8] if bar < 56 else 48 if bar == 56 else 47
        if bar < 16 or bar >= 32:
            # The iron stroke keeps counting in fives across the four-beat bars.
            for j in range(4):
                pan = -.29 if j % 2 == 0 else .29
                p.drum(t + j, (.31, .19, .25, .18)[j], .36, pan)
                if (t + j) % 5 == 0:
                    layer = 1 if (t + j) % 10 else 2
                    p.play(METAL, t + j, f"Anvil_Hit1_v{layer}_Sum",
                           .17 if layer == 2 else .13, -.29, 1.01, pitch=-3)
        if bar < 4:
            continue
        if bar >= 56:
            p.timp(t, note, .91, 1.8)
            p.crash(t, .58 if bar < 58 else .8)
        elif bar < 8 or 32 <= bar < 40:
            for j in range(4):
                if j == 3 and bar % 8 == 7:
                    p.roll(t + 4, 1, .51)
                    break
                p.snare(t + j, (.48, .32, .39, .33)[j], flam=j == 0 and bar % 2 == 0)
                p.snare(t + j + .5, .16 if j == 3 else .12)
                if j == 3:
                    p.snare(t + j + .25, .1)
        else:
            half = 24 <= bar < 32
            p.drum(t, .87 if bar % 4 == 0 else .65)
            p.timp(t + (1.5 if bar % 2 else 1), note, .46, .58)
            p.timp(t + (2 if bar % 2 else 2.25), note, .63, .95)
            p.snare(t + (2 if half else 1), .62, flam=bar % 4 == 0)
            if bar % 8 == 7:
                p.roll(t + 4, 1, .46)
            elif not half:
                p.snare(t + 3, .67)
            if bar % 4 == 0:
                p.crash(t, .53 if bar % 8 == 0 else .33)


def _scorch(p):
    roots = (45, 45, 46, 45, 51, 46, 48, 43)
    for bar in range(4, 87):
        t = bar * 4
        note = roots[bar % 8]
        if bar >= 84:
            p.drum(t, 1, 1.4)
            p.timp(t + .018, 45, .85, 1.32)
            p.crash(t, .75)
            continue
        if bar == 83:
            # Break before the last three strikes.
            p.drum(t, .94, .6)
            p.snare(t + 1, .72, flam=True, seconds=.34)
            continue
        exposed = bar < 8 or 40 <= bar < 56
        sprint = 24 <= bar < 40 or 64 <= bar < 80
        p.drum(t, .56 if exposed else .99 if bar % 4 == 0 else .78, .88)
        if sprint:
            # The drums trade off in short groups, leaving room for the fast strings.
            p.timp(t + .5, note, .5, .42)
            p.drum(t + 2, .73, .61)
            p.timp(t + 2.5, note, .52, .46)
            if bar % 2:
                p.drum(t + 1.75, .39, .29)
                p.drum(t + 3.5, .47, .33)
            if bar % 4:
                take = p.alternate("stick")
                p.play(METAL, t + 2, f"susCymb1-hitstick_mp_rr{take}", .22, .32, 1.04)
        elif exposed:
            p.timp(t + (1.75 if bar >= 48 else 1.5), note, .41, .64)
            if bar % 2:
                p.drum(t + 3.5, .35, .39)
        else:
            p.timp(t + (1.25 if bar % 2 else .75), 45, .51, .53)
            p.drum(t + 2, .71, .7)
            p.timp(t + (3.25 if bar % 2 else 2.75), note, .48, .52)
        p.snare(t + (2 if exposed else 1), .58 if exposed else .7, flam=bar % 4 == 0)
        if bar % 8 == 7:
            p.roll(t + 4, 1.1, .42 if exposed else .57)
        elif not exposed:
            if bar % 2:
                p.snare(t + 2.75, .15)
            p.snare(t + 3, .79)
        if bar % 4 == 0:
            p.crash(t, .35 if exposed else .71 if bar % 8 == 0 else .46)
        if bar % 4 == 3 and not sprint and bar >= 8 and not 40 <= bar < 48:
            p.play(METAL, t + 3.5, "BrakeDrum1_Hammer_v2_Sum", .37, .38, .94)
    p.play(METAL, 86 * 4 + 2, "Anvil_Hit1_v3_Sum", .59, .28, 1.62)


def _vigil(p):
    roots = (52, 48, 43, 47, 52, 45, 48, 47, 52, 50, 48, 43, 45, 52, 47, 47)
    for bar in (*range(16, 32), *range(40, 48)):
        t = bar * 3
        note = roots[bar % 16]
        gain = .22 if bar < 24 else .27 if bar < 32 else .34
        p.timp(t, note, gain, 1.42)
        p.drum(t + 2, .36 * gain, .41, .14)
        if bar % 4 == 3:
            p.timp(t + 2.5, note, gain * .48, .31)


def perform(number, library, frames):
    """Return the occupied 48 kHz stereo buses, each peaked at 0.82 before mixing."""
    arrangements = {1: (70, _abbey), 2: (112, _procession), 3: (168, _scorch), 4: (82, _vigil)}
    tempo, arrange = arrangements[number]
    player = _Battery(library, frames, tempo)
    arrange(player)
    for audio in player.buses.values():
        peak = abs(audio).max()
        if peak:
            audio *= .82 / peak
    return player.buses
