"""Recorded VSCO percussion for the Stellar Siege orchestra."""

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


class Battery:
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

    def parts(self, track):
        peaks = {LOW: track.drums, SNARE: track.snare, METAL: track.metal}
        for name, x in self.buses.items():
            peak = np.abs(x).max()
            if peak:
                x *= peaks[name] / peak
        return self.buses
