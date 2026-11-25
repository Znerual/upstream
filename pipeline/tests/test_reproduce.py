"""The step lists of pipeline/reproduce.py against those of the build scripts: a new step of build_region.py or
build_country.py must be added to the reproduce driver (or deliberately left out here).

Run: uv run --project pipeline python -I pipeline/tests/test_reproduce.py
"""

import importlib.util
import pathlib
import sys
import tomllib
import unittest

HERE = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(HERE))


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


reproduce = load("reproduce")
build_region = load("build_region")
build_country = load("build_country")


class Steps(unittest.TestCase):
    def test_catchment_steps_are_the_build_steps_without_calibration_and_modflow(self):
        known = set(build_region.STEPS) | set(build_region.OPTIONAL_STEPS)
        self.assertTrue(set(reproduce.CATCHMENT_STEPS) <= known)
        left_out = set(build_region.STEPS) - set(reproduce.CATCHMENT_STEPS)
        self.assertEqual(left_out, {"calibrate", "wells", "modflow"})

    def test_country_steps_are_the_build_steps_without_zones_and_seeds(self):
        self.assertTrue(set(reproduce.COUNTRY_STEPS) <= set(build_country.STEPS))
        self.assertEqual(set(build_country.STEPS) - set(reproduce.COUNTRY_STEPS), {"zones", "seeds"})

    def test_committed_parameters_cover_the_country_configuration(self):
        config = tomllib.loads((HERE.parent / "regions/austria/country.toml").read_text())
        paths = [d["params"] for d in config.get("donor", [])] + [z["params"] for z in config.get("zone", [])]
        for p in paths:
            rel = pathlib.Path(p).relative_to("data/processed/austria")
            self.assertTrue((reproduce.PARAMS / rel).exists(), p)

    def test_every_raw_source_has_a_way_to_obtain_it(self):
        sources = tomllib.loads((HERE / "raw_sources.toml").read_text())["source"]
        for s in sources:
            self.assertIn(s["how"], {"step", "script", "fetch", "manual", "offline"}, s["folder"])
            if s["how"] == "fetch":
                self.assertTrue(s.get("files"), s["folder"])
            if s["how"] in ("manual", "offline"):
                self.assertTrue(s.get("notes"), s["folder"])


if __name__ == "__main__":
    unittest.main()
