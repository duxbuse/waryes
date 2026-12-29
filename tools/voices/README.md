# Editing unit voices

The client plays prerecorded English speech. Each of the 144 crews has its own synthetic adult speaker. The eight shared units have separate SDF and Vanguard speakers. Every crew currently has three deliveries per event. Crews can use the same words, but the game plays their own recordings.

## Edit the script

Open the unit under [data/units](../../data/units). For example, the [Bastion](../../data/units/sdf/sdf_bastion_mbt.json) has one SDF voice. A [supply truck](../../data/units/logistics/support_truck.json) has separate entries for the two factions. This excerpt shows the shape of one crew.

```json
{
  "voices": {
    "sdf": {
      "accent": "british",
      "speaker": "sdf_bastion_mbt",
      "lines": {
        "copy": ["Bastion here. Understood.", "Copy that."],
        "move": ["Driver, take us forward.", "Moving out.", "Last one buys."],
        "attack": ["Target in sight."],
        "underFire": ["We're taking heavy fire!"],
        "kill": ["Target down. Next round ready."],
        "veteran": ["Bastion crew made veteran."],
        "elite": ["Elite. Drinks on the gunner."]
      }
    }
  }
}
```

Keep one to three different English lines in each of the seven arrays. The first is the unit's signature reply. Keep calls short enough to hear over a battle. Use the correct rank. Jokes and swearing work best alongside clear acknowledgements. A crew only speaks for events the game actually reports. For instance, a static depot will never get a move order.

For a dialogue change, **edit only the lines**. The speaker ID selects a profile in [speakers.json](speakers.json) and a matching 16 kHz mono [reference recording](references/). VoxCPM2 uses this recording for every new call by the same crew. The reference script never plays in the game. Keep the approved FLAC under version control. It is the source of the crew's voice.

## Rebuild after edits

Run the following from the repository root. The tools use Python 3.12 with voxcpm 2.0.3, PyTorch and torchaudio 2.8.0, transformers 4.57.6, numpy, scipy and soundfile. The offline model is [openbmb/VoxCPM2](https://huggingface.co/openbmb/VoxCPM2/tree/7936080b41163874f38610f46f438e2c0757f9fd). The default uses CUDA. For CPU inference, use a local copy of the model config with device set to cpu and dtype to float32, and pass `--device cpu`.

```sh
python3 tools/voices/build.py /path/to/VoxCPM2
python3 tools/voices/assemble.py --check
python3 -m unittest discover -s tools/voices
python3 rules/src/catalog/export.py --check
cargo test --release --locked -p stellar-siege --all-features audio::radio
cargo build --release --locked -p stellar-siege
```

The build extracts unchanged takes from the embedded pack, renders missing recordings, masters them and repacks the client. A line edit changes one clip. Changing a profile, accent direction or reference file invalidates the affected voices. Reordering lines only changes the rotation. Keep [takes.json](takes.json) and [the client pack and manifests](../../client/voices) with the edits. These presentation fields are excluded from the simulation catalogue.

Inspect new clips under `.scratch/voices-build/finished/<speaker>`. Check the English delivery, accent, age impression, final consonants and radio mix. The pitch and duration checks in `review.txt` highlight possible outliers. Pitch alone cannot confirm age. Listen to the result alongside the other calls from this crew.

## Reproduce or replace a take

Run `python3 tools/voices/assemble.py` to see the text and clip IDs. Put one ID per line in `.scratch/selection.txt`. The ID has the form `speaker/digest` without a file extension. Use a fresh output folder for each attempt.

```sh
python3 tools/voices/render.py /path/to/VoxCPM2 .scratch/replay --only .scratch/selection.txt --replay
python3 tools/voices/master.py .scratch/replay .scratch/listen
```

Each selected take records its generation seed, batch size, row, step count and take number. Replay restores the noise stream using the saved row of a same-sized batch. An optional `endMs` in the raw folder's `takes.json` trims the dry recording at that millisecond before mastering.

Other lines in the batch, hardware and library versions can affect synthesis. Even on the same machine a regenerated take can differ slightly. To extract the exact archived audio, use `python3 tools/voices/assemble.py --reuse .scratch/originals` with an empty destination.

For a new delivery, replace `--replay` with a fresh `--take 1` or higher. After auditioning, extract the originals into a fresh directory, master only the approved replacement WAVs into that directory and run `python3 tools/voices/assemble.py --pack .scratch/originals`. Mastering also transfers the generation settings. Use a fresh `--work` directory on the next build if you still have older edited files cached.

## Add or recast a crew

1. Choose a faction-appropriate accent from [actors.json](actors.json). New accents need a faction and an English pronunciation instruction there. Update the unit's `accent` and the corresponding profile together.
2. Use a unique lowercase `speaker` ID. For a new profile, copy the shape of an existing entry. Choose an age from 18 through 65 and a distinctly adult sound. Describe gender, pitch, personality, regional accent and age in the `direction` used for the audition. Set a short original English `reference` script. For a fresh audition, set `batch` to 1, `row` to 0 and pick a new integer `seed`. Omit `referenceSpeed` for natural speed.
3. Run `python3 tools/voices/reference.py /path/to/VoxCPM2 sdf_bastion_mbt .scratch/audition.flac` with the chosen ID. Compare against the other same-accent speakers. Change the seed and try again if the audition is unclear, sounds underage or resembles another crew.
4. Save the approved audition as `tools/voices/references/<speaker>.flac`. Rebuild, listen and verify the pack. A stable speaker ID can be retained for a recast because the clip keys include the reference and profile.
