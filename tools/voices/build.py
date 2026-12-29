"""Rebuild changed unit speech and repack the client's embedded voice assets."""
import argparse
from pathlib import Path
import subprocess
import sys

from assemble import HERE, ROOT, existing, pack


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("model", type=Path, help="Local VoxCPM2 model directory")
    cli.add_argument("--work", type=Path, default=ROOT / ".scratch/voices-build")
    cli.add_argument("--device", choices=("cuda", "cpu"), default="cuda")
    cli.add_argument("--batch", type=int, default=16)
    args = cli.parse_args()
    dry, finished = args.work / "dry", args.work / "finished"
    existing(finished)
    subprocess.run([sys.executable, HERE / "render.py", args.model, dry,
                    "--reuse", finished, "--batch", str(args.batch), "--device", args.device],
                   check=True)
    subprocess.run([sys.executable, HERE / "master.py", dry, finished], check=True)
    pack(finished)
    existing()


if __name__ == "__main__":
    main()
