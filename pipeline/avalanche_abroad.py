"""Weather and release terrain of Norwegian squares and of road lines in British Columbia, in the form of the avalanche model. Tests only.

Inputs, protocol and sources: docs/research/avalanche.md, section 32. No record of avalanches or closures is read here. The model then runs with
`avalanche_hindcast <OUT>/pkg <OUT>/tab --region <OUT>/region --means <OUT>/m.f32`.

Usage: uv run --project pipeline python -I pipeline/avalanche_abroad.py norway south|middle|north
       uv run --project pipeline python -I pipeline/avalanche_abroad.py bc daymet|node FOLDER
"""

from __future__ import annotations

import json
import shutil
import sys
from pathlib import Path

import numpy as np
import pandas as pd
import rasterio
import xarray as xr
from pyproj import Transformer
from rasterio.transform import from_origin
from rasterio.warp import Resampling, reproject
from scipy.ndimage import distance_transform_edt, uniform_filter

ROOT = Path(__file__).resolve().parent.parent
LOGS = ROOT / "data/logs/avalanche"
BASE = ROOT / "data/processed/austria/avalanche-2026/package"  # days and form of the package
CORRECTION = 1.2836  # the model multiplies snowfall with it; these inputs are corrected or modelled already
WIND_2M = 0.748  # wind at 2 m against 10 m, as in the package
CELL_M = 100.0
MARGIN = 30  # cells around a place, for the mean of the surroundings
SPLIT = {"south": (0, 690), "middle": (690, 740), "north": (740, 9999)}  # northing of the squares, 10 km, EPSG:25833


def treeline(country: str, lat: float) -> float:
    """Height of the tree line, m: Norway 1,100 m at 61 degrees and 400 m at 70, British Columbia 2,200 m at 49 and 110 m less a degree."""
    return min(1100.0, 1100 - 78 * (lat - 61)) if country == "norway" else 2200 - 110 * (lat - 49)


def edges(country: str, lat: float) -> list[float]:
    """Lower edges of the bands. In the Alps they are 1,000 to 2,500 m with a tree line of 2,000 m; here they keep their distance to it."""
    return [max(200.0, treeline(country, lat) + d) for d in (-1000, -500, 0, 500)]


def node_days(folder: Path, days: pd.DatetimeIndex, shift_h: int = 0) -> tuple[float, pd.DataFrame, np.ndarray]:
    """Height of a reanalysis node, its days (rain from 7 to 7 h, the rest from 0 to 24 h) and the shares of the drifting wind by sector.
    `shift_h`: hours from UTC to the clock of the place."""
    q = xr.merge([xr.open_dataset(f) for f in folder.glob("*.nc")], compat="override").to_dataframe()
    q = q[~q.index.duplicated()].sort_index()
    q.index = q.index + pd.Timedelta(hours=shift_h)
    if q.t2m.isna().mean() > 0.01:
        return 0.0, pd.DataFrame(), np.zeros(8)
    q = q.interpolate(limit_direction="both")
    t, d = q.t2m - 273.15, q.d2m - 273.15
    vapour = 0.6108 * np.exp(17.27 * d / (d + 237.3))
    seven = (q.index - pd.Timedelta("7h") - pd.Timedelta("1min")).normalize()
    zero = (q.index - pd.Timedelta("1min")).normalize()
    speed = np.hypot(q.u10, q.v10)
    out = pd.DataFrame({"p": q.tp.clip(lower=0).groupby(seven).sum() * 1000, "lo": t.groupby(zero).min(), "hi": t.groupby(zero).max(),
                        "e": vapour.groupby(zero).mean(), "r": q.ssrd.clip(lower=0).groupby(zero).sum() / 1e6,
                        "u": speed.groupby(zero).mean() * WIND_2M}).reindex(days)  # fmt: skip
    out = out.apply(lambda c: c.fillna(c.groupby(days.day_of_year).transform("mean")))
    cold = q.index.month.isin([11, 12, 1, 2, 3, 4])
    sector = (((np.degrees(np.arctan2(-q.u10, -q.v10)) % 360 + 22.5) // 45) % 8).astype(int)
    rose = np.bincount(sector[cold], np.exp(1.3 * 4.04) * speed[cold] ** 4.04, 8)
    height = 44330.8 * (1 - (q.sp.mean() / 101325) ** 0.190263)
    return float(height), out, rose / rose.sum()


def terrain(crs: str, tiles: list[Path], x0: float, y1: float, nx: int, ny: int) -> np.ndarray:
    """Heights on a grid of 100 m."""
    out = np.full((ny, nx), np.nan, "f4")
    grid = from_origin(x0, y1, CELL_M, CELL_M)
    west, south, east, north = rasterio.warp.transform_bounds(crs, 4326, x0, y1 - ny * CELL_M, x0 + nx * CELL_M, y1)
    for f in tiles:
        a, b = int(f.name.split("_")[4][1:]), int(f.name.split("_")[6][1:]) * (1 if f.name.split("_")[6][0] == "E" else -1)
        if b + 1 < west or b > east or a + 1 < south or a > north:
            continue
        part = np.full(out.shape, np.nan, "f4")
        with rasterio.open(f) as src:
            reproject(rasterio.band(src, 1), part, dst_transform=grid, dst_crs=crs, resampling=Resampling.bilinear, dst_nodata=np.nan)
        out = np.where(np.isfinite(part), part, out)
    return np.nan_to_num(out)


def cells_of(unit: int, z: np.ndarray, inside: np.ndarray, low: list[float]) -> list[list[float]]:
    """Rows of cells.csv: release terrain of 28 to 55 degrees by band and aspect, and the wind on crests against the free wind."""
    gy, gx = np.gradient(z, CELL_M)
    slope = np.degrees(np.arctan(np.hypot(gx, gy)))
    release = (slope >= 28) & (slope <= 55) & (z >= low[0]) & inside
    aspect = (((np.degrees(np.arctan2(-gx, gy)) % 360) + 45) // 90).astype(int) % 4
    top = [*low[1:], 9999.0]
    above = z - uniform_filter(z, 43)
    rows = []
    for k in range(4):
        band = (z >= low[k]) & (z < top[k]) & inside
        part = band & release
        if part.sum() > 20:
            crest = np.exp(1.30 + 1.15 * np.clip(np.quantile(above[band], 0.9) / 1000, -0.7, 0.7))
            height = low[k] + (min(top[k] - low[k], 500.0) / 2 if k < 3 else 200.0)
            rows.append([unit, k, round(height), round(float(crest), 3), *[round(float((part & (aspect == a)).sum()) * 0.01, 2) for a in range(4)]])
    return rows


def write(out: Path, forcing: np.ndarray, height: np.ndarray, latitude: np.ndarray, cells: list, group: list[str], roses: np.ndarray, solar_h: float) -> None:
    """Package, tables and region files; units from 0 on, the other units of the package stay without terrain."""
    days, n = forcing.shape[:2]
    assert np.isfinite(forcing).all()
    for name in ("pkg", "tab", "region"):
        shutil.rmtree(out / name, ignore_errors=True)
        (out / name).mkdir(parents=True)
    own = ("forcing.f32", "units.csv", "unit_attributes.csv")
    for f in BASE.iterdir():
        if f.name not in own:
            (out / "pkg" / f.name).symlink_to(f.resolve())
    x = np.fromfile(BASE / "forcing.f32", "<f4").reshape(days, -1, 6)
    x[:, :n] = forcing
    x.tofile(out / "pkg/forcing.f32")
    a = pd.read_csv(BASE / "units.csv")
    a["mean_elevation_m"] = a.mean_elevation_m.astype(float)
    a.loc[: n - 1, "mean_elevation_m"] = height.round(1)
    a.to_csv(out / "pkg/units.csv", index=False)
    b = pd.read_csv(BASE / "unit_attributes.csv")
    b.loc[: n - 1, "latitude_deg"] = latitude
    b.to_csv(out / "pkg/unit_attributes.csv", index=False)
    text = "\n".join(",".join(str(v) for v in r) for r in cells)
    (out / "tab/cells.csv").write_text(f"unit,band,height_m,crest_wind,north_km2,east_km2,south_km2,west_km2\n{text}\n")
    names = sorted({group[r[0]] for r in cells})
    (out / "tab/regions.csv").write_text("region,id\n" + "".join(f"{i},{g}\n" for i, g in enumerate(names)))
    rows = sorted((names.index(group[r[0]]), r[0], r[1], round(sum(r[4:]), 2)) for r in cells)
    (out / "tab/region_cells.csv").write_text("region,unit,band,km2\n" + "".join(",".join(map(str, r)) + "\n" for r in rows))
    head = (ROOT / "data/export/austria/avalanche/wind_rose.csv").read_text().split("\n", 1)[0]
    share = np.full((len(a), 8), 0.125)
    share[:n] = roses
    (out / "tab/wind_rose.csv").write_text(head + "\n" + "".join(f"{i}," + ",".join(f"{v:.4f}" for v in r) + "\n" for i, r in enumerate(share)))
    for f in (ROOT / "regions/austria").glob("avalanche*"):
        shutil.copy(f, out / "region" / f.name)
    file = out / "region/avalanche.toml"
    text = file.read_text()
    assert "solar_offset_h = 0.8\n" in text
    file.write_text(text.replace("solar_offset_h = 0.8\n", f"solar_offset_h = {solar_h:.2f}\n"))
    print(f"{out}: {n} places, {len({r[0] for r in cells})} with terrain, {sum(sum(r[4:]) for r in cells):.0f} km2, {len(names)} groups")


def usual_wind() -> float:
    """Mean winter wind of the Austrian units with release terrain; the drift of the model was fitted at this level."""
    days = pd.to_datetime((BASE / "dates.txt").read_text().split())
    units = pd.read_csv(ROOT / "data/export/austria/avalanche/cells.csv").unit.unique()
    x = np.memmap(BASE / "forcing.f32", "<f4", "r").reshape(len(days), -1, 6)
    return float(x[np.isin(days.month, [11, 12, 1, 2, 3, 4])][:, units, 5].mean())


def place_nodes(folder: Path, lonlat: np.ndarray, days: pd.DatetimeIndex, shift_h: int = 0) -> tuple[np.ndarray, dict]:
    """Nearest node of every place, and the days of the nodes with the wind drawn to the Austrian level."""
    nodes = sorted(f for f in folder.iterdir() if f.is_dir() and not f.name.endswith(".part"))
    at = np.array([[float(v) for v in f.name.split("_")] for f in nodes])
    d = np.hypot(at[None, :, 0] - lonlat[:, None, 1], (at[None, :, 1] - lonlat[:, None, 0]) * np.cos(np.radians(lonlat[:, None, 1])))
    wind, cold, data = usual_wind(), np.isin(days.month, [11, 12, 1, 2, 3, 4]), {}
    for k in range(len(nodes)):
        height, q, rose = node_days(nodes[k], days, shift_h)
        if q.empty:
            print("node in the sea", nodes[k].name)
            d[:, k] = np.inf
            continue
        q["u"] *= wind / q.u[cold].mean()
        data[k] = (height, q, rose)
    near = d.argmin(1)
    out = {k: data[k] for k in np.unique(near)}
    print("nodes", len(out), "largest distance, degrees", round(float(d.min(1).max()), 2))
    return near, out


def norway(part: str) -> None:
    src = LOGS / "no"
    squares = json.loads((src / "squares.json").read_text())
    keep = [i for i, (_, b) in enumerate(squares) if SPLIT[part][0] <= b < SPLIT[part][1]]
    lonlat = np.load(src / "lonlat.npy")[keep]
    days = pd.to_datetime((BASE / "dates.txt").read_text().split())
    near, nodes = place_nodes(src / "era5", lonlat, days)
    grid = np.concatenate([np.load(src / f"senorge/{y}.npy")[:, keep] for y in range(1993, 2027)])
    dates = pd.DatetimeIndex(np.concatenate([pd.date_range(f"{y}-01-01", periods=len(np.load(src / f"senorge/{y}.npy", mmap_mode="r"))) for y in range(1993, 2027)]))
    at = dates.get_indexer(days)
    rain_at = dates.get_indexer(days + pd.Timedelta("1D"))  # the rain of a day is stamped at its end, 6 UTC of the next day
    tiles = sorted((src / "raw/copernicus-dem/glo90").glob("*.tif"))
    forcing = np.zeros((len(days), len(keep), 6), "f4")
    height, cells, group = np.zeros(len(keep)), [], []
    for u, i in enumerate(keep):
        a, b = squares[i]
        z = terrain("EPSG:25833", tiles, a * 1e4 - MARGIN * 100, (b + 1) * 1e4 + MARGIN * 100, 100 + 2 * MARGIN, 100 + 2 * MARGIN)
        inside = np.zeros(z.shape, bool)
        inside[MARGIN:-MARGIN, MARGIN:-MARGIN] = True
        cells += cells_of(u, z, inside, edges("norway", lonlat[u, 1]))
        node_height, q, _ = nodes[near[u]]
        # Temperature comes from the grid points at 2.5 or 7.5 km: height of these points.
        points = z[[z.shape[0] - MARGIN - 25, MARGIN + 25]][:, [MARGIN + 25, z.shape[1] - MARGIN - 25]]
        height[u] = points.mean()
        w = q[["lo", "hi", "e", "r", "u"]].to_numpy()
        lapse = -0.0055 * (height[u] - node_height)
        rain = np.where(rain_at >= 0, grid[rain_at, u, 0], np.nan)
        low, high = (np.where(at >= 0, grid[at, u, k], np.nan) for k in (1, 2))
        forcing[:, u, 0] = np.where(np.isfinite(rain), rain, q.p) / CORRECTION
        both = np.isfinite(low) & np.isfinite(high) & (high >= low)
        forcing[:, u, 1] = np.where(both, low, w[:, 0] + lapse)
        forcing[:, u, 2] = np.where(both, high, w[:, 1] + lapse)
        forcing[:, u, 3:] = w[:, 2:]
        group.append(f"NO-{a // 5}-{b // 5}")
    roses = np.stack([nodes[k][2] for k in near])
    write(src / part, forcing, height, lonlat[:, 1], cells, group, roses, float(lonlat[:, 0].mean()) / 15)
    cold = np.isin(days.month, [11, 12, 1, 2, 3, 4])
    print("rain and snow November to April, mm a winter", round(float(forcing[cold][:, :, 0].sum(0).mean()) / 33), "temperature", round(float(forcing[cold][:, :, 1:3].mean()), 1))
    pd.DataFrame({"unit": range(len(keep)), "x": [squares[i][0] for i in keep], "y": [squares[i][1] for i in keep]}).to_csv(src / part / "squares.csv", index=False)


def daymet(line: int, days: pd.DatetimeIndex) -> tuple[float, pd.DataFrame]:
    """Daymet V4 at five exposed points of a line: mean height and days (1993 to 2024). Gauges without a correction for the wind, as in Austria."""
    parts, heights = [], []
    for f in sorted((LOGS / "bc/daymet").glob(f"{line:02d}_*.csv")):
        q = pd.read_csv(f, skiprows=6)
        q.columns = ["year", "yday", "p", "hi", "lo"]
        heights.append(float(f.read_text()[:400].split("Elevation: ")[1].split()[0]))
        parts.append(q.set_index(pd.to_datetime(q.year.astype(str), format="%Y") + pd.to_timedelta(q.yday - 1, unit="D"))[["p", "lo", "hi"]])
    return float(np.mean(heights)), (sum(parts) / len(parts)).reindex(days)


def british_columbia(grid: bool, folder: str) -> None:
    """`grid`: precipitation and temperature of Daymet, else of the reanalysis alone."""
    src = LOGS / "bc"
    lines = pd.read_csv(src / "lines.csv", dtype={"hwy": str})
    lonlat = lines[["lon", "lat"]].to_numpy()
    days = pd.to_datetime((BASE / "dates.txt").read_text().split())
    near, nodes = place_nodes(src / "era5", lonlat, days, -8)
    points = np.load(src / "points.npz")
    tiles = sorted((src / "raw/copernicus-dem/glo90").glob("*.tif"))
    forcing = np.zeros((len(days), len(lines), 6), "f4")
    height, cells, group = np.zeros(len(lines)), [], []
    to = Transformer.from_crs(4326, 3005, always_xy=True)
    same = []
    for u, line in enumerate(lines.itertuples()):
        x, y = to.transform(points["lon"][points["line"] == u], points["lat"][points["line"] == u])
        x0, y1 = x.min() // 100 * 100 - 6000, y.max() // 100 * 100 + 6000
        nx, ny = int((x.max() - x0) / 100) + 60, int((y1 - y.min()) / 100) + 60
        z = terrain("EPSG:3005", tiles, x0, y1, nx, ny)
        road = np.zeros(z.shape, bool)
        road[((y1 - y) / 100).astype(int), ((x - x0) / 100).astype(int)] = True
        # Release terrain within 3 km of an exposed point.
        cells += cells_of(u, z, distance_transform_edt(~road) <= 30, edges("bc", line.lat))
        node_height, q, _ = nodes[near[u]]
        height[u] = node_height
        forcing[:, u] = q.to_numpy()
        forcing[:, u, 0] /= CORRECTION
        if grid:
            height[u], d = daymet(u, days)
            lapse = -0.0055 * (height[u] - node_height)
            has = np.isfinite(d.to_numpy()).all(1)
            same.append([d.p.shift(k).corr(q.p) for k in (-1, 0, 1)])
            forcing[:, u, 1:3] += lapse
            forcing[has, u, :3] = d[has].to_numpy()
        group.append(f"BC-{u:02d}")
    if grid:
        print("correlation of the days with the reanalysis, Daymet a day earlier, the same day, a day later", np.mean(same, 0).round(3))
    write(LOGS / folder, forcing, height, lonlat[:, 1], cells, group, np.stack([nodes[k][2] for k in near]), float(lonlat[:, 0].mean()) / 15 + 8)


if __name__ == "__main__":
    if sys.argv[1] == "norway":
        norway(sys.argv[2])
    else:
        british_columbia(sys.argv[2] == "daymet", sys.argv[3])
