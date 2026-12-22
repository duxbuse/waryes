"""Bundle a built native client with its controls and dependency notices."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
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


def sign_windows(binary, stage, identity):
    """Sign a staged copy and pin verification to the expected test certificate."""
    cert = identity / "signer.crt"
    key = identity / "signer.key"
    signed = stage / "stellar-siege.exe"
    public = subprocess.check_output(["openssl", "x509", "-in", cert, "-outform", "DER"])
    fingerprint = hashlib.sha256(public).hexdigest().upper()
    subprocess.run([
        "osslsigncode", "sign", "-certs", cert, "-key", key,
        "-h", "sha256", "-n", "Stellar Siege", "-in", binary, "-out", signed,
    ], check=True, stdout=sys.stderr)
    subprocess.run([
        "osslsigncode", "verify", "-CAfile", cert,
        "-require-leaf-hash", f"sha256:{fingerprint}", "-in", signed,
    ], check=True, stdout=sys.stderr)
    (stage / "stellar-siege.cer").write_bytes(public)
    with (stage / "START-HERE.txt").open("a", encoding="utf-8") as guide:
        guide.write(
            "\nLOCAL TEST SIGNATURE\n"
            "This executable is self-signed. Windows may warn about the publisher.\n"
            "The included .cer file is the public certificate for inspection only.\n"
            "Leave your Windows trust settings unchanged. Check the ZIP checksum\n"
            "against the value you received separately from the sender.\n\n"
            f"Certificate SHA-256\n{fingerprint}\n"
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--target", required=True, choices=[
        "x86_64-unknown-linux-gnu", "x86_64-pc-windows-gnu", "x86_64-pc-windows-msvc"
    ])
    parser.add_argument("--out", type=Path, default=ROOT / "target/dist")
    parser.add_argument("--self-sign", type=Path, metavar="IDENTITY_DIR",
                        help="Sign a Windows test copy using signer.crt and signer.key in this directory")
    args = parser.parse_args()
    win = "windows" in args.target
    if args.self_sign:
        if not win:
            parser.error("--self-sign requires a Windows target")
        if not all((args.self_sign / f).is_file() for f in ("signer.crt", "signer.key")):
            parser.error("--self-sign needs signer.crt and signer.key in the identity directory")
        if not shutil.which("openssl") or not shutil.which("osslsigncode"):
            parser.error("--self-sign requires openssl and osslsigncode on PATH")
    with args.binary.open("rb") as file:
        if not file.read(4).startswith(b"MZ" if win else b"\x7fELF"):
            parser.error("Executable format does not match target")
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--offline", "--format-version", "1",
        "--filter-platform", args.target
    ], cwd=ROOT))
    version = next(p["version"] for p in metadata["packages"] if p["name"] == "stellar-siege")
    name = f"stellar-siege-{version}-{'windows' if win else 'linux'}-x64"
    if args.self_sign:
        name += "-self-signed"
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as directory:
        stage = Path(directory) / name
        stage.mkdir()
        shutil.copy(ROOT / "START-HERE.txt", stage)
        if args.self_sign:
            sign_windows(args.binary, stage, args.self_sign)
        else:
            shutil.copy(args.binary, stage / ("stellar-siege.exe" if win else "stellar-siege"))
        shutil.copy(ROOT / "client/fonts/LICENSE-DejaVu.txt", stage)
        (stage / "THIRD-PARTY.txt").write_text(notices(metadata["packages"]), encoding="utf-8")
        archive = Path(shutil.make_archive(str(output / name), "zip" if win else "gztar", directory, name, owner="root", group="root"))
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    checksum = f"{digest}  {archive.name}"
    if args.self_sign:
        signature = subprocess.check_output([
            "openssl", "dgst", "-sha256", "-sign", args.self_sign / "signer.key", archive,
        ])
        archive.with_suffix(".zip.sig").write_bytes(signature)
        archive.with_suffix(".zip.sha256").write_text(checksum + "\n", encoding="ascii")
    print(checksum)


if __name__ == "__main__":
    main()
