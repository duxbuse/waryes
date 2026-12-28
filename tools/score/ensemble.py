"""Play a score with the key, dynamic and alternate take maps in VSCO 2 CE 1.1.0."""

import csv
import random
import re
import subprocess
from collections import Counter
from functools import lru_cache

import numpy as np

RATE = 48000
# Section bus, stereo seating and level trim. Variations in recorded mic gain
# are handled per take, so a change of velocity chooses tone independently of level.
SEATS = {
    'Contrabass': ('Double basses', .07, 1.2),
    'Cello': ('Cellos', .22, .8),
    'Viola': ('Violas', -.12, 0),
    'Violin': ('Violins', -.37, -.7),
    'SViolin': ('Lead violin', -.19, -.9),
    'Flute': ('Flutes', -.29, -2),
    'Oboe': ('Oboe', .11, -2.1),
    'Clarinet': ('Clarinets', -.12, -1),
    'Bassoon': ('Bassoons', .31, .4),
    'FHorn': ('French horns', -.29, .2),
    'Trumpet': ('Trumpets', -.13, -1),
    'Trombone': ('Low brass', .24, 0),
    'Tuba': ('Low brass', .14, .9),
    'Organ': ('Pipe organ', 0, 0),
    'Harp': ('Harp', -.28, 1.8),
    'Upright': ('Upright piano', .14, 1.4),
    'Glockenspiel': ('Bells', -.21, -5),
    'Tubular': ('Bells', .26, -1.5),
}
# Start, interior peak and end gains, then the natural release time in seconds.
SHAPES = {
    'normal': (.82, 1., .76, .31),
    'swell': (.48, 1., .65, .48),
    'accent': (1.07, .9, .63, .11),
    'rise': (.24, .67, 1.06, .19),
    'pluck': (1., 1., .94, .58),
}


@lru_cache(None)
def regions(library, patch):
    # VSCO uses a single default_path and explicit numeric ranges per region.
    text = (library / (patch + '.sfz')).read_text()
    folder = library / re.search(r'default_path=(.+)', text)[1].strip().replace('\\', '/')
    result = []
    for region in text.split('<region>')[1:]:
        fields = dict(re.findall(r'^(\w+)=(.+)$', region.split('<group>')[0], re.M))
        recording = folder / fields['sample'].strip()
        result.append((int(fields['lokey']), int(fields['hikey']),
                       int(fields['lovel']), int(fields['hivel']), recording,
                       int(fields['pitch_keycenter']), int(fields.get('tune', 0))))
    return result


def recording(path, cents):
    # All WAV recordings in this edition are stereo 44.1 kHz. Transpose and
    # convert to the game rate once per pitch, keeping the recorded stereo image.
    hz = round(44100 * 2 ** (cents / 1200))
    command = [
        'ffmpeg', '-nostdin', '-v', 'error', '-filter_threads', '1', '-threads', '1',
        '-i', path, '-t', '9',
        '-af', f'asetrate={hz},aresample=48000:resampler=soxr:precision=24',
        '-f', 'f32le', '-',
    ]
    for _ in range(2):
        raw = subprocess.check_output(command)
        x = np.frombuffer(raw, '<f4').reshape(-1, 2)
        if np.isfinite(x).all() and 1e-5 < np.abs(x).max() < 2:
            return x
    raise ValueError(f'Invalid recording: {path}')


@lru_cache(160)
def take(path, cents):
    x = recording(path, cents)
    window = RATE // 200
    blocks = x[:min(len(x) // window, 300) * window].reshape(-1, window * 2)
    levels = np.sqrt(np.mean(blocks ** 2, axis=1))
    loud = np.median(np.sort(levels)[-11:])
    if not loud > 1e-5:
        raise ValueError(f'Silent recording: {path}')
    # Align the audible front of slow bows and brass with fast mallets. Keep
    # the preceding bow noise or breath instead of gating it out.
    onset = int(np.argmax(levels > .22 * loud)) * window
    start = max(0, onset - 11 * window)
    return x[start:], onset - start, loud


def perform(number, arrange, library, frames, bpm, journal):
    parts = {}
    order = Counter()
    rng = random.Random(2600 + number)
    unit = RATE * 60 / bpm

    def note(patch, beat, key, duration, velocity, db, shape='normal'):
        bus, pan, trim = next(place for name, place in SEATS.items() if patch.startswith(name))
        options = [(file, center, tune) for lo, hi, quiet, loud, file, center, tune
                   in regions(library, patch)
                   if lo <= key <= hi and quiet <= velocity <= loud]
        if not options:
            raise ValueError(f'No sample for {patch}, key {key}, velocity {velocity}, beat {beat}')
        family = options[0][0]
        path, center, tune = options[order[family] % len(options)]
        order[family] += 1
        # The first forte D bass take bends through most of a sixteenth.
        if path.name == 'BKCtbss_Spic_D1_v3_rr1.wav':
            path = path.with_name('BKCtbss_Spic_D1_v1_rr1.wav')
        x, lead, level = take(path, (key - center) * 100 + tune)
        start = max(0, round(unit * beat + rng.uniform(-.005, .005) * RATE) - lead)
        sustain = unit * duration * rng.uniform(.974, 1.021)
        attack, middle, end, release = SHAPES[shape]
        tail = round(release * RATE)
        count = min(len(x), frames - start, int(sustain + lead + tail))
        if count < 480 or sustain <= 0:
            raise ValueError(f'Invalid note at beat {beat} in {patch}')
        phase = np.arange(count, dtype='f') - lead
        gain = np.interp(phase, [0, .46 * sustain, sustain], [attack, middle, end]).astype('f')
        decay = np.clip((sustain + tail - phase) / tail, 0, 1)
        gain *= decay ** 2 * (3 - 2 * decay)
        gain[:100] *= np.linspace(0, 1, 100)
        gain[-480:] *= np.linspace(1, 0, 480)
        gain *= .055 * 10 ** ((db + trim + rng.uniform(-.6, .6)) / 20) / level
        left, right = x[:count].T
        mid = (left + right) * .5
        side = (left - right) * (.16 if patch.startswith('Contrabass') else .41)
        if bus not in parts:
            parts[bus] = np.zeros((frames, 2), dtype='f')
        audio = parts[bus][start:start+count]
        audio[:, 0] += gain * (mid * (1 - pan) ** .5 + side)
        audio[:, 1] += gain * (mid * (1 + pan) ** .5 - side)
        log.writerow([beat, patch, key, velocity, duration, db, shape, start, path.relative_to(library)])

    with journal.open('w', newline='') as dest:
        log = csv.writer(dest)
        log.writerow('beat instrument key velocity beats db shape frame recording'.split())
        arrange(note)
    take.cache_clear()
    print(f'{sum(order.values())} notes across {len(parts)} instrument groups', flush=True)
    return parts
