"""Compile the editable JSON game data into the catalogue embedded by Cargo.

Run with --check to verify the checked-in output. A changed game roster
needs a matching protocol bump because compact unit indices may move.
Saved decks and starter sources use stable string IDs.
"""

import argparse
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
DATA = HERE.parents[2] / "data"
SIGHT = {"Poor": 1200, "Normal": 1500, "Good": 1650, "Very Good": 1800, "Exceptional": 2000}
STEALTH = {"None": 0, "Poor": 0.08, "Medium": 0.25, "Good": 0.48, "Exceptional": 0.75}


def source(category):
    rows = [json.loads(p.read_text(encoding="utf-8")) for p in (DATA / category).rglob("*.json")]
    result = {u["id"]: u for u in sorted(rows, key=lambda u: u["id"])}
    assert len(rows) == len(result), "Duplicate " + category
    return result


def starters(units, divisions):
    rows = json.loads((DATA / "starters.json").read_text(encoding="utf-8"))
    for deck in rows:
        deck["division"] = divisions[deck["division"]]
        for card in deck["cards"]:
            card["unit"] = units[card["unit"]]
            if card["transport"] is not None:
                card["transport"] = units[card["transport"]]
    return rows


def generate():
    rows = source("units")
    weapons = source("weapons")
    divisions = source("divisions")
    ids = {key: index for index, key in enumerate(rows)}
    division_ids = {key: index for index, key in enumerate(divisions)}

    def resolve(slot):
        w = weapons[slot["weaponId"]]
        smoke = w.get("smokeEffect")
        return dict(
            id=w["id"], name=w["name"], range=w["range"], accuracy=w["accuracy"],
            damage=w["damage"], penetration=w["penetration"], suppression=w["suppression"],
            rate=w["rateOfFire"], reload=w["reloadTime"], aim=w["aimTime"],
            ammo=slot["maxAmmo"], count=slot["count"], turret=slot["turretMounted"],
            air=w["isAntiAir"], ground=w["canTargetGround"],
            smoke=smoke and dict(radius=smoke["radius"], duration=smoke["duration"],
                                 opacity=smoke["opacityReduction"]),
            **({"tags": w["tags"]} if w.get("tags") else {}),
        )

    def unit(u):
        return dict(
            id=u["id"], name=u["name"], category=u["category"], tags=u["tags"],
            cost=u["cost"], forward=u["forwardDeploy"], hp=u["health"],
            road=u["speed"]["road"], speed=u["speed"]["offRoad"], rotation=u["speed"]["rotation"],
            armor=[u["armor"][face] for face in ("front", "side", "rear", "top")],
            optics=u["optics"], stealth_rating=u["stealth"],
            sight=SIGHT[u["optics"]], stealth=STEALTH[u["stealth"]], commander=u["isCommander"],
            aura=u["commanderAuraRadius"], capacity=u["transportCapacity"],
            can_be_transported=u["canBeTransported"], transport_size=u["transportSize"],
            model_count=u.get("modelCount", 1), veterancy_bonus=u["veterancyBonus"],
            weapons=[resolve(w) for w in u["weapons"]],
        )

    def entry(r):
        return dict(
            unit=ids[r["unitId"]], max_cards=r["maxCards"],
            availability=[r["availability"][rank] for rank in ("trained", "veteran", "elite")],
            transports=[ids[t] for t in r.get("transportOptions", [])],
        )

    def division(d):
        return dict(
            id=d["id"], name=d["name"], faction=d["factionId"], description=d["description"],
            playstyle=d["playstyle"], slots=d["slotCosts"], roster=[entry(r) for r in d["roster"]],
        )

    return dict(
        units=[unit(u) for u in rows.values()],
        divisions=[division(d) for d in divisions.values()],
        starters=starters(ids, division_ids),
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    target = HERE / "catalog.json"
    body = json.dumps(generate(), indent=2, ensure_ascii=False) + "\n"
    if parser.parse_args().check:
        if target.read_text(encoding="utf-8") != body:
            raise SystemExit("Data changed. Refresh with python3 " + str(__file__))
    else:
        target.write_text(body, encoding="utf-8")
