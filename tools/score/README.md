# No Sun Tomorrow

Stellar Siege embeds [ten stereo Vorbis recordings](../../client/music/) with a total playing time of 22 minutes and 40 seconds. The original score uses recorded instruments from [VSCO 2 Community Edition](https://versilian-studios.com/vsco-community/) by Versilian Studios / Sam Gossner and Ivy Audio / Simon Dalzell. Players only need the game executable.

The [album list](album.py) sets the running order, tempo in quarter notes per minute, number of beats and mix settings. Each title links to its arrangement. Lengths include four seconds for the last notes to decay.

| Track | Meter | Tempo | Length | Arrangement |
| --- | --- | ---: | ---: | --- |
| 01 [Cold Abbey](abbey.py) | 4/4 | 72 | 2:17 | An organ, bassoon and flute trade a slow chant over a repeating bass in C-sharp minor. |
| 02 [Iron Procession](procession.py) | 5/4 | 82 | 2:16 | Muted trumpet and low horn overlap as they pass a five-note salute between them. The drums fall silent for two bars. A snare roll brings the march back, and the bass and trombone stamp out the final salute. |
| 03 [Scorched Earth](scorch.py) | 4/4 | 156 | 2:19 | A pair of low string attacks opens the chase. The horns stretch out over the running bass before the riff and the Oath return together. |
| 04 [Blackwater Vigil](vigil.py) | 3/4 | 64 | 2:19 | Harp, oboe and cello share a waltz in B minor. Each player leaves a note out of the final phrase. |
| 05 [No Sun Tomorrow](tomorrow.py) | 4/4 | 148 | 2:14 | Four string sections chase a winding subject through a C minor fugue. At the climax, a single beat separates the entries. |
| 06 [The Hollow City](city.py) | 4/4 | 101 | 2:17 | A bowed viola melody starts off the beat above a 3+3+2 pizzicato bass. The upper strings repeat the accents an eighth note later. The tune drops into the cellos for eight bars. |
| 07 [The Last Convoy](convoy.py) | 7/8 and 4/4 | 124 | 2:15 | A horn leaps up a minor sixth and falls in thirds. Each phrase lands on a note shared with the next chord as the wheels roll on. |
| 08 [Red Wake](wake.py) | 6/8 | 156 | 2:13 | The trombone carries a rowing chant over pitched drums. The tuba moves from sustained bass notes to doubling the chant an octave below. |
| 09 [Ashfall](ashfall.py) | 6/8 | 66 | 2:15 | The clarinet catches twice on the same note. The piano reaches a semitone higher, then takes the melody. |
| 10 [Names in Stone](names.py) | 4/4 | 66 | 2:15 | A solo violin and muted horn share a lament in A minor. The violin rises an octave and draws the whole string section into the last verse. |

## Render the orchestra

Run these commands from the workspace root. The offline tools use Python 3 with NumPy, FFmpeg with libsoxr and libvorbis, and FFprobe. The default library is `~/Music/VSCO-2-CE-1.1.0.tar.gz`. To use an extracted copy, pass `--library` with the path to the directory containing the SFZ maps.

```sh
# Preview Scorched Earth and print its instrument groups for mixing.
bash tools/score/render.sh 3 --output .scratch/preview --stems

# Replace one game recording by track number.
bash tools/score/render.sh 10

# Rebuild all ten recordings.
bash tools/score/render.sh
```

The [renderer](render.py) puts a 24-bit WAV master and a CSV of pitched notes, takes and timing in `.scratch/orchestra/<number>/`. With `--stems`, import the stereo files together at time zero in a 48 kHz session. Leave faders at unity and include the concert hall return to reproduce the master.

[The sampler](ensemble.py) reads key ranges, dynamic layers and alternate takes from the instrument maps. [Percussion](percussion.py) uses the original WAV takes for timpani, bass drum and field snare. [Mixing](mix.py) places each group in a shared hall and applies the same gain envelope to both channels. The loudness target is −17 LUFS per track.

The title track renders from [its own arrangement](tomorrow.py) by default. To use a separate Ardour master, run `bash tools/score/render.sh 5 --title-master FILE`. Export all 80 bars at 148 BPM plus four seconds of decay in 48 kHz stereo.

For comparison, `bash tools/score/render.sh --synth` renders the five historical [synthesized sketches](score.cpp) to `.scratch/game-feel/soundtrack/` with a C++17 compiler. The game recordings stay in place.

## Verify playback

```sh
python3 tools/score/check.py
cargo test --locked --release -p stellar-siege -- audio::music hud::preferences
```

The first check verifies the file list, metadata, sample rate, duration, headroom, loudness and release tail. The game tests cover the [audio worker](../../client/src/audio/music.rs), automatic track changes, looping, fades, alert ducking and saved settings. Rebuild the client after changing the Ogg files.
