"""Master dry mono VoxCPM takes for the in-game radio and flag outliers for listening."""
import argparse
from pathlib import Path
import json
import math

import numpy as np
from scipy import signal
import soundfile as sf

from assemble import plan, save_recipes

RATE = 48000


def pitch(samples):
    """Estimate the median voiced fundamental for review. Pitch alone cannot infer age."""
    x = signal.resample_poly(samples, 1, 6)
    if len(x) < 384:
        return 0
    frames = np.lib.stride_tricks.sliding_window_view(x, 384)[::128]
    frames = frames - frames.mean(axis=1, keepdims=True)
    energy = np.mean(frames**2, axis=1)
    frames = frames[energy > energy.max() * 0.035]
    if not len(frames):
        return 0
    corr = np.fft.irfft(abs(np.fft.rfft(frames, 1024)) ** 2)[:, :126]
    corr = corr / np.maximum(corr[:, :1], 1e-12)
    peaks = signal.find_peaks
    estimates = []
    for row in corr:
        loc = peaks(row, height=0.45)[0]
        loc = loc[loc >= 21]
        if len(loc):
            close = loc[row[loc] > row[loc].max() * 0.90]
            estimates.append(8000 / close[0])
    return round(float(np.median(estimates)), 1) if estimates else 0


def trim(samples):
    if not np.isfinite(samples).all() or np.max(np.abs(samples)) < 0.001:
        raise ValueError("Missing or corrupt speech")
    # Trim lead-in, shorten internal pauses over 400 ms and preserve quiet consonants.
    frames = np.pad(samples, (0, -len(samples) % 240)).reshape(-1, 240)
    rms = np.sqrt(np.mean(frames ** 2, axis=1))
    voiced = np.flatnonzero(rms > rms.max() * 0.014)
    spans = np.split(voiced, np.flatnonzero(np.diff(voiced) > 80) + 1)
    pieces = []
    for span in spans:
        start = max(0, span[0] * 240 - 1920)
        data = samples[start:span[-1] * 240 + 4560].copy()
        edge = min(300, len(data) // 2)
        data[:edge] *= np.linspace(0, 1, edge)
        data[-edge:] *= np.linspace(1, 0, edge)
        pieces.append(data)
    return np.concatenate(pieces)


def prepare(samples, speed=1.):
    dry = trim(samples)
    # Lower very bright takes a little without stretching normal deliveries.
    up = round(500 / speed)
    channel = signal.resample_poly(dry, up, 1000)
    band = signal.butter(2, [205, 4550], "bandpass", fs=24000, output="sos")
    x = signal.sosfilt(band, channel)
    # Gentle saturation followed by active speech level matching.
    x = np.tanh(x * (1.6 / max(np.percentile(np.abs(x), 99.7), 1e-5)))
    frame_power = np.mean(np.pad(x, (0, -len(x) % 120)).reshape(-1, 120) ** 2, axis=1)
    active = math.sqrt(frame_power[frame_power > frame_power.max() * 0.0025].mean())
    return x * min(0.85 / abs(x).max(), 10 ** (-19 / 20) / active)


def process(source, dest, *, end_ms=None):
    wave, rate = sf.read(source, dtype="float32")
    if rate != RATE or wave.ndim != 1:
        raise ValueError(f"Expected mono 48 kHz: {source}")
    if end_ms is not None:
        if not isinstance(end_ms, int) or end_ms <= 0:
            raise ValueError(f"Invalid edit point for {source}")
        wave = wave[:end_ms * RATE // 1000]
    fundamental = pitch(wave)
    speed = min(1., max(0.9, 175 / max(1., fundamental)))
    audio = prepare(wave, speed)
    dest.parent.mkdir(parents=True, exist_ok=True)
    sf.write(dest, audio, 24000, format="OGG", subtype="VORBIS", compression_level=0.60)
    return dict(seconds=round(len(audio) / 24000, 3), pitch=fundamental,
                speed=round(speed, 3), peak=round(float(abs(audio).max()), 3))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("raw", type=Path)
    p.add_argument("out", type=Path)
    args = p.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    report = args.out / "levels.json"
    levels = json.loads(report.read_text()) if report.exists() else {}
    input_takes = args.raw / "takes.json"
    output_takes = args.out / "takes.json"
    recipes = json.loads(input_takes.read_text()) if input_takes.exists() else {}
    takes = json.loads(output_takes.read_text()) if output_takes.exists() else {}
    for key in plan()[1]:
        source = args.raw / (key + ".wav")
        dest = args.out / (key + ".ogg")
        if not source.exists():
            continue
        if (key in levels and dest.exists() and source.stat().st_mtime <= dest.stat().st_mtime
                and takes.get(key) == recipes[key]):
            continue
        levels[key] = process(source, dest, end_ms=recipes[key].get("endMs"))
        takes[key] = recipes[key]
    save_recipes(output_takes, takes)
    report.write_text(json.dumps(levels, indent=2) + "\n")
    review = [key for key, info in levels.items() if not (65 <= info["pitch"] <= 320
              and 0.32 <= info["seconds"] <= 3.5)]
    (args.out / "review.txt").write_text("".join(key + "\n" for key in review))
    print(f"{len(levels)} mastered, {len(review)} flagged for review")
