"""Check the album as shipped, including its release tails and mix headroom."""
import json
import re
import subprocess
from pathlib import Path

import numpy as np


def measure(path):
    output = subprocess.run([
        'ffmpeg', '-nostdin', '-hide_banner', '-i', path,
        '-af', 'ebur128=peak=true', '-f', 'null', '-',
    ], stderr=subprocess.PIPE, text=True, check=True)
    summary = output.stderr.split('Summary:')[-1]
    return tuple(float(re.search(field + r':\s*(-?\d+\.\d+)', summary)[1])
                 for field in ('I', 'Peak', 'LRA'))


def check(path, track, title, seconds):
    stream, = json.loads(subprocess.check_output([
        'ffprobe', '-v', 'error', '-show_streams', '-of', 'json', path
    ]))['streams']
    assert stream['codec_name'] == 'vorbis' and stream['channels'] == 2
    assert int(stream['sample_rate']) == 48000
    tags = {k.lower(): v for k, v in stream['tags'].items()}
    assert tags['title'] == title and int(tags['track']) == track
    assert 'VSCO 2 Community Edition' in tags.get('comment', ''), path
    pcm = subprocess.check_output([
        'ffmpeg', '-nostdin', '-v', 'error', '-i', path, '-f', 'f32le', '-'
    ])
    x = np.frombuffer(pcm, '<f4').reshape(-1, 2)
    assert abs(len(x) - seconds * 48000) < 8
    assert np.isfinite(x).all() and np.abs(x[-4800:]).max() < .003
    level, peak, span = measure(path)
    assert abs(level + 17) < .3 and peak < -1
    print(f'{title}  {len(x)/48000:.2f} s  {level} LUFS  {peak} dBTP  {span} LU')


if __name__ == '__main__':
    music = Path(__file__).resolve().parents[2] / 'client/music'
    tracks = [('Cold Abbey', 160, 70), ('Iron Procession', 240, 112),
              ('Scorched Earth', 352, 168), ('Blackwater Vigil', 180, 82),
              ('No Sun Tomorrow', 320, 148)]
    for number, (title, beats, bpm) in enumerate(tracks, 1):
        check(music / f"{number:02}-{title.lower().replace(' ', '-')}.ogg",
              number, title, beats * 60 / bpm + 4)
