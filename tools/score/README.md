# No Sun Tomorrow

Five original instrumental pieces for Stellar Siege. The score, performances and instrument synthesis are in [score.cpp](score.cpp). These are synthesised instruments and wordless vowels. No external recordings or sample libraries are used.

| Track | BPM | Time | Arrangement |
| --- | ---: | ---: | --- |
| Cold Abbey | 70 | 2:21 | Bell in D, low strings and answering choirs |
| Iron Procession | 112 | 2:13 | Alternating footsteps, field drums, brass calls and palm-muted chords |
| Scorched Earth | 168 | 2:10 | Syncopated industrial riffs, double kick and a half-time bass break |
| Blackwater Vigil | 82 | 2:16 | Hammered strings, cello and voices in three |
| No Sun Tomorrow | 148 | 2:14 | Choral calls, galloping riffs and a double-time reprise |

## Tone

The low register combines a centred bass stop under the choir, plucked roots in the march and waltz, and a separate bass guitar under the fast riffs. The octave, twelfth and fourth harmonic carry the line when a speaker cannot reproduce the fundamental. The attack of the kick stays distinct from the sustained bass. The choir favours its lower voices and the cymbals use less high-frequency noise.

A forward and backward low-pass blend narrows the bass while retaining stereo guitars, room reflections and upper voices. That processing runs only during rendering. In the game, the strongest audible shot or warning drives a single reduction in music volume. Faint distant reports leave it unchanged.

## Render

From the workspace root, run `bash tools/score/render.sh` with a C++17 compiler and FFmpeg with libvorbis. Append a track number to rebuild a single piece. The render writes interleaved 48 kHz floating-point masters to `.scratch/game-feel/soundtrack/`, measures integrated loudness and applies a constant gain per track targeting −17 LUFS. The five final stereo Vorbis files live in `client/music/`. Keep those files with the source. A change in encoder version or stream serial can change the file bytes.

The game embeds the compressed files. It needs neither a compiler for the renderer nor FFmpeg at runtime. [The audio worker](../../client/src/audio/music.rs) decodes one packet at a time. The playlist survives round changes, fades when skipping and pauses while the music or master level is zero. Track selection is session-only. The saved music slider uses the key `score` because older versions already used `music` for ambience.

Run `cargo test --locked --release -p stellar-siege -- audio::music hud::preferences` to exercise the player, full-track decoding and settings compatibility.
