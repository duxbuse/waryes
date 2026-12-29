"""Check the actual recordings assigned to every active unit profile."""
from pathlib import Path
import json
import unittest

ROOT = Path(__file__).resolve().parents[2]
ACCENTS = {
    "sdf": {"british", "scottish", "irish", "canadian", "australian", "south_african"},
    "vanguard": {"russian", "finnish", "swedish", "slavic"},
}
EVENTS = ("copy", "move", "attack", "under_fire", "kill", "veteran", "elite")


class CastTests(unittest.TestCase):
    def test_saved_recipes_can_reconstruct_the_selected_row(self):
        import assemble
        for name, record in assemble.read("speakers.json").items():
            assemble.validate_recipe(name, record, reference=True)
        self.assertEqual(set(assemble.read("takes.json")), set(assemble.plan()[1]))
        for name, record in assemble.read("takes.json").items():
            assemble.validate_recipe(name, record)
        for bad in [{"seed": -1}, {"steps": 0}, {"row": 4}, {"take": -1}]:
            with self.assertRaises(ValueError):
                assemble.validate_recipe("bad", dict(seed=10, batch=4, row=3, steps=10, take=0) | bad)

    def test_packed_reference_change_invalidates_only_its_crew(self):
        import assemble
        from unittest.mock import patch
        bank, old = assemble.plan()
        original = Path.read_bytes
        who = bank[0]["speaker"]

        def change_reference(path):
            return original(path) + (b"change" if path.stem == who else b"")

        with patch.object(Path, "read_bytes", change_reference):
            _, new = assemble.plan()
        self.assertEqual(old.keys() - new.keys(), {k for k in old if k.startswith(who + "/")})

    def test_crew_rejects_shared_audio_and_ineligible_ages(self):
        import assemble
        from unittest.mock import patch
        with patch.object(Path, "read_bytes", return_value=b"same audio"):
            with self.assertRaisesRegex(ValueError, "reuses another speaker"):
                assemble.plan()
        for age in (17, 66):
            speakers = assemble.read("speakers.json")
            speakers["sdf_engineer"]["age"] = age
            actors = assemble.read("actors.json")
            with patch.object(assemble, "read", side_effect=[actors, speakers]):
                with self.assertRaisesRegex(ValueError, "adult"):
                    assemble.plan()

    def test_every_crew_owns_a_unique_adult_reference_and_every_take(self):
        import assemble
        import hashlib
        bank, scripts = assemble.plan()
        speakers = assemble.read("speakers.json")
        self.assertEqual(len(bank), len({row["speaker"] for row in bank}))
        self.assertEqual(set(speakers), {row["speaker"] for row in bank})
        references, calls = set(), []
        for crew in bank:
            key = crew["speaker"]
            speaker = speakers[key]
            self.assertGreaterEqual(speaker["age"], 18)
            self.assertEqual(speaker["accent"], crew["accent"])
            source = assemble.HERE / "references" / (key + ".flac")
            content = source.read_bytes()
            self.assertTrue(content.startswith(b"fLaC"))
            references.add(hashlib.sha256(content).digest())
            for event in EVENTS:
                for clip in crew[event]:
                    self.assertEqual(scripts[clip]["speaker"], key)
                    calls.append(clip)
        self.assertEqual(len(references), len(bank))
        self.assertEqual(len(calls), len(scripts))

    def test_adult_actors_cover_both_factions(self):
        actors = json.loads(Path(__file__).with_name("actors.json").read_text())
        for faction, required in ACCENTS.items():
            self.assertTrue(required <= {k for k, a in actors.items() if a["faction"] == faction})
        for actor in actors.values():
            self.assertIn("English", actor["accent"])
        speakers = json.loads(Path(__file__).with_name("speakers.json").read_text())
        for faction in ACCENTS:
            team = [a for a in speakers.values() if actors[a["accent"]]["faction"] == faction]
            self.assertEqual({a["gender"] for a in team}, {"male", "female"})
            for actor in team:
                self.assertTrue(18 <= actor["age"] <= 65)
                self.assertIn("adult", actor["direction"])
                self.assertTrue(0 <= actor["row"] < actor["batch"])

    def test_each_profile_has_a_distinct_line_and_alternates_per_event(self):
        import assemble
        bank, scripts = assemble.plan()
        units = json.loads((ROOT / "rules/src/catalog/catalog.json").read_text())["units"]
        expected = {(faction, u["id"]) for faction in ACCENTS for u in units
                    if u["id"].startswith((faction + "_", "support_", "works_"))}
        self.assertEqual(expected, {(r["faction"], r["id"]) for r in bank})
        self.assertEqual(len(expected), len(bank))
        actors = assemble.read("actors.json")
        signatures = set()
        for r in bank:
            self.assertEqual(actors[r["accent"]]["faction"], r["faction"])
            for event in EVENTS:
                lines = r[event]
                self.assertIn(len(lines), [1, 2, 3])
                self.assertEqual(len({scripts[key]["text"].lower() for key in lines}), len(lines))
                for key in lines:
                    self.assertTrue(key.startswith(r["speaker"] + "/"))
                    self.assertEqual(scripts[key]["event"], event)
                self.assertNotIn(lines[0], signatures)
                signatures.add(lines[0])
        self.assertEqual(set(scripts), {k for r in bank for e in EVENTS for k in r[e]})

    def test_json_is_the_source_and_allows_one_to_three_takes(self):
        import assemble
        voice = {"speaker": "sdf_bastion_mbt", "accent": "british", "lines": {
            "copy": ["Send it."], "move": ["Moving.", "Moving out."],
            "attack": ["Engaging."], "underFire": ["Taking fire!"],
            "kill": ["Target down."], "veteran": ["Veteran crew."], "elite": ["Elite crew."],
        }}
        profile = {"id": "sdf_example", "voices": {"sdf": voice}}
        bank, scripts = assemble.compile_units([profile])
        self.assertEqual(scripts[bank[0]["copy"][0]]["text"], "Send it.")
        self.assertEqual(len(bank[0]["move"]), 2)
        voice["lines"]["move"][0] = "Driver, go."
        edited, new_scripts = assemble.compile_units([profile])
        self.assertEqual(len(new_scripts.keys() - scripts.keys()), 1)
        self.assertEqual(edited[0]["move"][1], bank[0]["move"][1])
        voice["accent"] = "finnish"
        with self.assertRaises(ValueError):
            assemble.compile_units([profile])
        voice["accent"] = "british"
        with self.assertRaisesRegex(ValueError, "reuses speaker"):
            assemble.compile_units([profile, dict(profile, id="sdf_other")])
        voice["speaker"] = "sdf_engineer"
        _, other = assemble.compile_units([profile])
        self.assertFalse(new_scripts.keys() & other.keys())
        voice["lines"]["move"] *= 2
        with self.assertRaises(ValueError):
            assemble.compile_units([profile])
        del voice["lines"]["move"]
        with self.assertRaises(ValueError):
            assemble.compile_units([profile])
