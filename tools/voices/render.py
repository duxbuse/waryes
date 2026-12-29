"""Render short English calls locally with VoxCPM2 2.0.3 and fictional adult references."""
from collections import defaultdict
import argparse
import hashlib
import json
import os
from pathlib import Path
import time

os.environ.setdefault("HF_HUB_OFFLINE", "1")
os.environ.setdefault("TOKENIZERS_PARALLELISM", "false")
os.environ.setdefault("TQDM_DISABLE", "1")
import numpy as np
import soundfile as sf
import torch
from voxcpm import VoxCPM

from assemble import HERE, plan, read, save_recipes

DIRECTION = {
    "copy": "firm and concise", "move": "brisk and confident",
    "attack": "sharp and commanding", "under_fire": "tense and urgent in a low register",
    "kill": "satisfied, with dry humour", "veteran": "quietly proud",
    "elite": "proud and amused"
}
ACCENT = {key: actor["accent"] for key, actor in read("actors.json").items()}


def prompt(spec, actor, take):
    directions = (DIRECTION[spec["event"]], "clear, calm and decisive", "firm, clear radio call")
    style = directions[take % len(directions)]
    gender = "woman" if actor["gender"] == "female" else "man"
    return f"({ACCENT[spec['accent']]}, adult {gender}, {style}){spec['text']}"


class Stops:
    """Record a separate endpoint for every row of a VoxCPM2 inference batch."""
    def __init__(self, size):
        self.length = [0] * size
        self.steps = 0

    def __call__(self, module, inputs, logits):
        self.steps += 1
        if self.steps > 3:
            for i, stop in enumerate(logits.argmax(-1).tolist()):
                if stop and not self.length[i]:
                    self.length[i] = self.steps
        # VoxCPM2 checks the first prediction for completion. Continue until
        # all rows have stopped, then trim each waveform at its own endpoint.
        result = torch.zeros_like(logits)
        result[:, int(all(self.length))] = 1
        return result


def prepare(model, reference, text):
    tokens, features, words, audio = reference
    ids = torch.tensor(model.text_tokenizer(text) + [model.audio_start_token])
    return (torch.cat((tokens, ids)), torch.cat((words, torch.ones_like(ids))),
            torch.cat((features, features.new_zeros((len(ids), *features.shape[1:])))),
            torch.cat((audio, torch.zeros_like(ids))))


@torch.inference_mode()
def speak(model, batch, steps, limit=32):
    size = len(batch)
    text, words, feat, audio = (torch.stack(items).to(model.device) for items in zip(*batch))
    # 160 ms per model step
    for lm in (model.base_lm, model.residual_lm):
        lm.setup_cache(size, text.size(1) + limit + 1, model.device, model._dtype())
    stops = Stops(size)
    handle = model.stop_head.register_forward_hook(stops)
    try:
        latent, _ = model.inference(text, words, feat.to(model._dtype()), audio,
                                    min_len=2, max_len=limit, inference_timesteps=steps, cfg_value=2.)
    finally:
        handle.remove()
    span = model.patch_size * model._decode_chunk_size
    decoded = torch.cat([model.audio_vae.decode(chunk.float()).cpu()
                         for chunk in latent.split(4)]).squeeze(1).numpy()
    return [wave[:(length or limit) * span] for wave, length in zip(decoded, stops.length)]


def load_model(path, device):
    model = VoxCPM.from_pretrained(str(path.resolve()), load_denoiser=False,
                                    local_files_only=True, optimize=False, device=device).tts_model
    assert model.sample_rate == 48000
    return model


def render(args):
    torch.set_num_threads(1 if args.device == "cuda" else 6)
    torch.set_num_interop_threads(1)
    scripts = plan()[1]
    if args.only:
        names = args.only.read_text().splitlines()
        scripts = {key: scripts[key] for key in names}
    todo = {key: spec for key, spec in scripts.items()
            if not (args.out / (key + ".wav")).exists()
            and not (args.reuse and (args.reuse / (key + ".ogg")).exists())}
    if not todo:
        return
    model = load_model(args.model, args.device)
    actors = read("speakers.json")
    replay = read("takes.json") if args.replay else {}
    recipes = args.out / "takes.json"
    takes = json.loads(recipes.read_text()) if recipes.exists() else {}
    groups = defaultdict(list)
    refs = {}
    for key, spec in todo.items():
        actor = spec["speaker"]
        if actor not in refs:
            ref = HERE / "references" / (actor + ".flac")
            cache = model.build_prompt_cache(reference_wav_path=str(ref))
            refs[actor] = model._make_ref_prefix(cache["ref_audio_feat"], torch.device("cpu"))
        take = replay[key]["take"] if args.replay else args.take
        packed = prepare(model, refs[actor], prompt(spec, actors[actor], take))
        # Equal-length prefixes need no padding that could change the accent.
        groups[len(packed[0])].append((key, packed))
    total = 0
    start = time.monotonic()
    for group in sorted(groups.values(), key=len, reverse=True):
        group.sort(key=lambda pair: len(scripts[pair[0]]["text"]))
        batch = 1 if args.replay else args.batch
        for pos in range(0, len(group), batch):
            keys, packed = zip(*group[pos:pos + batch])
            if args.replay:
                # Reproduce the original noise stream without requiring the other scripts.
                record = replay[keys[0]]
                packed *= record["batch"]
                rows = [record["row"]]
            else:
                seed = hashlib.sha256((",".join(keys) + f":{args.take}").encode()).digest()
                record = dict(seed=int.from_bytes(seed[:4]), batch=len(keys),
                              take=args.take, steps=args.steps)
                rows = range(len(keys))
            torch.manual_seed(record["seed"])
            waves = speak(model, packed, record["steps"])
            for key, row in zip(keys, rows, strict=True):
                data = waves[row]
                if not np.isfinite(data).all():
                    raise ValueError(f"Non-finite output for {key}")
                dst = args.out / (key + ".wav")
                dst.parent.mkdir(exist_ok=True, parents=True)
                tmp = dst.with_suffix(".part.wav")
                sf.write(tmp, data, 48000, subtype="FLOAT")
                tmp.replace(dst)
                takes[key] = dict(record, row=row)
            save_recipes(recipes, takes)
            total += len(keys)
            elapsed = time.monotonic() - start
            print(f"{total}/{len(todo)} in {elapsed:.1f}s ({total / elapsed:.2f} lines/s)", flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("model", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--reuse", type=Path, help="Skip already mastered takes in this folder")
    p.add_argument("--replay", action="store_true", help="Replay the saved batch seed and row for --only")
    p.add_argument("--device", choices=["cuda", "cpu"], default="cuda")
    p.add_argument("--steps", type=int, default=10)
    p.add_argument("--batch", type=int, default=16)
    p.add_argument("--take", type=int, default=0)
    p.add_argument("--only", type=Path)
    args = p.parse_args()
    if args.replay and not args.only:
        p.error("--replay requires --only")
    render(args)
