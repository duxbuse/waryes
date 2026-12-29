# Unit radio recordings

Each faction and unit pairing has its own adult English-speaking character. All 144 speakers have distinct [synthetic voice references](../../tools/voices/references). VoxCPM2 generated the 3,024 calls locally from original scripts. The game requires no speech model or external voice service. Some lines contain profanity.

Edit the unit's `voices` fields in [data/units](../../data/units) and follow [the voice build instructions](../../tools/voices/README.md). The generated `bank.json` maps each unit, faction and event to a list of clip identifiers. `index.json` stores each recording's byte offset and length within `pack.bin`. The [radio mixer](../src/audio/radio.rs) decodes one mono 24 kHz Ogg Vorbis recording at a time on the audio worker.
