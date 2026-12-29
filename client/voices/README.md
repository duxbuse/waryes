# Unit radio recordings

These fictional adult crews speak English. The performances were generated locally with VoxCPM2 from original scripts and synthetic voice references. The game requires no speech model or external voice service. Some lines contain profanity.

Edit the unit's `voices` fields in [data/units](../../data/units) and follow [the voice build instructions](../../tools/voices/README.md). The generated `bank.json` maps each unit, faction and event to a list of clip identifiers. `index.json` stores each recording's byte offset and length within `pack.bin`. The [radio mixer](../src/audio/radio.rs) decodes one mono 24 kHz Ogg Vorbis recording at a time on the audio worker.
