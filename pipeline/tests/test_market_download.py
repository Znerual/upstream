"""Pure functions of market_download.py: choice of the GDELT archives and their sums."""

import importlib.util
import pathlib

SPEC = importlib.util.spec_from_file_location(
    "market_download", pathlib.Path(__file__).resolve().parent.parent / "market_download.py"
)
md = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(md)


def event(day: str, area: str, mentions: str = "2", tone: str = "-1.5", quad: str = "4") -> bytes:
    cell = [""] * 58
    cell[1], cell[29], cell[31], cell[34], cell[51] = day, quad, mentions, tone, area
    return "\t".join(cell).encode()


def test_all_old_archives_and_every_fourth_day():
    names = ["1979.zip", "200601.zip", "GDELT.MASTERREDUCEDV2.1979-2013.zip"]
    names += [f"201304{d:02d}.export.CSV.zip" for d in range(1, 11)]
    got = md.gdelt_files("\n".join(f"abc  {n}" for n in names))
    assert list(got) == ["1979.zip", "200601.zip", *(f"201304{d}.export.CSV.zip" for d in ("01", "05", "09"))]


def test_sums_by_area_leave_late_and_broken_lines_out():
    lines = [event("20240915", "AU"), event("20240915", "FR", quad="1"), event("20230915", "AU"), b"broken\tline"]
    got = md.gdelt_sums(lines, b"20240915")
    assert got == {("20240915", "ALL"): [2, 4, -3.0, -6.0, 1], ("20240915", "AU"): [1, 2, -1.5, -3.0, 1]}
    assert ("20230915", "AU") in md.gdelt_sums(lines, None)
