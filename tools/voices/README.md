# Editing unit voices

The game plays recorded English speech from the local client. A crew keeps one adult speaker across its calls. Each crew currently has a personal take and two additional responses per event. The radio rotates through the choices.

## Edit the script

Open the unit under [data/units](../../data/units). For example, the [Bastion](../../data/units/sdf/sdf_bastion_mbt.json) has one SDF voice. A [supply truck](../../data/units/logistics/support_truck.json) has separate entries for the two factions. This excerpt shows the shape of one crew.

```json
{
  "voices": {
    "sdf": {
      "accent": "british",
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

Choose an accent from [actors.json](actors.json) belonging to the unit's faction. To add a speaker, give the actor a new lowercase identifier, add the English accent direction, faction, adult age and reference script there, and supply an original, clearly adult synthetic voice sample as `references/<identifier>.flac` in mono 16 kHz. The sample sets vocal identity. The game never plays the reference script. Use a new identifier when replacing a speaker so old takes are not reused.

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

The build extracts unchanged takes from the embedded pack, renders missing recordings, masters them and repacks the client. A change of accent selects that actor's recordings. Reordering lines only changes the rotation. The generated files belong with the unit edits. The simulation exporter ignores the presentation fields.

Inspect the new clips under `.scratch/voices-build/finished`. Check English delivery, the accent, age impression, clarity, the end of each word and the radio mix. The pitch and duration checks in `review.txt` highlight possible outliers. Always listen to new recordings. To replace a delivery, put its clip identifier on a line in a text file and run `render.py` with a fresh output directory, `--only FILE` and a different `--take`. Master the new take, copy the chosen Ogg into the corresponding finished folder and run `python3 tools/voices/assemble.py --pack .scratch/voices-build/finished`. The script map is available with `python3 tools/voices/assemble.py`.
