"""Render the Stellar Siege orchestra offline. Run from the workspace root."""
import argparse
from contextlib import contextmanager
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import wave

import numpy as np

from album import SCORES
import ensemble
from percussion import Battery
from check import check, measure
from mix import balance


CREDIT = ('VSCO 2 Community Edition by Versilian Studios / Sam Gossner and Ivy Audio / Simon Dalzell. '
          'https://versilian-studios.com/vsco-community/')


@contextmanager
def recordings(source):
    if source.is_dir():
        yield source
        return
    # Extract only ordinary recordings and maps to a fresh directory. The
    # source archive and any installed sample library stay untouched.
    with tempfile.TemporaryDirectory(prefix='vsco-') as tmp:
        library = Path(tmp)
        with tarfile.open(source, 'r|gz', bufsize=1024**2) as archive:
            for item in archive:
                path = Path(item.name)
                if (not item.isfile() or path.suffix.lower() not in ('.wav', '.sfz')
                        or '..' in path.parts or path.parts[0] != 'VSCO-2-CE-1.1.0'
                        or path.parts[1] == 'Miscellania Raw'):
                    continue
                target = library.joinpath(*path.parts[1:])
                target.parent.mkdir(parents=True, exist_ok=True)
                with archive.extractfile(item) as src, target.open('wb') as dest:
                    shutil.copyfileobj(src, dest)
        yield library


def write_wave(path, x):
    if not np.isfinite(x).all() or abs(x).max() >= 1:
        raise ValueError(f'Invalid samples or clipping in {path}')
    # Pack signed 24-bit PCM directly, rounding once after shared dynamics.
    scaled = np.rint(np.clip(x, -1, 1 - 2**-23) * 2**23).astype('<i4')
    pcm = scaled.view('u1').reshape(-1, 4)[:, :3].tobytes()
    with wave.open(str(path), 'wb') as f:
        f.setparams((2, 3, ensemble.RATE, len(x), 'NONE', 'not compressed'))
        f.writeframes(pcm)
    with wave.open(str(path), 'rb') as f:
        if f.readframes(len(x)) != pcm:
            raise IOError(f'PCM verification failed for {path}')


def master(number, parts, work, stems):
    tracks = balance(SCORES[number], parts)
    mix = sum(tracks.values())
    dest = work / 'master.wav'
    write_wave(dest, mix)
    integrated, peak, _ = measure(dest)
    gain_db = -17 - integrated
    if peak + gain_db > -1.5:
        raise ValueError(f'Insufficient headroom for track {number}. Check faders.')
    gain = 10 ** (gain_db / 20)
    write_wave(dest, mix * gain)
    if stems:
        folder = work / 'stems'
        folder.mkdir(exist_ok=True)
        for index, (name, part) in enumerate(tracks.items(), 1):
            write_wave(folder / f'{index:02} {name}.wav', part * gain)
    return dest


def encode(number, source, output):
    track = SCORES[number]
    name = track.filename(number)
    tags = ['-metadata', 'artist=Stellar Siege', '-metadata', 'album=No Sun Tomorrow',
            '-metadata', f'track={number}', '-metadata', f'title={track.title}',
            '-metadata', f'comment={CREDIT}']
    path = output / (name + '.ogg')
    # Check a complete, tagged encode before replacing a playable asset.
    with tempfile.TemporaryDirectory(dir=output) as tmp:
        candidate = Path(tmp) / path.name
        subprocess.run([
            'ffmpeg', '-nostdin', '-v', 'error', '-i', source, *tags,
            '-c:a', 'libvorbis', '-q:a', '6', candidate,
        ], check=True)
        check(candidate, number, track.title, track.seconds)
        candidate.replace(path)
    return name, tags


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('number', type=int, nargs='?', choices=SCORES)
    parser.add_argument('--library', type=Path, help='Extracted VSCO folder or 1.1.0 archive',
                        default=Path.home() / 'Music' / 'VSCO-2-CE-1.1.0.tar.gz')
    parser.add_argument('--output', type=Path, default=Path('client/music'))
    parser.add_argument('--work', type=Path, default=Path('.scratch/orchestra'))
    parser.add_argument('--stems', action='store_true', help='Print aligned stereo WAV parts')
    parser.add_argument('--title-master', type=Path, help='Stereo master from the separate title session')
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    numbers = [args.number] if args.number else list(SCORES)
    if args.title_master and 5 in numbers:
        encode(5, args.title_master, args.output)
        numbers.remove(5)
    if not numbers:
        return
    with recordings(args.library) as library:
        for number in numbers:
            track = SCORES[number]
            work = args.work / str(number)
            work.mkdir(exist_ok=True, parents=True)
            frames = round(ensemble.RATE * track.seconds)
            print('Performing', track.title, flush=True)
            drums = Battery(library, frames, track.bpm)
            parts = ensemble.perform(number, lambda note: track.arrange(note, drums),
                                     library, frames, track.bpm, work / 'notes.csv')
            parts.update(drums.parts(track))
            encode(number, master(number, parts, work, args.stems), args.output)


if __name__ == '__main__':
    main()
