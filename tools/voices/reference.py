"""Audition a synthetic speaker using a saved VoxCPM2 reference design."""
import argparse
from pathlib import Path

import numpy as np
from scipy.signal import resample_poly
import soundfile as sf
import torch

from assemble import read, validate_recipe
from master import trim
from render import load_model, speak


def synthesize(model, profile):
    """Repeat the prompt to recover the selected row of the original audition batch."""
    prompt = f"({profile['direction']}. Natural clean studio recording){profile['reference']}"
    ids = torch.tensor(model.text_tokenizer(prompt) + [model.audio_start_token])
    zeros = torch.zeros((len(ids), model.patch_size, model.audio_vae.latent_dim))
    row = (ids, torch.ones_like(ids), zeros, torch.zeros_like(ids))
    torch.manual_seed(profile["seed"])
    waves = speak(model, [row] * profile["batch"], steps=10, limit=66)
    samples = resample_poly(trim(waves[profile["row"]]), 1, 3)
    samples *= min(1., .93 / np.max(np.abs(samples)))
    return samples


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("model", type=Path)
    cli.add_argument("speaker", help="Speaker ID from speakers.json")
    cli.add_argument("output", type=Path, help="New audition FLAC file")
    cli.add_argument("--device", choices=("cuda", "cpu"), default="cuda")
    args = cli.parse_args()
    profile = read("speakers.json")[args.speaker]
    validate_recipe(args.speaker, profile, reference=True)
    if not 18 <= profile["age"] <= 65:
        cli.error("The speaker must be an adult aged 18 to 65")
    if args.output.exists() or args.output.suffix != ".flac":
        cli.error("Use a new .flac filename to avoid overwriting an approved reference")
    torch.set_num_threads(1 if args.device == "cuda" else 6)
    torch.set_num_interop_threads(1)
    samples = synthesize(load_model(args.model, args.device), profile)
    args.output.parent.mkdir(exist_ok=True, parents=True)
    sf.write(args.output, samples, 16000, subtype="PCM_16")
    if profile.get("referenceSpeed", 1.) != 1.:
        # Apply a documented pitch adjustment after the initial PCM quantization.
        pcm, rate = sf.read(args.output)
        adjusted = resample_poly(pcm, 100, round(100 * profile["referenceSpeed"]))
        sf.write(args.output, adjusted, rate, subtype="PCM_16")


if __name__ == "__main__":
    main()
