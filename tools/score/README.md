# No Sun Tomorrow

The five original pieces in Stellar Siege use recorded instruments from [VSCO 2 Community Edition](https://versilian-studios.com/vsco-community/) by Versilian Studios / Sam Gossner and Ivy Audio / Simon Dalzell. The arrangements keep the original tempos, meters and lengths. Players only need the game executable. It embeds [five stereo Vorbis recordings](../../client/music/).

| Track | Tempo | Length | Arrangement |
| --- | ---: | ---: | --- |
| [Cold Abbey](abbey.py) | 70 BPM | 2:21 | A bell in D opens a hymn for organ, reeds and strings. |
| [Iron Procession](procession.py) | 112 BPM | 2:13 | The anvil strikes every five beats against a four-beat march. The horns pass the call to the trumpet. |
| [Scorched Earth](scorch.py) | 168 BPM | 2:10 | Low piano and trembling strings lead into a fast cello riff. Violas take it up an octave after the half-time break. |
| [Blackwater Vigil](vigil.py) | 82 BPM | 2:16 | The piano and harp trade hands in a waltz. Four bars of woodwinds divide the two string passages. |
| [No Sun Tomorrow](../../client/music/05-no-sun-tomorrow.ogg) | 148 BPM | 2:14 | Low strings share the gallop. Organ and winds carry the chant, with a one-bar break before the final brass entrance. |

## Render the orchestra

Run these commands from the workspace root. The offline tools use Python 3 with NumPy, FFmpeg with libsoxr and libvorbis, and FFprobe. For tracks 1–4 the default library is `~/Music/VSCO-2-CE-1.1.0.tar.gz`. To use an extracted copy, pass `--library` with the path to the directory containing the SFZ maps.

```sh
# Preview one track and print the individual instrument groups for mixing.
bash tools/score/render.sh 4 --output .scratch/preview --stems

# Update the four arrangements and keep the existing title recording.
bash tools/score/render.sh

# Update all five with an exported title master from Ardour.
bash tools/score/render.sh --title-master "/path/to/No Sun Tomorrow - VSCO.wav"
```

The [renderer](render.py) puts working files in `.scratch/orchestra/<number>/`. Each folder contains a 24-bit WAV master and a CSV of the pitched notes, takes and timing. With `--stems`, import the stereo files together at time zero in a 48 kHz session. The hall return is separate. The mix decisions are already in the audio. Leave faders at unity to reproduce the master.

Track 5 comes from a separate Ardour session. Its stereo export must include all 80 bars at 148 BPM plus four seconds for the decay. Use `bash tools/score/render.sh 5 --title-master FILE` to update just that recording. A clean checkout includes the finished recording and does not require the production session to build the game.

[The sampler](ensemble.py) reads key ranges, dynamic layers and alternate takes from the instrument maps. [Percussion](percussion.py) uses the original WAV takes for tuned drums, field snare, gong, cymbals and metal. [Mixing](mix.py) places each group in a shared hall and applies the same gain envelope to both channels. The loudness target is −17 LUFS per track.

For comparison, `bash tools/score/render.sh --synth` renders the original [synthesized sketches](score.cpp) to `.scratch/game-feel/soundtrack/` with a C++17 compiler. The game recordings stay in place.

## Verify playback

```sh
python3 tools/score/check.py
cargo test --locked --release -p stellar-siege -- audio::music hud::preferences
```

The first check measures every encoded track, including sample rate, duration, headroom, loudness and the release tail. The game tests cover the [audio worker](../../client/src/audio/music.rs), automatic track changes, looping, fades, alert ducking and saved settings. Rebuild the client after changing the Ogg files.
