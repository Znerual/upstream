"""Converts the raw data of the transport links into the inputs of `upstream-cli transport build` (docs/research/transport.md, 9 to 11).

Paths: every link of `regions/<country>/transport.toml` at home is the fastest (road) or shortest (railway) path between two nodes in the
main network of the GIP (CC BY 4.0, Datenquelle: gip.gv.at). A path gives km, hours, climb, km of motorway and, by unit of the game
package, the km in the open, the same weighted by the slopes above for debris flows, and the km in the flood maps by return period. Tunnels are the parts marked as below ground and those where
a line of the steepest usual grade lies deeper than the cover. Links abroad are great circles times the median detour factor of the links at home.
The tonnes of the statistics are only selected and renamed here; the freight model is in Rust (sim/upstream-game/src/economy2/transport/build.rs).

Output (OUT/): nodes.csv, links.csv, link_units.csv, road_regions.csv, road_distance.csv, rail_groups.csv, rail_partners.csv,
rail_transit.csv, trade.csv.

Usage:
  uv run --project pipeline python -I pipeline/transport_tables.py COUNTRY --package DIR --out DIR [--raw DIR] [--flood DIR] [--dem FILE]
(--package: the game package with terrain.json and unit.u16; --raw: root of the folders of transport_download.py, default data/raw;
--flood: the JRC flood maps, default data/raw/jrc-flood-hazard; --dem: elevation model in ETRS89-LAEA,
default data/processed/COUNTRY/dem.tif.)
"""

import argparse
import itertools
import json
import math
import pathlib
import tomllib

import geopandas as gpd
import numpy as np
import pandas as pd
import rasterio
from pyproj import Transformer
from scipy.ndimage import maximum_filter
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components, dijkstra

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "data" / "raw"
NO_UNIT = 65535
RAIL_BIT, LORRY_BIT = 16, 4
IN_USE = 5
# Codes of partners in the statistics that are sums or no single country have more than two letters.
COUNTRY_CODE = 2


def eurostat(raw: pathlib.Path, table: str, year: int) -> pd.DataFrame:
    """The thousand tonnes of a table in a year; confidential cells are missing."""
    t = pd.read_csv(raw / "transport-eurostat" / f"{table}.csv", low_memory=False)
    return t[(t.TIME_PERIOD == year) & (t.unit == "THS_T")].dropna(subset=["OBS_VALUE"])


def group_number(code: str) -> int | None:
    """Number of a group of goods (NST 2007): GT01 is 1; sums and unknown codes are None."""
    return int(code[2:]) if code[:2] == "GT" and code[2:].isdigit() else None


def road_regions(loaded: pd.DataFrame, unloaded: pd.DataFrame) -> pd.DataFrame:
    """Tonnes loaded and unloaded by region and group."""
    sides = []
    for name, t in (("loaded_kt", loaded), ("unloaded_kt", unloaded)):
        t = t.assign(group=t.nst07.map(group_number)).dropna(subset=["group"])
        sides.append(t.set_index(["geo", "group"]).OBS_VALUE.rename(name))
    out = pd.concat(sides, axis=1).fillna(0.0).reset_index().rename(columns={"geo": "region"})
    return out.astype({"group": int}).sort_values(["region", "group"])


def road_distance(t: pd.DataFrame) -> pd.DataFrame:
    """Tonnes by group: in all, over trips below 50 km and from 150 km."""
    t = t[t.tra_type == "TOTAL"].assign(group=t.nst07.map(group_number)).dropna(subset=["group"])
    p = t.pivot_table(index="group", columns="distance", values="OBS_VALUE", aggfunc="sum").fillna(0.0)
    out = pd.DataFrame({"total_kt": p["TOTAL"], "below_50_kt": p["KM_LT50"], "from_150_kt": p["KM150-499"] + p["KM_GE500"]})
    return out.reset_index().astype({"group": int})


def rail_partners(inbound: pd.DataFrame, outbound: pd.DataFrame, aliases: dict[str, str]) -> pd.DataFrame:
    """Tonnes from and to every partner country by rail."""
    sides = []
    for name, t, column in (("inbound_kt", inbound, "c_load"), ("outbound_kt", outbound, "c_unload")):
        t = t[t[column].str.len() == COUNTRY_CODE]
        sides.append(t.OBS_VALUE.groupby(t[column].replace(aliases)).sum().rename(name))
    return pd.concat(sides, axis=1).fillna(0.0).rename_axis("country").reset_index()


def rail_transit(t: pd.DataFrame, aliases: dict[str, str]) -> pd.DataFrame:
    t = t[(t.c_load.str.len() == COUNTRY_CODE) & (t.c_unload.str.len() == COUNTRY_CODE)]
    a, b = t.c_load.replace(aliases), t.c_unload.replace(aliases)
    out = t.assign(**{"from": a, "to": b}).groupby(["from", "to"]).OBS_VALUE.sum().rename("kt").reset_index()
    return out[out["from"] != out["to"]]


def trade(t: pd.DataFrame) -> pd.DataFrame:
    """Trade between two countries, thousand t: the larger of what the sender and the receiver report. Flow 1 is an import."""
    exports = t.flow == 2
    out = pd.DataFrame({"from": t.reporter.where(exports, t.partner), "to": t.partner.where(exports, t.reporter), "kt": t.OBS_VALUE / 1e4})
    return out.groupby(["from", "to"]).kt.max().reset_index()


def tunnels(z: np.ndarray, km: np.ndarray, below: np.ndarray, grade: float, cover_m: float) -> tuple[np.ndarray, np.ndarray]:
    """Pieces of a path in tunnels and the height of the line at its points: the lowest line over the ground that keeps the grade."""
    at = np.concatenate([[0.0], np.cumsum(km) * 1000.0])
    line = np.array([(z + grade * np.abs(at - x)).min() for x in at])
    deep = z > line + cover_m
    return below | deep[:-1] | deep[1:], line


def ruggedness(z: np.ndarray, cell_m: float, radius_m: float) -> np.ndarray:
    """Height of the highest cell within the radius over each cell, by the root of the area of the circle (after Melton 1965)."""
    r = round(radius_m / cell_m)
    y, x = np.mgrid[-r:r + 1, -r:r + 1]
    return (maximum_filter(z, footprint=y**2 + x**2 <= r * r) - z) / math.sqrt(math.pi * radius_m**2)


class Slopes:
    """Height of a point and factor of the debris flows from the slopes above it; `dem` is the elevation model of the country."""

    def __init__(self, dem: pathlib.Path, paths: dict):
        with rasterio.open(dem) as grid:
            z = grid.read(1).astype(float)
            self.to_cell, cell_m = ~grid.transform, grid.res[0]
            z[~np.isfinite(z) | (z == grid.nodata)] = -1e4
        self.z = z
        self.factor = np.array(paths["ruggedness_factors"])[
            np.digitize(ruggedness(z, cell_m, paths["ruggedness_radius_m"]), paths["ruggedness_limits"])]

    def at(self, x: np.ndarray, y: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
        col, row = self.to_cell * (x, y)
        rows, cols = self.factor.shape
        cell = np.clip(np.floor(row).astype(int), 0, rows - 1), np.clip(np.floor(col).astype(int), 0, cols - 1)
        return self.factor[cell], self.z[cell]


class AvalanchePaths:
    """Mapped avalanche paths of the control service (tables of regions/<country>/avalanche.toml) without the fully built ones and the
    large collections."""

    def __init__(self, file: pathlib.Path, config: dict, crs, largest_km2: float):
        paths = gpd.read_file(file).to_crs(crs)
        built = paths[config["works_column"]].fillna("").str.startswith(config["built"])
        self.shapes = paths[~built & (paths.area <= largest_km2 * 1e6)][["geometry"]]

    def at(self, x: np.ndarray, y: np.ndarray) -> np.ndarray:
        points = gpd.GeoDataFrame(geometry=gpd.points_from_xy(x, y), crs=self.shapes.crs)
        out = np.zeros(len(x), bool)
        out[gpd.sjoin(points, self.shapes, predicate="within").index.unique()] = True
        return out


def great_circle_km(a: tuple[float, float], b: tuple[float, float]) -> float:
    (la, pa), (lb, pb) = (tuple(map(math.radians, p)) for p in (a, b))
    return 6371.0 * math.acos(min(1.0, math.sin(pa) * math.sin(pb) + math.cos(pa) * math.cos(pb) * math.cos(la - lb)))


class Floods:
    """Water depth of the JRC flood maps by return period over the window of the package."""

    def __init__(self, folder: pathlib.Path, terrain: dict, years: list[int]):
        self.maps = {}
        west, north, cell = terrain["origin_x"], terrain["origin_y"], terrain["cell_m"]
        bounds = (west, north - terrain["height"] * cell, west + terrain["width"] * cell, north)
        for y in years:
            with rasterio.open(f"/vsizip/{folder}/floodMap_RP{y:03d}.zip/floodmap_EFAS_RP{y:03d}_C.tif") as src:
                window = rasterio.windows.from_bounds(*bounds, transform=src.transform)
                depth = src.read(1, window=window, boundless=True, fill_value=0)
                self.maps[y] = (np.nan_to_num(np.where(depth < 0, 0, depth)), src.window_transform(window))

    def depth(self, year: int, x: np.ndarray, y: np.ndarray) -> np.ndarray:
        grid, transform = self.maps[year]
        col, row = (np.floor(v).astype(int) for v in ~transform * (x, y))
        ok = (col >= 0) & (row >= 0) & (row < grid.shape[0]) & (col < grid.shape[1])
        out = np.zeros(len(x))
        out[ok] = grid[row[ok], col[ok]]
        return out


class Network:
    """Main roads or railways of the GIP as a directed graph."""

    def __init__(self, links: pd.DataFrame, mode: str, speeds: tuple[float, float], rail_kmh: float, size: int):
        rail = mode == "rail"
        access = [links.ACCESS_TOW.to_numpy(), links.ACCESS_BKW.to_numpy()]
        e = links[((access[0] | access[1]) & RAIL_BIT) > 0] if rail else links[links.FUNCTIONAL_CLASS.between(0, 2)]
        km, parts = e.LENGTH.to_numpy() / 1000.0, []
        for a, b, allowed, speed in ((e.a, e.b, e.ACCESS_TOW, e.SPEED_TOW_CAR), (e.b, e.a, e.ACCESS_BKW, e.SPEED_BKW_CAR)):
            ok = np.ones(len(e), bool) if rail else (allowed.to_numpy() & LORRY_BIT) > 0
            hours = km / (rail_kmh if rail else speed.clip(*speeds).to_numpy())
            parts.append(pd.DataFrame({"s": a.to_numpy(), "t": b.to_numpy(), "km": km, "h": hours, "below": e.LEVEL_INTERMEDIATE.fillna(0).to_numpy() < 0,
                                       "motorway": e.FUNCTIONAL_CLASS.to_numpy() == 0, "w": (km if rail else hours) + 1e-9})[ok])
        table = pd.concat(parts).sort_values("w", kind="stable").drop_duplicates(["s", "t"])
        self.matrix = coo_matrix((table.w, (table.s, table.t)), shape=(size, size)).tocsr()
        self.pieces = table.set_index(["s", "t"])
        strong = connected_components(self.matrix, connection="strong")[1]
        weak = connected_components(self.matrix, connection="weak")[1]
        # A motorway that ends at the border is no part of the strongly connected network.
        self.inside = np.flatnonzero(strong == np.bincount(strong).argmax())
        self.all = np.flatnonzero(weak == np.bincount(weak).argmax())

    def path(self, stops: list[np.ndarray]) -> tuple[list[int] | None, float]:
        """The best path over the stops; every stop is a set of network nodes of which any will do."""
        path, total = None, 0.0
        start = stops[0]
        for stop in stops[1:]:
            dist, before, _ = dijkstra(self.matrix, indices=start, return_predecessors=True, min_only=True)
            end = stop[dist[stop].argmin()]
            total += dist[end]
            if not np.isfinite(total):
                return None, math.inf
            back = [end]
            while before[back[-1]] >= 0:
                back.append(before[back[-1]])
            path = back[::-1] if path is None else path + back[::-1][1:]
            start = np.array([end])
        return path, total


class Corridors:
    """The links of the settings as paths in the network."""

    def __init__(self, cfg: dict, rules: dict, raw: pathlib.Path, package: pathlib.Path, flood: pathlib.Path, dem: pathlib.Path,
                 avalanches: AvalanchePaths | None = None):
        self.avalanches = avalanches
        self.open_points: list[pd.DataFrame] = []
        self.slopes = Slopes(dem, rules["paths"])
        self.cfg, self.rules, self.package = cfg, rules, package
        self.nodes = {n[0]: n for n in cfg["nodes"]["value"]}
        points = pd.read_csv(raw / "transport-gip/nodes.csv.gz").set_index("id")
        links = pd.read_csv(raw / "transport-gip/links.csv.gz", low_memory=False)
        links = links[(links.CONSTRUCTION_STATE == IN_USE) & links.NODE_FROM_SHORT_ID.isin(points.index) & links.NODE_TO_SHORT_ID.isin(points.index)]
        at = pd.Series(np.arange(len(points)), points.index)
        self.links = links.assign(a=at[links.NODE_FROM_SHORT_ID].to_numpy(), b=at[links.NODE_TO_SHORT_ID].to_numpy(),
                                  ACCESS_TOW=links.ACCESS_TOW.fillna(0).astype("int64"), ACCESS_BKW=links.ACCESS_BKW.fillna(0).astype("int64"))
        self.z = points.z.to_numpy()
        terrain = json.loads((package / "terrain.json").read_text())
        # The grids of the packages are in ETRS89-LAEA, as the flood maps.
        self.project = Transformer.from_crs(4326, 3035, always_xy=True)
        self.x, self.y = self.project.transform(points.lon.to_numpy(), points.lat.to_numpy())
        self.terrain, self.units = terrain, np.fromfile(package / "unit.u16", "<u2").reshape(terrain["height"], terrain["width"])
        self.years = rules["paths"]["return_periods"]
        self.floods = Floods(flood, terrain, self.years)

    def distance(self, place, among: np.ndarray) -> np.ndarray:
        x, y = self.project.transform(*place)
        return np.hypot(self.x[among] - x, self.y[among] - y)

    def around(self, place, among: np.ndarray) -> np.ndarray:
        """The network nodes near a place: within 3 km, at least the nearest."""
        d = self.distance(place, among)
        return among[d < max(3000.0, d.min() + 1.0)]

    def place(self, node: str, mode: str) -> tuple[float, float]:
        place = self.cfg["rail_places"].get(node) if mode == "rail" else None
        return tuple(place or self.nodes[node][1:3])

    def stops(self, net: Network, mode: str) -> dict[str, np.ndarray]:
        out = {}
        fast = set(self.links[self.links.FUNCTIONAL_CLASS == 0].a)
        for node, row in self.nodes.items():
            place = self.place(node, mode)
            border = not row[4] and node not in self.cfg["links"].get("junctions", [])
            among = net.all if border else net.inside
            if mode == "rail":
                out[node] = among[[self.distance(place, among).argmin()]]
                continue
            motorway = np.array([c for c in among if c in fast])
            near = self.distance(place, motorway).min() < 4000.0
            out[node] = self.around(place, motorway if near else among)
        return out

    def unit_of(self, x: np.ndarray, y: np.ndarray) -> np.ndarray:
        t = self.terrain
        col, row = ((x - t["origin_x"]) / t["cell_m"]).astype(int), ((t["origin_y"] - y) / t["cell_m"]).astype(int)
        ok = (col >= 0) & (row >= 0) & (col < t["width"]) & (row < t["height"])
        out = np.full(len(x), NO_UNIT)
        out[ok] = self.units[row[ok], col[ok]]
        return out

    def units_along(self, path: np.ndarray, km: np.ndarray, closed: np.ndarray, link: str) -> pd.DataFrame:
        """Km by unit: all, in the open, and in the open below the flood depth by return period, from points every 50 m. Keeps the points
        in the open for the avalanches (avalanche_tables.py)."""
        count = np.maximum(1, (km * 20).astype(int))
        piece = np.repeat(np.arange(len(km)), count)
        share = (np.concatenate([np.arange(m) for m in count]) + 0.5) / count[piece]
        a, b = path[:-1][piece], path[1:][piece]
        x, y = self.x[a] + share * (self.x[b] - self.x[a]), self.y[a] + share * (self.y[b] - self.y[a])
        weight = km[piece] / count[piece]
        self.open_points.append(pd.DataFrame({"link": link, "x": x, "y": y})[~closed[piece]])
        table = {"unit": self.unit_of(x, y), "km": weight, "open_km": np.where(closed[piece], 0.0, weight)}
        for year in self.years:
            table[f"wet{year}"] = table["open_km"] * (self.floods.depth(year, x, y) > self.rules["paths"]["flood_depth_m"])
        factor, height = self.slopes.at(x, y)
        table["debris_km"] = table["open_km"] * factor
        table["elevation_m"] = table["open_km"] * height
        if self.avalanches is not None:
            table["path_km"] = table["open_km"] * self.avalanches.at(x, y)
        out = pd.DataFrame(table).groupby("unit").sum()
        # Mean over the km in the open; without any the value is not used.
        out["elevation_m"] = (out["elevation_m"] / out["open_km"].where(out["open_km"] > 0)).fillna(0.0)
        return out

    def river_units(self) -> list[dict]:
        """The unit of the river at the places of every water link: the one with the largest catchment within 3 km. The whole share of
        the link counts as flooded, because high water stops the ships."""
        catchment = pd.read_csv(self.package / "units.csv").set_index("unit").upstream_km2
        km = {f"{a}-{b}": km for a, b, km, _ in self.cfg["links"]["water"]}
        out = []
        for name, places in self.cfg["links"].get("water_places", {}).items():
            units = []
            for place in places:
                x, y = self.project.transform(*place)
                grid = np.array([(x + dx, y + dy) for dx in (-3000, 0, 3000) for dy in (-3000, 0, 3000)]).T
                near = [int(u) for u in self.unit_of(*grid) if u != NO_UNIT]
                units.append(max(near, key=lambda u: (catchment[u], -u)))
            for unit in dict.fromkeys(units):
                share = round(km[name] / len(set(units)), 3)
                out.append({"link": f"water:{name}", "unit": unit, "km": share, "open_km": share, **{f"wet{y}": share for y in self.years}, "debris_km": 0.0, "elevation_m": 0.0, **({} if self.avalanches is None else {"path_km": 0.0})})
        return out

    def at_home(self) -> tuple[list[dict], list[dict]]:
        links, units = [], []
        r = self.rules["paths"]
        for mode in ("road", "rail"):
            net = Network(self.links, mode, tuple(r["road_kmh_limits"]), r["rail_kmh"], len(self.z))
            stops = self.stops(net, mode)
            for text in self.cfg["links"][mode]:
                name, *line = text.split(":")
                a, b = name.split("-")
                via = []
                if line:
                    place = tuple(map(float, line[1].split(",")))
                    via = [net.inside[[self.distance(place, net.inside).argmin()]]]
                ways = [[stops[a], *via, stops[b]], [stops[b], *via, stops[a]]]
                path = min((net.path(w) for w in ways[: 2 if mode == "road" else 1]), key=lambda p: p[1])[0]
                if path is None:
                    raise SystemExit(f"{mode} {text}: no path in the GIP")
                path = np.array(path)
                e = net.pieces.loc[list(itertools.pairwise(path))]
                km = e.km.to_numpy()
                # The path starts within 3 to 4 km of the node: the missing ends.
                more = 0.0
                if mode == "road":
                    ends = path[[0, -1]]
                    more = sum(min(self.distance(self.nodes[n][1:3], ends).min(), 8000.0) for n in (a, b)) / 1000.0
                stretch = 1.0 + more / km.sum()
                closed, line_m = tunnels(self.z[path], km, e.below.to_numpy(), r["tunnel_grade"][mode], r["tunnel_cover_m"])
                key = f"{mode}:{name}" + (f":{line[0]}" if line else "")
                for unit, row in self.units_along(path, km, closed, key).iterrows():
                    if unit != NO_UNIT:
                        units.append({"link": key, "unit": int(unit), **row.round(3)})
                motorway = km[e.motorway.to_numpy()].sum() * stretch if mode == "road" else 0.0
                links.append({"link": key, "mode": mode, "from": a, "to": b, "km": round(km.sum() + more, 1), "hours": round(e.h.sum() * stretch, 2),
                              "tunnel_km": round(km[closed].sum(), 1), "top_m": round(line_m.max()),
                              "climb_m": round(np.abs(np.diff(line_m)).sum() / 2), "motorway_km": round(motorway, 1), "abroad": 0})
        return links, units

    def abroad(self, home: list[dict]) -> list[dict]:
        places = {n: tuple(v[1:3]) for n, v in self.nodes.items()} | {n: tuple(v[:2]) for n, v in self.cfg["abroad"].items()}
        blank = {"tunnel_km": 0.0, "top_m": 0, "climb_m": 0, "motorway_km": 0.0}
        out = []
        for mode in ("road", "rail"):
            own = [h for h in home if h["mode"] == mode]
            factor = float(np.median([h["km"] / great_circle_km(places[h["from"]], places[h["to"]]) for h in own]))
            speed = sum(h["km"] for h in own) / sum(h["hours"] for h in own)
            for name in self.cfg["links"][f"{mode}_abroad"]:
                a, b = name.split("-")
                km = great_circle_km(places[a], places[b]) * factor
                out.append({"link": f"{mode}:{name}", "mode": mode, "from": a, "to": b, "km": round(km, 1), "hours": round(km / speed, 2), **blank, "abroad": 1})
        for a, b, km, foreign in self.cfg["links"]["water"]:
            hours = round(km / self.rules["paths"]["water_kmh"], 1)
            out.append({"link": f"water:{a}-{b}", "mode": "water", "from": a, "to": b, "km": float(km), "hours": hours, **blank, "abroad": int(foreign)})
        return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("country")
    parser.add_argument("--package", type=pathlib.Path, required=True)
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--raw", type=pathlib.Path, default=RAW)
    parser.add_argument("--flood", type=pathlib.Path, default=RAW / "jrc-flood-hazard")
    parser.add_argument("--dem", type=pathlib.Path)
    args = parser.parse_args()
    cfg = tomllib.loads((ROOT / "regions" / args.country / "transport.toml").read_text())
    rules = tomllib.loads((ROOT / "regions/common/transport.toml").read_text())
    args.out.mkdir(parents=True, exist_ok=True)

    def save(name: str, table: pd.DataFrame) -> None:
        table.to_csv(args.out / name, index=False)
        print(f"{name}: {len(table)} rows")

    # Without the mapped paths the column is missing, and every link counts as reached by avalanches.
    settings, avalanches = ROOT / "regions" / args.country / "avalanche.toml", None
    if settings.exists():
        tables = tomllib.loads(settings.read_text())["tables"]
        if (args.raw / tables["paths"]).exists():
            avalanches = AvalanchePaths(args.raw / tables["paths"], tables, 3035, rules["paths"]["avalanche_path_km2"])
    dem = args.dem or ROOT / "data/processed" / args.country / "dem.tif"
    corridors = Corridors(cfg, rules, args.raw, args.package, args.flood, dem, avalanches)
    home, units = corridors.at_home()
    save("links.csv", pd.DataFrame(home + corridors.abroad(home)))
    save("link_units.csv", pd.DataFrame(units + corridors.river_units()))
    save("link_points.csv", pd.concat(corridors.open_points).round(1))
    nodes = [(n[0], n[1], n[2], n[3], cfg["country"], cfg["names"][n[0]]) for n in cfg["nodes"]["value"]]
    nodes += [(k, v[0], v[1], 0, v[2], cfg["names"][k]) for k, v in cfg["abroad"].items()]
    save("nodes.csv", pd.DataFrame(nodes, columns=["node", "lon", "lat", "state", "country", "name"]))
    year, aliases = cfg["year"], cfg["rail"]["aliases"]
    save("road_regions.csv", road_regions(eurostat(args.raw, "road_go_na_rl3g", year), eurostat(args.raw, "road_go_na_ru3g", year)))
    save("road_distance.csv", road_distance(eurostat(args.raw, "road_go_na_dctg", year)))
    groups = eurostat(args.raw, "rail_go_grpgood", year)
    groups = groups.assign(group=groups.nst07.map(group_number)).dropna(subset=["group"]).astype({"group": int})
    save("rail_groups.csv", groups[["group", "OBS_VALUE"]].rename(columns={"OBS_VALUE": "kt"}))
    save("rail_partners.csv", rail_partners(eurostat(args.raw, "rail_go_intcmgn", year), eurostat(args.raw, "rail_go_intgong", year), aliases))
    save("rail_transit.csv", rail_transit(eurostat(args.raw, "rail_go_trsorde", year), aliases))
    save("trade.csv", trade(pd.read_csv(args.raw / "transport-comext/trade-2022.csv")))


if __name__ == "__main__":
    main()
