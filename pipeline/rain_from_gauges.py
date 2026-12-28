"""Corrects the daily rain of the units by the residuals of the rain gauges of eHYD (experiment, not a pipeline step).

Written for `docs/research/flood-peaks.md`, section 7 (form 54): the gridded rain misses floods that the gauges saw. The
form missed one criterion of its test, so no step of `build_country.py` calls this script and no package holds its result.

Method: station sums (07 to 07 h, the day of SPARTACUS) and the grid cell of the station, each divided by its own monthly mean;
their difference is interpolated to the units by optimal interpolation (Gandin 1965, Objective analysis of meteorological
fields) with an exponential correlation and an error share on the diagonal; it is added to the relative rain of the unit. The
mean of every unit and calendar month stays. The part of a day's rain that the forcing had moved to the next calendar
day is kept as a share, and so is the ratio of the homogenised to the raw rain. Only units with at least half their area in
the grid change, from the first year of the grid on.

Data: eHYD bundle `nlv` (rain, snow and air temperature; terms as for the discharge, CREDITS.md), never committed.

Usage: uv run --project pipeline python -I pipeline/rain_from_gauges.py UNITS GRIDDED NLV_ZIP FORCING OUT
  UNITS     units folder (labels.bin, labels.json, units.csv)
  GRIDDED   raw folder of export_spartacus.py --national
  FORCING   folder with forcing.bin, forcing-raw.bin (when homogenised), dates.txt, forcing.json; read only
  OUT       new forcing folder; must not be FORCING
"""

import argparse
import csv
import io
import json
import pathlib
import shutil
import zipfile

import numpy as np
from pyproj import Transformer
from scipy.linalg import cho_factor, cho_solve
from scipy.sparse import coo_matrix
from scipy.spatial import cKDTree

VARIABLES = 6
MIN_STATION_DAYS = 3650
MAX_CELL_DISTANCE_M = 1500.0
MIN_STATIONS = 30
MIN_UNIT_COVERAGE = 0.5
# Points of a unit over which the correlation with a station is averaged, m from its centroid.
UNIT_POINTS_M = (-3300.0, 0.0, 3300.0)


def number(text: str) -> float:
    return float(text.replace(",", "."))


def station_day(text: str) -> np.datetime64:
    """Start of the rain day of a line `dd.mm.yyyy 07:00:00`."""
    return np.datetime64(f"{text[6:10]}-{text[3:5]}-{text[:2]}")


def read_stations(archive: pathlib.Path, first: np.datetime64, days: int):
    """Daily sums (stations x days, NaN in gaps) and positions (EPSG:31287) of the stations of the bundle."""
    sums, places = [], []
    with zipfile.ZipFile(archive) as bundle:
        table = io.StringIO(bundle.read("messstellen_nlv.csv").decode("latin-1"))
        place = {r["hzbnr01"]: (number(r["xrkko08"]), number(r["yhkko09"])) for r in csv.DictReader(table, delimiter=";")}
        for name in sorted(n for n in bundle.namelist() if n.startswith("N-Tagessummen/")):
            hzb = name.rsplit("-", 1)[1].removesuffix(".csv")
            if hzb not in place:
                continue
            values, data = np.full(days, np.nan, "f4"), False
            for line in bundle.read(name).decode("latin-1").splitlines():
                if not data:
                    data = line.startswith("Werte:")
                    continue
                part = line.split(";")
                try:
                    value, day = number(part[1]), int((station_day(line) - first).astype(int))
                except (ValueError, IndexError):
                    continue  # a gap ("Lücke") or an empty line
                if 0 <= day < days:
                    values[day] = value
            if np.isfinite(values).sum() >= MIN_STATION_DAYS:
                sums.append(values)
                places.append(place[hzb])
    return np.array(sums), np.array(places)


def read_geosphere(folder: pathlib.Path, first: np.datetime64, days: int, min_days: int = MIN_STATION_DAYS):
    """Daily sums and positions (longitude, latitude) of the GeoSphere stations in `folder`: `stations.json`, the
    metadata of the resource klima-v2-1d, and CSV files `time,station,rr,substation` of its data (days from 07 h)."""
    place = {s["id"]: (s["lon"], s["lat"]) for s in json.loads((folder / "stations.json").read_text())["stations"]}
    values = {}
    for path in sorted(folder.glob("*.csv")):
        with path.open() as text:
            for row in csv.DictReader(text):
                if not row["rr"] or int(row["station"]) not in place:
                    continue
                day = int((np.datetime64(row["time"][:10]) - first).astype(int))
                if 0 <= day < days:
                    series = values.setdefault(int(row["station"]), np.full(days, np.nan, "f4"))
                    series[day] = max(float(row["rr"]), 0.0)  # -1: a trace
    keep = [k for k, v in sorted(values.items()) if np.isfinite(v).sum() >= min_days]
    return np.array([values[k] for k in keep]).reshape(-1, days), np.array([place[k] for k in keep]).reshape(-1, 2)


def monthly_mean(values: np.ndarray, valid: np.ndarray, month: np.ndarray) -> np.ndarray:
    """Mean per row and calendar month over the valid days, smoothed over three months."""
    m = np.array([np.where(valid & (month == k), values, 0).sum(1) / np.maximum((valid & (month == k)).sum(1), 1)
                  for k in range(12)])
    return ((np.roll(m, 1, 0) + m + np.roll(m, -1, 0)) / 3).T


def drop_doubtful_years(residual, station, grid, year) -> int:
    """Drops the years of a station that follow the grid better a day earlier or later, or hardly (below 0.4)."""
    dropped = 0
    for y in np.unique(year):
        days = np.flatnonzero(year == y)[2:-2]
        for i in range(len(station)):
            ok = np.isfinite(station[i, days])
            if ok.sum() < 100:
                continue
            with np.errstate(invalid="ignore", divide="ignore"):
                r = [np.corrcoef(station[i, days][ok], grid[i, days + lag][ok])[0, 1] for lag in (0, 1, -1)]
            if not r[0] > max(r[1:]) or r[0] < 0.4:
                residual[i, year == y] = np.nan
                dropped += 1
    return dropped


def interpolate(residual: np.ndarray, between: np.ndarray, to_units: np.ndarray, wet: np.ndarray, error: float):
    """Optimal interpolation of every wet day's residuals (stations x days) to the units."""
    out, last, factor = np.zeros((len(to_units), residual.shape[1])), None, None
    for d in np.flatnonzero(wet):
        have = np.flatnonzero(np.isfinite(residual[:, d]))
        if len(have) < MIN_STATIONS:
            continue
        if last is None or not np.array_equal(have, last):
            factor, last = cho_factor(between[np.ix_(have, have)] + error * np.eye(len(have))), have
        out[:, d] = to_units[:, have] @ cho_solve(factor, residual[have, d].astype(float))
    return out


def move_to_calendar_days(new: np.ndarray, old: np.ndarray, moved: np.ndarray) -> np.ndarray:
    """Rain days `new` to calendar days with the shares by which the forcing had turned `old` into `moved`."""
    out = np.empty_like(new)
    old_carry, carry = np.zeros(len(new)), np.zeros(len(new))
    for d in range(new.shape[1]):
        late = np.clip(old[:, d] + old_carry - moved[:, d], 0, old[:, d])
        # 7 of 24 hours where the old rain gives no share.
        share = np.where(old[:, d] > 0.05, late / np.maximum(old[:, d], 1e-9), 7 / 24)
        out[:, d] = (1 - share) * new[:, d] + carry
        carry, old_carry = share * new[:, d], late
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ("units", "gridded", "nlv_zip", "forcing", "out"):
        ap.add_argument(name, type=pathlib.Path)
    ap.add_argument("--correlation-km", type=float, default=25.0)
    ap.add_argument("--error-share", type=float, default=0.15)
    ap.add_argument("--geosphere", type=pathlib.Path, help="folder with daily sums of the GeoSphere stations (CC BY 4.0)")
    args = ap.parse_args()
    if args.out.resolve() == args.forcing.resolve():
        raise SystemExit("OUT must not be FORCING")

    about = json.loads((args.forcing / "forcing.json").read_text())
    raw_file = args.forcing / "forcing-raw.bin"
    if about.get("homogenisation") and not raw_file.exists():
        raise SystemExit(f"{raw_file} is missing, but the forcing is homogenised")

    header = json.loads((args.units / "labels.json").read_text())
    grid = json.loads((args.gridded / "spartacus.json").read_text())
    cells, years = grid["nx"], grid["years"]
    label = np.fromfile(args.units / "labels.bin", "<u4")
    index = np.fromfile(args.gridded / "index.bin", "<u4")
    units = len((args.units / "units.csv").read_text().splitlines()) - 1
    x0, size, _, y0, _, _ = header["transform"]
    row, col = np.divmod(np.arange(label.size), header["cols"])

    def centroid(group, inside, n):
        count = np.bincount(group[inside], minlength=n)
        mean = [np.bincount(group[inside], v[inside] + 0.5, n) / count.clip(1) for v in (col, row)]
        return np.c_[x0 + size * mean[0], y0 - size * mean[1]], count

    cell_xy, cell_count = centroid(index, index < cells, cells)
    unit_xy, unit_count = centroid(label, label < units, units)

    first = np.datetime64(f"{years[0]}-01-01")
    day = np.arange(first, np.datetime64(f"{years[-1] + 1}-01-01"))
    month, year = day.astype("datetime64[M]").astype(int) % 12, day.astype("datetime64[Y]").astype(int) + 1970
    station, place = read_stations(args.nlv_zip, first, len(day))
    place = np.c_[Transformer.from_crs(31287, header["crs"], always_xy=True).transform(place[:, 0], place[:, 1])]
    if args.geosphere:
        more, at = read_geosphere(args.geosphere, first, len(day))
        at = np.c_[Transformer.from_crs(4326, header["crs"], always_xy=True).transform(at[:, 0], at[:, 1])]
        station, place = np.r_[station, more], np.r_[place, at]
    used = np.flatnonzero(cell_count > 0)
    distance, nearest = cKDTree(cell_xy[used]).query(place)
    near = distance <= MAX_CELL_DISTANCE_M
    station, place, cell = station[near], place[near], used[nearest[near]]

    # The grid at the stations and its mean over the units (every cell of the terrain grid weighs the same).
    both = (index < cells) & (label < units)
    weight = coo_matrix((np.ones(both.sum()), (label[both], index[both])), (units, cells)).tocsr()
    at_station, at_unit = np.zeros(station.shape, "f4"), np.zeros((units, len(day)), "f4")
    for y in years:
        rain = np.fromfile(args.gridded / f"{y}/RR.bin", "<f4").reshape(-1, cells)
        valid = np.isfinite(rain[0])
        w = weight.multiply(valid[None, :]).tocsr()
        inside = np.asarray(w.sum(1)).ravel()
        days = np.flatnonzero(year == y)
        at_unit[:, days] = (w @ np.nan_to_num(rain).T) / inside.clip(1)[:, None]
        at_station[:, days] = np.nan_to_num(rain[:, cell].T)
    take = np.flatnonzero(inside / unit_count.clip(1) >= MIN_UNIT_COVERAGE)
    old = at_unit[take].astype(float)

    known = np.isfinite(station)
    sums = np.nan_to_num(station)
    mean_station = np.maximum(monthly_mean(sums, known, month), 0.3)
    mean_grid = np.maximum(monthly_mean(at_station, known, month), 0.3)
    residual = np.where(known, sums / mean_station[:, month] - at_station / mean_grid[:, month], np.nan)
    dropped = drop_doubtful_years(residual, station, at_station, year)

    def correlation(a, b):
        return np.exp(-np.hypot(*(a[:, None] - b[None]).transpose(2, 0, 1)) / 1e3 / args.correlation_km)

    to_units = np.mean([correlation(unit_xy[take] + [dx, dy], place) for dx in UNIT_POINTS_M for dy in UNIT_POINTS_M], 0)
    change = interpolate(residual, correlation(place, place), to_units, old.max(0) >= 0.5, args.error_share)
    new = np.maximum(old + change * monthly_mean(old, np.ones(old.shape, bool), month)[:, month], 0)
    new[(old < 0.05) & (new < 1)] = 0
    for k in range(12):
        q = month == k
        new[:, q] *= (old[:, q].mean(1) / new[:, q].mean(1).clip(1e-6))[:, None]

    dates = (args.forcing / "dates.txt").read_text().split()
    start = dates.index(str(first))
    shape = (len(dates), units, VARIABLES)
    final = np.memmap(args.forcing / "forcing.bin", "<f4", "r", shape=shape)[start:, take, 0].astype(float).T
    raw = np.memmap(raw_file, "<f4", "r", shape=shape)[start:, take, 0].astype(float).T if raw_file.exists() else final
    new = move_to_calendar_days(new, old, raw)
    new *= np.where(raw > 0.01, final / np.maximum(raw, 0.01), 1.0).clip(0.3, 3)

    args.out.mkdir(parents=True, exist_ok=True)
    shutil.copy(args.forcing / "dates.txt", args.out / "dates.txt")
    about["rain_gauges"] = {"stations": len(station), "correlation_km": args.correlation_km,
                            "error_share": args.error_share, "station_years_dropped": dropped, "units": len(take)}
    (args.out / "forcing.json").write_text(json.dumps(about, indent=1))
    shutil.copyfile(args.forcing / "forcing.bin", args.out / "forcing.bin")
    out = np.memmap(args.out / "forcing.bin", "<f4", "r+", shape=shape)
    block = np.array(out[start:, :, 0])
    block[:, take] = new.T
    out[start:, :, 0] = block
    out.flush()
    print(f"{len(station)} stations, {dropped} station years dropped, {len(take)} units; "
          f"mean rain {raw.mean():.4f} to {new.mean():.4f} mm a day")


if __name__ == "__main__":
    main()
