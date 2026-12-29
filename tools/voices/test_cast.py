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
    def test_adult_actors_cover_both_factions(self):
        actors = json.loads(Path(__file__).with_name("actors.json").read_text())
        for faction, required in ACCENTS.items():
            self.assertTrue(required <= {k for k, a in actors.items() if a["faction"] == faction})
        for actor in actors.values():
            self.assertGreaterEqual(actor["age"], 18)
            self.assertIn("adult", actor["direction"])
            self.assertIn("English", actor["accent"])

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
                    self.assertTrue(key.startswith(r["accent"] + "/"))
                    self.assertEqual(scripts[key]["event"], event)
                self.assertNotIn(lines[0], signatures)
                signatures.add(lines[0])
        self.assertEqual(set(scripts), {k for r in bank for e in EVENTS for k in r[e]})

    def test_json_is_the_source_and_allows_one_to_three_takes(self):
        import assemble
        voice = {"accent": "british", "lines": {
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
        voice["accent"] = "irish"
        voice["lines"]["move"] *= 2
        with self.assertRaises(ValueError):
            assemble.compile_units([profile])
        del voice["lines"]["move"]
        with self.assertRaises(ValueError):
            assemble.compile_units([profile])
