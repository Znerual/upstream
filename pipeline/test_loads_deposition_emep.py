"""Tests of loads_deposition_emep.py: the OPeNDAP answer and its units."""

import numpy as np
from loads_deposition_emep import DRY, WET, deposition, parse_ascii

HEAD = "Dataset {\n} x;\n---------------------------------------------\n"


def grid(name: str, value: float) -> str:
    return f"{name}.{name}[1][2][2]\n[0][0], {value}, {value}\n[0][1], {value}, {2 * value}\n\n"


def test_arrays_are_read_by_name():
    data = parse_ascii(HEAD + "lat[2]\n46.05, 46.15\n\n" + grid("WDEP_OXN", 100.0))
    assert data["lat"].tolist() == [46.05, 46.15]
    assert data["WDEP_OXN"].shape == (1, 2, 2)
    assert data["WDEP_OXN"][0, 1, 1] == 200.0


def test_deposition_adds_wet_and_dry_in_kg_per_ha(tmp_path):
    names = [*WET, *(n for group in DRY.values() for n in group)]
    text = HEAD + "lat[2]\n46.05, 46.15\n\nlon[2]\n13.05, 13.15\n\n" + "".join(grid(n, 300.0) for n in names)
    (tmp_path / "deposition-2017-160-161-430-431.txt").write_text(text)
    out = deposition(tmp_path, 2017, (160, 161, 430, 431))
    # Four parts of 300 mg N per m2 are 12 kg N per ha.
    assert np.allclose(out["open"], [[12.0, 12.0], [12.0, 24.0]])
