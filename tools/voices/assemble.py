"""Build and check the local unit voice bank. No TTS runs in the game."""
import argparse
import hashlib
import io
import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "client/voices"
EVENTS = ("copy", "move", "attack", "under_fire", "kill", "veteran", "elite")


def read(name):
    return json.loads((HERE / name).read_text(encoding="utf-8"))


def save_recipes(path, takes):
    # One line per recording allows a small script edit to produce a local diff.
    entries = (f"  {json.dumps(key)}: {json.dumps(takes[key], sort_keys=True)}"
               for key in sorted(takes))
    data = "{\n" + ",\n".join(entries) + "\n}\n"
    if path.exists() and path.read_text(encoding="utf-8") == data:
        return
    temp = path.with_suffix(".tmp")
    temp.write_text(data, encoding="utf-8")
    temp.replace(path)


def validate_recipe(name, record, reference=False):
    fields = ("seed", "row", "batch") if reference else ("seed", "row", "batch", "steps", "take")
    if (not all(type(record.get(k)) is int and record[k] >= 0 for k in fields)
            or record["row"] >= record["batch"] or record.get("steps") == 0):
        raise ValueError(f"Invalid generation settings for {name}")


def compile_units(units):
    actors = read("actors.json")
    speakers = read("speakers.json")
    assigned, recordings = set(), set()
    bank, scripts = [], {}
    fields = {"underFire" if e == "under_fire" else e: e for e in EVENTS}
    for unit in sorted(units, key=lambda u: u["id"]):
        uid = unit["id"]
        profiles = unit.get("voices", {})
        faction = uid.split("_", 1)[0]
        expected = {"sdf", "vanguard"} if faction in {"support", "works"} else {faction}
        if set(profiles) != expected:
            raise ValueError(f"{uid} requires crews for {sorted(expected)}")
        for side, profile in sorted(profiles.items()):
            accent = profile.get("accent")
            if actors.get(accent, {}).get("faction") != side:
                raise ValueError(f"{uid} has no {side} actor named {accent}")
            speaker = profile.get("speaker", "")
            if not isinstance(speaker, str) or not re.fullmatch("[a-z0-9_]+", speaker):
                raise ValueError(f"{uid} requires a speaker ID")
            if speaker in assigned:
                raise ValueError(f"{uid} reuses speaker {speaker}")
            actor = speakers.get(speaker, {})
            if actor.get("accent") != accent or not 18 <= actor.get("age", 0) <= 65:
                raise ValueError(f"{uid} needs an adult {accent} speaker aged 18 to 65")
            validate_recipe(speaker, actor, reference=True)
            path = HERE / "references" / (speaker + ".flac")
            reference = hashlib.sha256(path.read_bytes()).hexdigest()
            if reference in recordings:
                raise ValueError(f"{uid} reuses another speaker's voice reference")
            assigned.add(speaker)
            recordings.add(reference)
            direction = actors[accent]["accent"]
            identity = json.dumps([actor, direction, reference], sort_keys=True)
            row = dict(id=uid, faction=side, accent=accent, speaker=speaker)
            lines = profile.get("lines", {})
            if set(lines) != set(fields):
                raise ValueError(f"{uid} requires the seven line groups {list(fields)}")
            for field, event in fields.items():
                variants = lines[field]
                if not isinstance(variants, list) or not 1 <= len(variants) <= 3:
                    raise ValueError(f"{uid} {field} needs one to three lines")
                row[event] = []
                seen = set()
                for text in variants:
                    if not isinstance(text, str) or not text.strip() or len(text) > 100:
                        raise ValueError(f"{uid} {field} requires short spoken text")
                    words = re.sub(r"[^a-z]", "", text.casefold())
                    if not words or words in seen:
                        raise ValueError(f"{uid} {field} has an empty or repeated line")
                    seen.add(words)
                    key = hashlib.sha256(f"{identity}|{event}|{text}".encode()).hexdigest()[:16]
                    name = speaker + "/" + key
                    scripts[name] = dict(speaker=speaker, accent=accent, event=event, text=text)
                    row[event].append(name)
            bank.append(row)
    return bank, scripts


def plan():
    units = (ROOT / "data/units").rglob("*.json")
    return compile_units(json.loads(p.read_text(encoding="utf-8")) for p in units)


def existing(directory=None):
    """Check the pack, or extract the unchanged takes needed by the new plan."""
    bank, scripts = plan()
    current = json.loads((OUT / "bank.json").read_text())
    index = json.loads((OUT / "index.json").read_text())
    payload = (OUT / "pack.bin").read_bytes()
    recipes = read("takes.json")
    if set(recipes) != set(index):
        raise ValueError("Missing or obsolete voice generation settings")
    if not directory and (bank != current or set(index) != set(scripts)):
        raise ValueError("Voice configuration changed. Rebuild the voice bank.")
    reused = 0
    for key in scripts.keys() & index.keys():
        validate_recipe(key, recipes[key])
        offset, length = index[key]
        data = payload[offset:offset + length]
        if offset < 0 or len(data) != length or not data.startswith(b"OggS"):
            raise ValueError(f"Corrupt audio range for {key}")
        if directory:
            dest = directory / (key + ".ogg")
            dest.parent.mkdir(parents=True, exist_ok=True)
            if not dest.exists():
                dest.write_bytes(data)
        reused += 1
    if directory:
        directory.mkdir(parents=True, exist_ok=True)
        path = directory / "takes.json"
        extracted = json.loads(path.read_text()) if path.exists() else {}
        for key in scripts.keys() & index.keys():
            extracted.setdefault(key, recipes[key])
        save_recipes(path, extracted)
    print(f"{len(bank)} crews, {reused} existing recordings, {len(scripts) - reused} missing")


def pack(directory):
    import soundfile as sf

    bank, scripts = plan()
    payload = bytearray()
    index = {}
    records = json.loads((directory / "takes.json").read_text())
    for name in sorted(scripts):
        validate_recipe(name, records[name])
        data = (directory / (name + ".ogg")).read_bytes()
        info = sf.info(io.BytesIO(data))
        if (info.channels, info.samplerate, info.subtype) != (1, 24000, "VORBIS"):
            raise ValueError(f"Bad format for {name}")
        if not 0.20 < info.duration <= 5.:
            raise ValueError(f"Bad duration for {name}: {info.duration:.2f}s")
        index[name] = [len(payload), len(data)]
        payload.extend(data)
    OUT.mkdir(exist_ok=True)
    for name, data in [("pack.bin", payload), ("index.json", index), ("bank.json", bank)]:
        path = OUT / name
        temp = path.with_suffix(".tmp")
        if isinstance(data, (dict, list)):
            data = (json.dumps(data, indent=2) + "\n").encode()
        if not path.exists() or path.read_bytes() != data:
            temp.write_bytes(data)
            temp.replace(path)
    save_recipes(HERE / "takes.json", {key: records[key] for key in index})
    print(f"{len(bank)} crews, {len(index)} recordings, {len(payload):,} bytes")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    commands = ap.add_mutually_exclusive_group()
    commands.add_argument("--check", action="store_true")
    commands.add_argument("--reuse", type=Path, help="Extract unchanged takes into this directory")
    commands.add_argument("--pack", type=Path, help="Directory of finished Ogg files")
    opts = ap.parse_args()
    if opts.check or opts.reuse:
        existing(opts.reuse)
    elif opts.pack:
        pack(opts.pack)
    else:
        print(json.dumps(plan()[1], indent=2))
