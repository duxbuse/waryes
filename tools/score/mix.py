"""Shared seating, hall reflections and stereo dynamics for the VSCO sessions."""
import subprocess

import numpy as np

from ensemble import RATE

# EQ in Hz, send to room. Filter rumble from the higher desks to keep the
# low drums and the short bass articulations distinct during a firefight.
DESKS = {
    'Double basses': (32, 9000, .23),
    'Cellos': (63, 13400, .55),
    'Violas': (96, 13200, .57),
    'Violins': (128, 13200, .66),
    'Lead violin': (147, 12900, .68),
    'Bassoons': (55, 12800, .64),
    'Clarinets': (111, 13900, .60),
    'Oboe': (156, 13100, .63),
    'Flutes': (195, 14300, .67),
    'French horns': (64, 12900, .68),
    'Trumpets': (138, 12600, .71),
    'Low brass': (42, 11800, .62),
    'Pipe organ': (82, 12400, .61),
    'Harp': (56, 14600, .43),
    'Upright piano': (39, 15200, .42),
    'Bells': (158, 12900, .65),
    'Timpani and drum': (32, 10700, .43),
    'Field snare': (149, 14000, .61),
    'Cymbals and gong': (94, 15300, .48),
}

# Room return and linear faders for each cue. Relative dynamics within each
# desk come from the score. The percussion stems share a peak reference.
FADERS = {
    1: (.56, {'Timpani and drum': .70, 'Cymbals and gong': .26, 'Bells': .84,
              'Pipe organ': .81, 'Double basses': 1.03, 'Violins': 1.13, 'Cellos': 1.14}),
    2: (.48, {'Timpani and drum': .52, 'Cymbals and gong': .38, 'Field snare': .41,
              'Double basses': 1.27, 'Cellos': 1.29, 'Violins': 1.21}),
    3: (.43, {'Timpani and drum': .54, 'Cymbals and gong': .37, 'Field snare': .35,
              'Double basses': 1.38, 'Cellos': 1.44, 'Violas': 1.26, 'Violins': 1.32}),
    4: (.55, {'Timpani and drum': .35, 'Harp': .84, 'Upright piano': .93,
              'Double basses': 1.34, 'Cellos': 1.05, 'Bells': .92, 'Clarinets': .88}),
}


def filter_audio(x, low, high, extra=''):
    eq = f'highpass=f={low},lowpass=f={high},equalizer=f=273:t=o:w=1.5:g=-1.6{extra}'
    pcm = subprocess.check_output([
        'ffmpeg', '-nostdin', '-v', 'error', '-filter_threads', '1', '-threads', '1',
        '-f', 'f32le', '-ar', str(RATE),
        '-ac', '2', '-i', '-', '-af', eq, '-f', 'f32le', '-',
    ], input=x.astype('<f4', copy=False).tobytes())
    return np.frombuffer(pcm, '<f4').reshape(-1, 2).copy()


def hall(source):
    # Same room as the title. Offset wall reflections in the left and right
    # channels. High frequencies fade sooner than the diffuse lower tail.
    rng = np.random.default_rng(2661)
    t = np.arange(112000) / RATE
    impulse = np.zeros((len(t), 2), dtype='f')
    for channel in range(2):
        for delay, gain in [(14, .32), (19, -.29), (25, .23), (34, -.27),
                            (43, -.18), (55, .17), (79, .13)]:
            impulse[round((delay + rng.uniform(-2, 2)) * 48), channel] = gain
        for decay, alpha, level in [(2.81, .13, .018), (4.26, .3, .009), (6.55, .86, .004)]:
            taps = np.geomspace(1, .0001, int(9 / alpha)) * alpha
            tail = np.convolve(rng.standard_normal(len(t)), taps)[:len(t)]
            impulse[:, channel] += level * tail * np.exp(-decay * t) * np.clip((t - .023) * 29, 0, 1)
    block = 131072
    spectrum = np.fft.rfft(impulse, 2 * block, axis=0)
    room = np.zeros_like(source)
    for i in range(0, len(source), block):
        dry = np.fft.rfft(source[i:i+block], 2 * block, axis=0)
        wet = np.fft.irfft(spectrum * dry, axis=0)
        room[i:i+len(wet)] += wet[:len(source)-i]
    return filter_audio(room, 130, 8200)


def dynamics(audio, size, ceiling, ratio, release, peak=False):
    # One gain curve for both channels. The next block provides lookahead.
    blocks = np.pad(audio, ((0, -len(audio) % size), (0, 0))).reshape(-1, size * 2)
    levels = np.abs(blocks).max(axis=1) if peak else np.sqrt((blocks ** 2).mean(axis=1))
    levels[:-1] = np.maximum(levels[:-1], levels[1:])
    fall = np.exp(-size / (RATE * release))
    for i in range(1, len(levels)):
        levels[i] = max(levels[i], levels[i - 1] * fall)
    trim = np.maximum(1, levels / ceiling) ** (1 / ratio - 1)
    return np.interp(np.arange(len(audio)) / size, np.arange(len(trim)), trim).astype('f')


def balance(number, parts):
    room, faders = FADERS[number]
    send = np.zeros_like(next(iter(parts.values())))
    tracks = {}
    for name, (low, high, reverb) in DESKS.items():
        if name not in parts:
            continue
        x = parts[name] * faders.get(name, 1.)
        eq = ''
        if name in ('Timpani and drum', 'Field snare', 'Cymbals and gong'):
            x = np.tanh(2 * x) / 2
        if name in ('Cellos', 'Violas', 'Violins', 'Lead violin', 'Trumpets', 'Oboe'):
            eq = ',equalizer=f=2910:t=o:w=1.3:g=-1.6'
        tracks[name] = filter_audio(x, low, high, eq)
        send += tracks[name] * reverb
    if parts.keys() != tracks.keys():
        raise ValueError(f'Unmixed section: {parts.keys() - tracks.keys()}')
    tracks['Concert hall'] = hall(send) * room
    total = sum(tracks.values())
    gain = dynamics(total, 960, .071, 1.65, .39)
    gain *= dynamics(total, 120, .285, 4, .075, peak=True)
    gain[:480] *= np.linspace(0, 1, 480)
    gain[-3*RATE:] *= np.linspace(1, 0, 3*RATE) ** 2
    for part in tracks.values():
        part *= gain[:, None]
    return tracks
