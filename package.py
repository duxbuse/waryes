"""Bundle a built native client with its controls and dependency notices."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent


def notices(packages):
    """Collect Cargo's target-specific inventory and the crates' supplied notices."""
    body = ["Stellar Siege / Cargo dependency inventory", ""]
    texts = {}
    for crate in packages:
        if not crate["source"]:
            continue
        name = f"{crate['name']} {crate['version']}"
        body.append(f"{name}    {crate['license'] or 'See crate'}")
        body.append(f"https://crates.io/crates/{crate['name']}/{crate['version']}")
        root = Path(crate["manifest_path"]).parent
        for file in sorted(root.iterdir()):
            if file.is_file() and file.name.lower().startswith(
                ("copying", "copyright", "licence", "license", "notice", "unlicense")
            ):
                text = file.read_text(encoding="utf-8", errors="replace").strip()
                texts.setdefault(text, []).append(f"{name} / {file.name}")
    for text, owners in texts.items():
        body.extend(["", "-" * 72, *owners, "", text])
    return "\n".join(body)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--target", required=True, choices=[
        "x86_64-unknown-linux-gnu", "x86_64-pc-windows-gnu", "x86_64-pc-windows-msvc"
    ])
    parser.add_argument("--out", type=Path, default=ROOT / "target/dist")
    args = parser.parse_args()
    win = "windows" in args.target
    with args.binary.open("rb") as file:
        if not file.read(4).startswith(b"MZ" if win else b"\x7fELF"):
            parser.error("Executable format does not match target")
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--offline", "--format-version", "1",
        "--filter-platform", args.target
    ], cwd=ROOT))
    version = next(p["version"] for p in metadata["packages"] if p["name"] == "stellar-siege")
    name = f"stellar-siege-{version}-{'windows' if win else 'linux'}-x64"
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as directory:
        stage = Path(directory) / name
        stage.mkdir()
        shutil.copy(args.binary, stage / ("stellar-siege.exe" if win else "stellar-siege"))
        shutil.copy(ROOT / "START-HERE.txt", stage)
        shutil.copy(ROOT / "client/fonts/LICENSE-DejaVu.txt", stage)
        (stage / "THIRD-PARTY.txt").write_text(notices(metadata["packages"]), encoding="utf-8")
        archive = Path(shutil.make_archive(str(output / name), "zip" if win else "gztar", directory, name, owner="root", group="root"))
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    print(f"{digest}  {archive.name}")


if __name__ == "__main__":
    main()
