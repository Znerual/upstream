"""Tests of the SPARTACUS download window and the display section of the package manifest.

Run: uv run --project pipeline python -I pipeline/tests/test_download_window.py
"""

import importlib.util
import json
import pathlib
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent.parent


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


build_region = load("build_region")
spartacus_download = load("spartacus_download")


class SpartacusWindow(unittest.TestCase):
    def test_margin_widens_every_side(self):
        self.assertEqual(spartacus_download.widen("47.65,14.6,48.2,15.3", 0.05), "47.6,14.55,48.25,15.35")

    def test_default_margin_and_override(self):
        self.assertEqual(build_region.spartacus_margin({}), build_region.DEFAULT_SPARTACUS_MARGIN_DEG)
        self.assertEqual(build_region.spartacus_margin({"spartacus_margin_deg": 0}), 0.0)

    def test_raw_folder_per_margin(self):
        self.assertEqual(build_region.spartacus_raw_dir("c", 0).name, "c")
        self.assertEqual(build_region.spartacus_raw_dir("c", 0.05).name, "c-margin0.05")

    def test_a_folder_of_another_window_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            spartacus_download.check_request(folder, "1,2,3,4")
            spartacus_download.check_request(folder, "1,2,3,4")
            with self.assertRaises(SystemExit):
                spartacus_download.check_request(folder, "0,2,3,4")

    def test_a_folder_without_record_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = pathlib.Path(tmp)
            (folder / "spartacus-1961.nc").write_bytes(b"")
            with self.assertRaises(SystemExit):
                spartacus_download.check_request(folder, "1,2,3,4")


class DisplayManifest(unittest.TestCase):
    def test_display_section_is_merged_with_the_exporters(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = pathlib.Path(tmp)
            (out / "manifest.json").write_text(json.dumps({"format": 1, "exporters": {"export_package": {}}}))
            (out / "terrain.json").write_text("{}")
            source = out / "dem.tif"
            source.write_bytes(b"x")
            config = build_region.ROOT / "regions/austria/catchments/ybbs-opponitz.toml"
            build_region.record_display(out, config, [source, out / "absent.bin"], [out / "terrain.json"])
            manifest = json.loads((out / "manifest.json").read_text())
            self.assertEqual(manifest["catchment_toml"], "regions/austria/catchments/ybbs-opponitz.toml")
            section = manifest["exporters"]["display"]
            self.assertIn("export_package", manifest["exporters"])
            self.assertEqual(section["inputs"][str(source)], build_region.sha256(source))
            self.assertIsNone(section["inputs"][str(out / "absent.bin")])
            self.assertEqual(list(section["outputs"]), ["terrain.json"])
            self.assertEqual(set(section["code"]), set(build_region.DISPLAY_CODE))


if __name__ == "__main__":
    unittest.main()
