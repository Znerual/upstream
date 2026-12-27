#!/usr/bin/env python3
"""A package with invented avalanche tables, for frontend/scripts/avalanche_checks.gd (docs/modules/avalanche.md).

    uv run -q --no-project python -I frontend/tools/avalanche_fixture.py PACKAGE OUT

Copies the package PACKAGE to OUT under its own name and gives every unit release terrain in one of two warning regions. Units lie low in the small
packages, so the slopes are put at 2,400 m, where the winter has snow. Nothing here describes a real place.
"""

import shutil
import sys
from pathlib import Path


def main() -> int:
    package, out = Path(sys.argv[1]).resolve(), Path(sys.argv[2])
    target = out / package.name
    shutil.copytree(package, target, symlinks=False)
    units = range(len((package / "units.csv").read_text().splitlines()) - 1)
    tables = {
        "cells.csv": ["unit,band,height_m,crest_wind,north_km2,east_km2,south_km2,west_km2", *(f"{u},2,2400,6.0,2.0,3.0,1.0,1.0" for u in units)],
        "regions.csv": ["region,id", "0,XX-01", "1,XX-02"],
        "region_cells.csv": ["region,unit,band,km2", *(f"{u % 2},{u},2,7.0" for u in units)],
        "region_names.csv": ["id,name", "XX-01,Nordberge"],
        "wind_rose.csv": ["unit,n,ne,e,se,s,sw,w,nw", *(f"{u},0,0,0,0,0,0,1,0" for u in units)],
        "link_release.csv": ["link,unit,share", "rail:A-B,0,0.5"],
        # Sums that any winter exceeds, so that the units have avalanches.
        "event_units.csv": ["unit,group,snow_3d_mm,scale_3d_mm,snow_15d_mm,scale_15d_mm,snow_30d_mm,scale_30d_mm",
                            *(f"{u},XX-01,10,3,20,6,30,9" for u in units)],
    }
    (target / "avalanche").mkdir(exist_ok=True)
    for name, lines in tables.items():
        (target / "avalanche" / name).write_text("\n".join(lines) + "\n")
    print(f"avalanche fixture: {target}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
