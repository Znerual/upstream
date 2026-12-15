"""The step lists of pipeline/reproduce.py against those of the build scripts: a new step of build_region.py or
build_country.py must be added to the reproduce driver (or deliberately left out here).

Run: uv run --project pipeline python -I pipeline/tests/test_reproduce.py
"""

import contextlib
import importlib.util
import io
import pathlib
import sys
import tempfile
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


class SyncParams(unittest.TestCase):
    """The step `params`: committed sets reach data/processed, also where an older file lies there."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = pathlib.Path(self.tmp.name).resolve()
        self.src = self.root / "regions/params.txt"
        self.src.parent.mkdir()
        self.src.write_text("k0 = 1.0\n")

    def sync(self, *targets, **options):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            count = reproduce.sync_params([(self.src, t) for t in targets], self.root, **options)
        return count, out.getvalue()

    def test_copies_then_leaves_equal_files_alone(self):
        dst = self.root / "data/a/params.txt"
        self.assertEqual(self.sync(dst)[0], {"copied": 1, "updated": 0, "linked": 0})
        self.assertEqual(dst.read_text(), "k0 = 1.0\n")
        self.assertEqual(self.sync(dst)[0], {"copied": 0, "updated": 0, "linked": 0})

    def test_updates_a_file_that_differs_and_keeps_the_old_one(self):
        dst = self.root / "data/a/params.txt"
        self.sync(dst)
        self.src.write_text("k0 = 2.0\n")
        count, text = self.sync(dst)
        self.assertEqual(count["updated"], 1)
        self.assertIn("updated data/a/params.txt", text)
        self.assertEqual(dst.read_text(), "k0 = 2.0\n")
        self.assertEqual(dst.with_name("params.txt.replaced").read_text(), "k0 = 1.0\n")

    def test_never_writes_through_a_link_and_says_so(self):
        cache = self.root / "cache"
        cache.mkdir()
        (cache / "params.txt").write_text("k0 = 9.0\n")
        link = self.root / "linked"
        link.symlink_to(cache, target_is_directory=True)
        with self.assertRaises(SystemExit) as error:
            self.sync(link / "params.txt")
        self.assertIn("linked/params.txt", str(error.exception))
        count, text = self.sync(link / "params.txt", stale_links_ok=True)
        self.assertEqual(count["linked"], 1)
        self.assertIn("warning", text)
        self.assertEqual((cache / "params.txt").read_text(), "k0 = 9.0\n")
        # The same content behind a link is fine.
        (cache / "params.txt").write_text(self.src.read_text())
        self.assertEqual(self.sync(link / "params.txt")[0]["linked"], 0)

    def test_the_step_is_never_skipped(self):
        self.assertIn("params", reproduce.ALWAYS)


if __name__ == "__main__":
    unittest.main()
