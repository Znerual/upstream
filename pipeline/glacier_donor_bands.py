"""Band table of a glacier donor catchment with the country's precipitation factors and held geometry.

The country model multiplies the precipitation on every glacier by a factor fitted to a later inventory and holds
the surveyed geometry until the survey (docs/modules/snow-glacier.md, "Start geometry"). The glacier donor has to be
calibrated on the same glaciers, otherwise its soil and melt parameters stand for the missing glacier water. This script
copies the factor of every outline (one value per outline, the same number in both tables) from the fitted country table
(step `glacier_balance` of build_country.py) to the start bands of the catchment and writes the year of the survey
beside them. Outlines too small for the country grid take the factor that the small outlines of their mountain group
share (`--group-divisor`, the value of `[glaciers] balance_group_divisor` of the country table). The calibration reads
the result with `--set glacier_bands=<OUT_DIR>/glacier-bands.csv`. The fit depends on the donor and the donor on the
fit, so both are repeated (docs/modules/calibration.md, "Glacier donor").

Usage: uv run --project pipeline python -I pipeline/glacier_donor_bands.py CATCHMENT_BANDS COUNTRY_BANDS OUT_DIR
       [--group-divisor 1000]
"""

import argparse
import csv
import json
import pathlib


def factors(rows: list[dict]) -> dict[str, float]:
    """Factor of every outline of a fitted country table; an outline with two values is an error."""
    out: dict[str, float] = {}
    for r in rows:
        value = float(r["precipitation_factor"])
        if out.setdefault(r["glacier"], value) != value:
            raise ValueError(f"outline {r['glacier']} has more than one precipitation factor")
    return out


def with_factors(bands: list[dict], factor: dict[str, float], groups: dict[str, float], divisor: int) -> list[dict]:
    """The catchment's bands with the column `precipitation_factor`: the outline's own, else that of the small outlines
    of its mountain group (`groups`, names as build_country.py writes them)."""
    def of(outline: str) -> float:
        if outline in factor:
            return factor[outline]
        group = f"group-{int(outline) // divisor}-small"
        if group not in groups:
            raise ValueError(f"outline {outline}: no factor in the country table, no group {group}")
        return groups[group]
    return [{**r, "precipitation_factor": f"{of(r['glacier']):.4f}"} for r in bands]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("catchment", type=pathlib.Path)
    parser.add_argument("country", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--group-divisor", type=int, default=1000)
    args = parser.parse_args()
    with open(args.country, newline="") as handle:
        factor = factors(list(csv.DictReader(handle)))
    with open(args.country.parent / "precipitation-factors.csv", newline="") as handle:
        groups = {r["group"]: float(r["precipitation_factor"]) for r in csv.DictReader(handle)}
    with open(args.catchment, newline="") as handle:
        rows = with_factors(list(csv.DictReader(handle)), factor, groups, args.group_divisor)
    args.out.mkdir(parents=True, exist_ok=True)
    with open(args.out / "glacier-bands.csv", "w", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=list(rows[0]), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    meta = json.loads((args.catchment.parent / "glaciers.json").read_text())
    country = json.loads((args.country.parent / "glaciers.json").read_text())
    for key in ("geometry_held_until", "balance_inventory"):
        if key in country:
            meta[key] = country[key]
    (args.out / "glaciers.json").write_text(json.dumps(meta, indent=1))
    area = sum(float(r["area_km2"]) for r in rows)
    mean = sum(float(r["area_km2"]) * float(r["precipitation_factor"]) for r in rows) / area
    print(f"{len({r['glacier'] for r in rows})} outlines, {area:.1f} km2, mean factor {mean:.3f}; wrote {args.out}")


if __name__ == "__main__":
    main()
