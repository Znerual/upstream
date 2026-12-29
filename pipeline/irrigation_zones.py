"""Place and limit levels of the sub-regions in which an authority limits irrigation by the groundwater level.

The authority names three observation wells for each sub-region and closes it when two of the three fall below their limit
level. The levels themselves are not published. This script takes the lower end of the range before the rule came into force:
for every well the distance of its lowest monthly mean of FIRST to LAST below the mean of these months, in standard
deviations, and the same for the lowest tenth of the months (warning level). The middle one of the three wells counts (two of
three are below it). A named well without `--min-months` months in the period is replaced by the nearest well of the bundle
that has them and is not yet used for the sub-region. The centre of a sub-region is the mean place of its named wells.

Rewrites the columns `lon,lat,limit_sd,warning_sd` of ZONES.csv (kept: the comments and `zone,body,wells,area_km2`).

Usage: uv run --project pipeline python -I pipeline/irrigation_zones.py ZONES.csv GW_BUNDLE [--first 1970] [--last 1997]
       [--min-months 180]
"""

import argparse
import csv
import io
import math
import pathlib
import statistics
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from ehyd_wells import number, read_series

# Share of the months below the warning level (as sim/upstream-godot/src/bin/export_well_limits.rs).
WARNING_SHARE = 0.1
COLUMNS = ["zone", "body", "wells", "area_km2", "lon", "lat", "limit_sd", "warning_sd"]


def depths(values: list[float]) -> tuple[float, float]:
    """Distance of the lowest value and of the lowest tenth below the mean, in standard deviations."""
    v = sorted(values)
    mean, sd = statistics.mean(v), statistics.pstdev(v)
    return (mean - v[0]) / sd, (mean - v[round(WARNING_SHARE * (len(v) - 1))]) / sd


def middle(wells: list[tuple[float, float]]) -> tuple[float, float]:
    """The well at whose limit two of three are below: the second smallest distance."""
    return sorted(wells)[len(wells) // 2]


def main() -> None:
    from pyproj import Transformer

    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("zones", type=pathlib.Path)
    parser.add_argument("bundle", type=pathlib.Path)
    parser.add_argument("--first", type=int, default=1970)
    parser.add_argument("--last", type=int, default=1997)
    parser.add_argument("--min-months", type=int, default=180)
    args = parser.parse_args()

    text = args.zones.read_text(encoding="utf-8").splitlines()
    comments = [line for line in text if line.startswith("#")]
    zones = list(csv.DictReader(line for line in text if not line.startswith("#")))
    place = {}
    stations = (args.bundle / "messstellen_gw.csv").read_text(encoding="latin-1").splitlines()
    for s in csv.DictReader(stations, delimiter=";"):
        try:
            place[s["hzbnr01"].strip()] = (number(s["xrkko09"]), number(s["yhkko10"]))
        except ValueError:
            continue
    named = {w for z in zones for w in z["wells"].split(";")}
    known: dict[str, tuple[float, float] | None] = {}

    def record(well: str) -> tuple[float, float] | None:
        if well not in known:
            path = args.bundle / f"Grundwasserstand-Monatsmittel/Grundwasserstand-Monatsmittel-{well}.csv"
            rows = read_series(path) if path.exists() else []
            values = [v for day, v in rows if args.first <= int(day[:4]) <= args.last]
            known[well] = depths(values) if len(values) >= args.min_months else None
        return known[well]

    def distance(a: str, b: str) -> float:
        return math.hypot(place[a][0] - place[b][0], place[a][1] - place[b][1])

    near = [w for w in place if min(distance(w, n) for n in named) < 10_000.0]
    to_degrees = Transformer.from_crs(31287, 4326, always_xy=True)
    for z in zones:
        wells = z["wells"].split(";")
        used, found = set(wells), []
        for w in wells:
            own = record(w)
            if own is None:
                stand_in = min((x for x in near if x not in used and record(x)), key=lambda x, w=w: distance(x, w))
                used.add(stand_in)
                own = record(stand_in)
                print(f"{z['zone']}: {w} has no record, {stand_in} at {distance(w, stand_in) / 1000:.1f} km stands in")
            found.append(own)
        limit, warning = middle(found)
        lon, lat = to_degrees.transform(statistics.mean(place[w][0] for w in wells),
                                        statistics.mean(place[w][1] for w in wells))
        z |= {"lon": f"{lon:.4f}", "lat": f"{lat:.4f}", "limit_sd": f"{limit:.3f}", "warning_sd": f"{min(warning, limit):.3f}"}
    out = io.StringIO()
    writer = csv.DictWriter(out, COLUMNS, lineterminator="\n")
    writer.writeheader()
    writer.writerows(zones)
    args.zones.write_text("\n".join(comments) + "\n" + out.getvalue(), encoding="utf-8")


if __name__ == "__main__":
    main()
