"""Compile the editable JSON game data into the catalogue embedded by Cargo.

Run with --check to verify the checked-in output. A changed game roster
needs a matching protocol bump because compact unit indices may move.
Saved decks and starter sources use stable string IDs.
"""

import argparse
import json
import math
from pathlib import Path

HERE = Path(__file__).resolve().parent
DATA = HERE.parents[2] / "data"
SIGHT = {"Poor": 1200, "Normal": 1500, "Good": 1650, "Very Good": 1800, "Exceptional": 2000}
STEALTH = {"None": 0, "Poor": 0.08, "Medium": 0.25, "Good": 0.48, "Very Good": 0.60, "Exceptional": 0.75}
STEALTH_TIERS = tuple(STEALTH)
COVER_STEALTH_TIERS = 1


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

    def resolve(slot, airborne):
        w = weapons[slot["weaponId"]]
        smoke = w.get("smokeEffect")
        artillery = w.get("artillery")
        radius = w.get("terrainDestruction")
        if radius is not None:
            assert type(radius) in (float, int) and 0 < radius <= 24 and w["canTargetGround"], w["id"]
        if artillery is not None:
            assert type(artillery["blastRadius"]) is int and 0 < artillery["blastRadius"] <= 65535, w["id"]
            assert 0 <= artillery["minSpread"] <= artillery["maxSpread"] <= w["range"], w["id"]
        reach = w["range"] if airborne else w.get("groundMountRange", w["range"])
        return dict(
            id=w["id"], name=w["name"], range=reach, accuracy=w["accuracy"],
            moving_accuracy=None if slot.get("stationaryOnly") else w["movingAccuracy"],
            **({"guided": True} if w.get("isGuided") and artillery is None else {}),
            **({"terrain_destruction": radius} if radius is not None else {}),
            **({"artillery": artillery} if artillery is not None else {}),
            **({"helicopter_range": w["helicopterRange"]} if "helicopterRange" in w else {}),
            **({"plane_aim": w["planeAimTime"]} if "planeAimTime" in w else {}),
            **({"accuracy_per_rank": w["accuracyPerRank"]} if "accuracyPerRank" in w else {}),
            **({"damage_per_rank": w["damagePerRank"]} if "damagePerRank" in w else {}),
            damage=w["damage"], penetration=w["penetration"], suppression=w["suppression"],
            rate=w["rateOfFire"], reload=w["reloadTime"], aim=slot.get("aimTime", w["aimTime"]),
            salvo_length=w["salvoLength"],
            ammo=slot["maxAmmo"], supply_cost=w["supplyCost"], count=slot["count"], turret=slot["turretMounted"],
            air=w["isAntiAir"], ground=w["canTargetGround"],
            smoke=smoke and dict(radius=smoke["radius"], duration=smoke["duration"],
                                 opacity=smoke["opacityReduction"]),
            **({"tags": w["tags"]} if w.get("tags") else {}),
        )

    def unit(u):
        helicopter = u["category"] == "HEL" or "helicopter" in u["tags"]
        turn_speed = u["speed"]["turnDegPerSec"]
        assert type(turn_speed) is int and 0 <= turn_speed <= 360, u["id"]
        assert (turn_speed > 0) == (u["speed"]["offRoad"] > 0), u["id"]
        on_foot = u["canBeTransported"] and not u["transportCapacity"]
        powered = (u["speed"]["offRoad"] > 0 and u["category"] not in ("AIR", "RAIL")
                   and not on_foot and "towed" not in u["tags"])
        rates = {}
        for key, field in (("accelerationMps2", "acceleration_mps2"), ("brakingMps2", "braking_mps2")):
            if powered:
                value = u["speed"].get(key)
                assert type(value) in (float, int) and math.isfinite(value) and value > 0, f"{u['id']} needs a positive {key}"
                rates[field] = value
            else:
                assert key not in u["speed"], f"{u['id']} has no {key}"
        radius = u["speed"].get("minTurnRadiusM")
        if "wheeled" in u["tags"]:
            assert "tracked" not in u["tags"] and turn_speed > 0, u["id"]
            assert type(radius) is int and 0 < radius <= 65535, f"{u['id']} needs a positive minTurnRadiusM"
        else:
            assert radius is None, f"{u['id']} has no steering wheels"
        turret_speed = u["speed"].get("turretDegPerSec")
        if any(slot["turretMounted"] for slot in u["weapons"]):
            assert type(turret_speed) is int and turret_speed > 0, f"{u['id']} needs a positive turretDegPerSec"
        else:
            assert turret_speed is None, f"{u['id']} has no turret"
        next_tier = min(STEALTH_TIERS.index(u["stealth"]) + COVER_STEALTH_TIERS, len(STEALTH_TIERS) - 1)
        return dict(
            id=u["id"], name=u["name"], category=u["category"], tags=u["tags"],
            cost=u["cost"], forward=u["forwardDeploy"], hp=u["health"],
            road=u["speed"]["road"], speed=u["speed"]["offRoad"], turn_deg_per_sec=turn_speed,
            **rates,
            **({"min_turn_radius_m": radius} if radius is not None else {}),
            **({"turret_deg_per_sec": turret_speed} if turret_speed is not None else {}),
            armor=[u["armor"][face] for face in ("front", "side", "rear", "top")],
            optics=u["optics"], stealth_rating=u["stealth"],
            sight=SIGHT[u["optics"]], stealth=STEALTH[u["stealth"]], commander=u["isCommander"],
            covered_stealth=STEALTH[STEALTH_TIERS[next_tier]],
            **({"helicopter": True} if helicopter else {}),
            **({"air_optics": SIGHT[u["airOptics"]]} if "airOptics" in u else {}),
            **({"max_veterancy": u["maxVeterancy"]} if "maxVeterancy" in u else {}),
            **({"fuel": u["fuel"]} if u["category"] == "AIR" else {}),
            **({"air_defence": u["airDefence"]} if "airDefence" in u else {}),
            **({"air_sight": u["airSight"]} if "airSight" in u else {}),
            **({"plane_sight": u["planeSight"]} if "planeSight" in u else {}),
            aura=u["commanderAuraRadius"], capacity=u["transportCapacity"],
            can_be_transported=u["canBeTransported"], transport_size=u["transportSize"],
            model_count=u.get("modelCount", 1), veterancy_bonus=u["veterancyBonus"],
            **({"supply_capacity": u["supplyCapacity"]} if "supplyCapacity" in u else {}),
            **({"deployment": u["artilleryTiming"]} if "artilleryTiming" in u else {}),
            weapons=[resolve(w, helicopter or u["category"] == "AIR") for w in u["weapons"]],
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

    builtins = starters(ids, division_ids)
    return dict(
        optics_tiers=list(SIGHT.items()),
        stealth_tiers=list(STEALTH.items()),
        cover_stealth_tiers=COVER_STEALTH_TIERS,
        units=[unit(u) for u in rows.values()],
        divisions=[division(d) for d in divisions.values()],
        openings={deck["id"]: deck.pop("opening") for deck in builtins},
        starters=builtins,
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
