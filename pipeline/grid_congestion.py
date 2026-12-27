"""Congestion of the Austrian transmission grid from schedules, weather and the lines: fit and test (docs/modules/power.md, section 6).

Development tool: nothing of it is part of the game. Commands:

fetch  Border flows, schedules and generation of the energy-charts API (Fraunhofer ISE, CC BY 4.0) into WORK/flows.
fit    Market flow of the two elements and their capacities on 2019 to 2022; writes FROZEN.json.
test   The rules of section 6.3 on 2023 to 2026 with FROZEN.json; refuses to run without --open-the-seal.

WORK holds flows/, apg-open/ and apg-sealed/ (record of APG: terms of use allow a check only, never shipped), balances.csv
(year,month,state,gwh: state balances that APG named, unseen before the freeze) and game-hours.csv (example power_hours).
The network is OpenStreetMap data through PyPSA-Eur (ODbL 1.0).

Usage: uv run --project pipeline --with scipy python -I pipeline/grid_congestion.py fit WORK MAIN_DATA PACKAGE STATES.csv FROZEN.json
"""

import argparse
import json
import pathlib
import time
import urllib.request

import numpy as np
import pandas as pd
from pyproj import Transformer
from scipy.optimize import brentq, minimize

COUNTRIES = {"DE": "Germany", "CZ": "Czech Republic", "HU": "Hungary", "SI": "Slovenia", "IT": "Italy", "CH": "Switzerland"}
KINDS = {"border": "AT>DE Tennet", "internal": "AT>AT"}
FIT, TEST = range(2019, 2023), range(2023, 2027)
WORKS, DONE = pd.Timestamp("2021-03-01"), pd.Timestamp("2021-08-01")  # conductors of Tauern - Weissenbach
RING = pd.Timestamp("2025-04-01")  # Salzburg line in service
LAST = pd.Timestamp("2026-12-26")
AT, DE = "public_power_at:", "public_power_de:"
GAME = ["load", "wind", "sun", "river"]
DRIVERS = [f"schedule_{c}" for c in COUNTRIES] + ["load", "wind", "sun", "river", "de_load", "de_wind", "de_sun"]


def fetch(work: pathlib.Path) -> None:
    for year in range(2018, 2027):
        for kind, country in (("cbpf", "at"), ("cbet", "at"), ("public_power", "at"), ("public_power", "de")):
            path = work / "flows" / f"{kind}_{country}_{year}.json"
            if path.exists():
                continue
            url = f"https://api.energy-charts.info/{kind}?country={country}&start={year}-01-01&end={year}-12-31"
            with urllib.request.urlopen(url, timeout=300) as answer:
                path.write_bytes(answer.read())
            time.sleep(4)


def hourly(work: pathlib.Path, years: range) -> pd.DataFrame:
    """Hourly means in UTC."""
    parts = []
    for year in years:
        row = []
        for kind, country in (("cbpf", "at"), ("cbet", "at"), ("public_power", "at"), ("public_power", "de")):
            data = json.loads((work / "flows" / f"{kind}_{country}_{year}.json").read_text())
            table = pd.DataFrame({f"{kind}_{country}:{s['name']}": s["data"] for s in data.get("countries", data.get("production_types"))},
                                 index=pd.to_datetime(data["unix_seconds"], unit="s"), dtype=float)
            row.append(table.resample("1h").mean())
        parts.append(pd.concat(row, axis=1))
    x = pd.concat(parts)
    x = x[~x.index.duplicated()].interpolate(limit=3).fillna(0.0)
    for code, name in COUNTRIES.items():
        x[f"schedule_{code}"] = 1000.0 * x[f"cbet_at:{name}"]
        x[f"flow_{code}"] = 1000.0 * x[f"cbpf_at:{name}"]
    x["load"], x["wind"], x["sun"], x["river"] = (x[AT + k] for k in ("Load", "Wind onshore", "Solar", "Hydro Run-of-River"))
    x["de_load"], x["de_sun"] = x[DE + "Load"], x[DE + "Solar"]
    x["de_wind"] = x[DE + "Wind onshore"] + x[DE + "Wind offshore"]
    return x


def measures(work: pathlib.Path, years: range, folder: str) -> dict[str, set]:
    """Hours (UTC) with a finished measure against a load-flow overload, by border."""
    out: dict[str, set] = {}
    for year in years:
        if folder == "apg-open":
            table = pd.read_csv(next((work / folder).glob(f"*M15_{year}_*")), encoding="utf-8-sig", dtype=str)
            table.columns = ["start", "end", "action", "border", "mw", "reason"]
            style = "%m/%d/%Y %H:%M"
        else:
            table = pd.read_csv(work / folder / f"{year}.csv", encoding="utf-8-sig", dtype=str)
            table = table.rename(columns={"Start Date": "start", "End Date": "end", "From > To": "border", "Reason": "reason"})
            table, style = table[table.State == "Finished"], "%Y-%m-%d %H:%M"
        table = table[~table.reason.fillna("").str.contains("Voltage")]
        for column in ("start", "end"):
            local = pd.to_datetime(table[column], format=style).dt.tz_localize("Europe/Vienna", ambiguous="NaT", nonexistent="shift_forward")
            table = table.assign(**{column: local.dt.tz_convert("UTC").dt.tz_localize(None)})
        for row in table.dropna(subset=["start", "end"]).itertuples():
            hour = row.start.floor("h")
            while hour < row.end:
                out.setdefault(row.border, set()).add(hour)
                hour += pd.Timedelta("1h")
    return out


def flags(hours: set | None, index: pd.DatetimeIndex) -> np.ndarray:
    return np.array([t in (hours or ()) for t in index])


class Network:
    """DC power flow of the 220 and 380 kV grid with the neighbours as nodes."""

    def __init__(self, main: pathlib.Path, package: pathlib.Path, states: pathlib.Path):
        grid = main / "raw/energy-grid"
        self.buses = pd.read_csv(grid / "buses.csv", quotechar="'").set_index("bus_id")
        lines = pd.read_csv(grid / "lines.csv", quotechar="'")
        trafos = pd.read_csv(grid / "transformers.csv", quotechar="'")
        country = self.buses.country
        lines = lines[lines.under_construction.astype(str).str[0] == "f"]
        rows = []
        for r in lines.itertuples():
            ends = [country.get(r.bus0), country.get(r.bus1)]
            if "AT" not in ends:
                continue
            u, v = (bus if c == "AT" else c for bus, c in zip((r.bus0, r.bus1), ends))
            # A tie ends at the first bus abroad: 60 km more stand for the way into the foreign grid.
            km = r.length / 1000 + (60 if ends[0] != ends[1] else 0)
            rows.append((u, v, r.voltage**2 / max((0.30 if r.voltage < 300 else 0.26) * km / r.circuits, 0.05), "line"))
        rows += [(r.bus0, r.bus1, r.s_nom / 0.12, "trafo") for r in trafos.itertuples() if country.get(r.bus0) == "AT"]
        self.new = pd.DataFrame(rows, columns=["u", "v", "b", "kind"])
        self.old = self.before_the_ring(self.new)
        self.shares = self.node_shares(main, package, states)

    def bus(self, x: float, y: float, high: bool) -> str:
        h = self.buses[(self.buses.country == "AT") & ((self.buses.voltage > 300) == high)]
        return ((h.x - x) ** 2 + (h.y - y) ** 2).idxmin()

    def near(self, name: str, x: float, y: float) -> bool:
        return name in self.buses.index and abs(self.buses.x[name] - x) < 0.03 and abs(self.buses.y[name] - y) < 0.03

    def before_the_ring(self, lines: pd.DataFrame) -> pd.DataFrame:
        pongau, tauern, weissenbach = (13.21, 47.38), (12.74, 47.26), (14.21, 47.57)
        gone = [((13.12, 47.85), (13.19, 47.37)), ((13.19, 47.37), tauern), ((13.19, 47.37), pongau), (pongau, weissenbach), (pongau, pongau)]
        drop = [i for i, r in lines.iterrows() if any(self.near(r.u, *a) and self.near(r.v, *b) for a, b in gone)]
        assert len(drop) == 5, drop
        sal, tau, wei = self.bus(13.07, 47.89, False), self.tauern(), self.bus(*weissenbach, False)
        x = 0.30 / 2 / 220**2
        extra = pd.DataFrame([(sal, tau, 1 / (x * 100), "line"), (tau, wei, 1 / (x * 125), "line")], columns=lines.columns)
        return pd.concat([lines.drop(index=drop), extra], ignore_index=True)

    def tauern(self) -> str:
        return self.bus(12.74, 47.28, True)

    def node_shares(self, main: pathlib.Path, package: pathlib.Path, states: pathlib.Path) -> dict[str, pd.Series]:
        head = json.loads((package / "terrain.json").read_text())
        unit = np.fromfile(package / "unit.u16", "<u2").reshape(head["height"], head["width"])
        units = pd.read_csv(package / "energy/units-energy.csv", dtype={"state": str}).set_index("unit")
        n = len(units)
        row, col = np.indices(unit.shape)
        ok = unit < n
        count = np.maximum(np.bincount(unit[ok], minlength=n), 1)
        cx, cy = (np.bincount(unit[ok], v[ok], n) / count + 0.5 for v in (col, row))
        lon, lat = Transformer.from_crs(head["crs"], "EPSG:4326", always_xy=True).transform(
            head["origin_x"] + cx * head["cell_m"], head["origin_y"] - cy * head["cell_m"])
        home = self.buses[(self.buses.country == "AT") & (self.buses.voltage < 500)]

        def nearest(x: np.ndarray, y: np.ndarray) -> np.ndarray:
            d = ((np.asarray(x)[:, None] - home.x.values) * np.cos(np.radians(47.5))) ** 2 + (np.asarray(y)[:, None] - home.y.values) ** 2
            return home.index.values[d.argmin(1)]

        units["bus"] = nearest(lon, lat)
        units["people"] = pd.read_csv(package / "demand/demand-2023.csv").set_index("unit").population.reindex(units.index).fillna(0)
        inside = units[units.state.notna()]
        year = pd.read_csv(states, dtype={"state": str}).query("year == 2021").set_index("state")
        out = {}
        for key, column, total in (("load", "people", "use"), ("wind", "wind_share", "wind"), ("sun", "pv_share", "pv")):
            part = inside[column] / inside.groupby("state")[column].transform("sum").replace(0, np.nan) * inside.state.map(year[total])
            out[key] = part.fillna(0).groupby(inside.bus).sum()
        plants = pd.read_csv(main / "processed/austria/hydropower/plants.csv")
        bus, stores = units.bus.reindex(plants.unit).to_numpy(), plants.kind.str.contains("stor|pump").to_numpy()
        power, pump = plants.capacity_mw * plants.national_share, plants.pump_mw.fillna(0) * plants.national_share
        for key, mask, value in (("river", ~stores, power), ("storage", stores, power), ("pump", stores, pump)):
            out[key] = value[mask].groupby(bus[mask]).sum()
        plants = pd.read_csv(main / "raw/ppm/powerplants.csv", low_memory=False)
        plants = plants[(plants.Country == "Austria") & plants.Fueltype.isin(["Natural Gas", "Oil"]) & ~(plants.DateOut < 2023) & plants.lat.notna()]
        out["gas"] = plants.Capacity.groupby(nearest(plants.lon, plants.lat)).sum()
        out["coal"] = pd.Series([1.0], index=nearest(np.array([15.49]), np.array([46.91])))
        return {k: v / v.sum() for k, v in out.items()}

    def elements(self, x: pd.DataFrame, lines: pd.DataFrame, new: bool) -> dict[str, np.ndarray]:
        """Recorded DC flow of the two elements, MW: into Austria at St. Peter, west to east at Weissenbach."""
        links: dict[str, list] = {}
        for r in lines.itertuples():
            links.setdefault(r.u, []).append(r.v)
            links.setdefault(r.v, []).append(r.u)
        slack = self.bus(15.88, 48.33, True)
        seen, todo = {slack}, [slack]
        while todo:
            for other in links[todo.pop()]:
                if other not in seen:
                    seen.add(other)
                    todo.append(other)
        lines = lines[lines.u.isin(seen)].reset_index(drop=True)
        names = sorted(seen)
        at = {k: i for i, k in enumerate(names)}
        a = np.zeros((len(lines), len(names)))
        a[range(len(lines)), [at[k] for k in lines.u]] = 1
        a[range(len(lines)), [at[k] for k in lines.v]] = -1
        weighted = a * lines.b.values[:, None]
        keep = [i for i in range(len(names)) if names[i] != slack]
        inverse = np.zeros((len(names), len(names)))
        inverse[np.ix_(keep, keep)] = np.linalg.inv((a.T @ weighted)[np.ix_(keep, keep)])
        factors = weighted @ inverse
        power = lambda *k: sum((x[AT + c].to_numpy() for c in k if AT + c in x), np.zeros(len(x)))
        node = np.zeros((len(x), len(names)))
        for key, value in (("load", power("Biomass", "Others", "Waste", "Geothermal") - power("Load")), ("wind", power("Wind onshore")),
                           ("sun", power("Solar")), ("river", power("Hydro Run-of-River")),
                           ("storage", power("Hydro water reservoir", "Hydro pumped storage")),
                           ("pump", power("Hydro pumped storage consumption")), ("gas", power("Fossil gas", "Fossil oil")),
                           ("coal", power("Fossil hard coal"))):
            for bus, share in self.shares[key].items():
                if bus in at:
                    node[:, at[bus]] += share * value
        for code in COUNTRIES:
            node[:, at[code]] += x[f"flow_{code}"].to_numpy()
        rest = -node.sum(1)
        for bus, share in self.shares["load"].items():
            if bus in at:
                node[:, at[bus]] += share * rest
        peter = [i for i, r in lines.iterrows() if r.u == "DE" and (self.near(r.v, 13.08, 48.26) or self.near(r.v, 13.44, 48.43))]
        assert len(peter) == 3, peter
        start = (13.21, 47.38) if new else (12.74, 47.28)
        west = [i for i, r in lines.iterrows() if self.near(r.u, *start) and self.near(r.v, 14.21, 47.57)]
        assert len(west) == 1, west
        return {"border": node @ factors[peter].sum(0), "internal": node @ factors[west[0]]}


def logistic(z: np.ndarray) -> np.ndarray:
    return 1 / (1 + np.exp(-np.clip(z, -40, 40)))


def likely(design: np.ndarray, y: np.ndarray) -> np.ndarray:
    """Logistic regression by maximum likelihood; columns are scaled for the search."""
    size = np.abs(design).max(0)
    d = design / size

    def loss(w: np.ndarray) -> tuple[float, np.ndarray]:
        z = d @ w
        return float(np.sum(np.logaddexp(0, z) - y * z)), d.T @ (logistic(z) - y)

    return minimize(loss, np.zeros(d.shape[1]), jac=True, method="BFGS").x / size


def fit(work: pathlib.Path, network: Network) -> dict:
    x = hourly(work, range(2018, 2023))
    x = x[(x.index >= "2019-01-01") & (x.index < "2023-01-01")]
    seen = measures(work, range(2018, 2023), "apg-open")
    free = ~np.any([flags(h, x.index) for h in seen.values()], axis=0)
    design = np.column_stack([x[DRIVERS], np.ones(len(x))])
    frozen: dict = {"drivers": DRIVERS, "market_flow": {}, "constants": {}}
    for era, lines in (("old", network.old), ("new", network.new)):
        for name, flow in network.elements(x, lines, era == "new").items():
            w = np.linalg.lstsq(design[free], flow[free], rcond=None)[0]
            r2 = 1 - np.var(flow[free] - design[free] @ w) / np.var(flow[free])
            frozen["market_flow"][f"{name}_{era}"] = {"weights": w.tolist(), "r2": round(float(r2), 3)}
    flow = {k: design @ np.array(frozen["market_flow"][f"{k}_old"]["weights"]) for k in KINDS}
    y = flags(seen[KINDS["border"]], x.index).astype(float)
    frozen["constants"]["border"] = {"log_odds": likely(design, y).tolist()}
    y = flags(seen[KINDS["internal"]], x.index).astype(float)
    before, after = np.asarray(x.index < WORKS), np.asarray(x.index >= DONE)
    w = likely(np.column_stack([flow["internal"], np.ones(len(x))])[before], y[before])
    spread = 1 / w[0]
    capacity = brentq(lambda c: logistic((flow["internal"][after] - c) / spread).sum() - y[after].sum(), -2000, 20000)
    frozen["constants"]["internal"] = {"spread": spread, "capacity_before": -w[1] / w[0], "capacity": capacity}
    # The mean of the month and hour (local time) in the years of the fit, the yardstick of rule (f).
    local = x.index.tz_localize("UTC").tz_convert("Europe/Vienna")
    frozen["climatology"] = {}
    for name, kind in KINDS.items():
        mean = pd.Series(flags(seen[kind], x.index).astype(float)).groupby([local.month, local.hour]).mean()
        frozen["climatology"][name] = mean.to_numpy().reshape(12, 24).round(5).tolist()
    g = game_hours(work).reindex(x.index)[GAME].dropna()
    frozen["public_part"] = {k: float(x[k][g.index].sum() / g[k].sum()) for k in GAME}
    # A change of the net exchange by the player moves the schedule of every border by its usual part.
    net = x[[f"schedule_{c}" for c in COUNTRIES]].sum(axis=1)
    frozen["border_part"] = {c: float(np.polyfit(net, x[f"schedule_{c}"], 1)[0]) for c in COUNTRIES}
    return frozen


def predict(frozen: dict, x: pd.DataFrame) -> dict[str, np.ndarray]:
    """Market flow and log-odds of a measure for both elements."""
    design = np.column_stack([x[frozen["drivers"]], np.ones(len(x))])
    out = {}
    for name in KINDS:
        old, new = (design @ np.array(frozen["market_flow"][f"{name}_{e}"]["weights"]) for e in ("old", "new"))
        flow = np.where(x.index >= RING, new, old)
        c = frozen["constants"][name]
        out[f"flow_{name}"] = flow
        if "log_odds" in c:
            out[name] = design @ np.array(c["log_odds"])
        else:
            out[name] = (flow - np.where(x.index < DONE, c["capacity_before"], c["capacity"])) / c["spread"]
    return out


def area(y: np.ndarray, score: np.ndarray) -> float:
    """Area under the curve by ranks."""
    if y.all() or not y.any():
        return float("nan")
    rank = pd.Series(score).rank().to_numpy()
    n = y.sum()
    return float((rank[y].sum() - n * (n + 1) / 2) / (n * (len(y) - n)))


def score(frozen: dict, x: pd.DataFrame, seen: dict, tag: str) -> bool:
    """Rules (a), (b), (d), (e), (f) on the hours of x."""
    p = predict(frozen, x)
    local = x.index.tz_localize("UTC").tz_convert("Europe/Vienna")
    truth = {k: flags(seen.get(v), x.index) for k, v in KINDS.items()}
    passed = True

    def rule(name: str, value: object, ok: bool) -> None:
        nonlocal passed
        passed &= bool(ok)
        print(f"{tag} {name}: {value} -> {'met' if ok else 'NOT MET'}")

    for k in KINDS:
        chance = logistic(p[k])
        table = pd.DataFrame({"y": truth[k], "p": chance})
        year = table.groupby(np.asarray(local.year)).sum()
        for y, r in year.iterrows():
            rule(f"(a) {k} {y}", f"model {r.p:.0f} h, record {r.y:.0f} h", r.y > 0 and abs(r.p / r.y - 1) <= 0.5)
        month = table.groupby([np.asarray(local.year), np.asarray(local.month)]).sum()
        r = np.corrcoef(month.y, month.p)[0, 1]
        rule(f"(b) {k} months", f"r {r:.2f} over {len(month)}", r >= 0.5)
        print(f"{tag}     record {month.y.astype(int).tolist()}\n{tag}     model  {month.p.round().astype(int).tolist()}")
        part = float((p[f"flow_{k}"][truth[k]] > 0).mean())
        rule(f"(d) {k} direction", f"{part:.2f}", part >= 0.8)
        usual = np.array(frozen["climatology"][k])[local.month - 1, local.hour]
        a, b = area(truth[k], p[k]), area(truth[k], usual)
        rule(f"(f) {k} hours", f"area {a:.3f}, month and hour {b:.3f}", a >= 0.7 and a > b)
    one = truth["border"] ^ truth["internal"]
    a = area(truth["internal"][one], (p["internal"] - p["border"])[one])
    rule("(e) place", f"area {a:.3f} in {one.sum()} hours", a >= 0.7)
    return passed


def state_balances(work: pathlib.Path, main: pathlib.Path, package: pathlib.Path, states: pathlib.Path) -> bool:
    """Rule (c): monthly net feed of the states into the transmission grid, GWh."""
    named = pd.read_csv(work / "balances.csv", dtype={"state": str})
    x = hourly(work, TEST)
    local = x.index.tz_localize("UTC").tz_convert("Europe/Vienna")
    month = x.groupby([np.asarray(local.year), np.asarray(local.month)]).sum() / 1000
    year = pd.read_csv(states, dtype={"state": str}).query("year == 2023").set_index("state") / 1000
    plants = pd.read_csv(main / "processed/austria/hydropower/plants.csv")
    home = pd.read_csv(package / "energy/units-energy.csv", dtype={"state": str}).set_index("unit").state
    plants["state"] = home.reindex(plants.unit).to_numpy()
    stores = plants.kind.str.contains("stor|pump")

    def share(v: pd.Series) -> pd.Series:
        return v.reindex(year.index).fillna(0) / v.sum()

    storage = share((plants.capacity_mw * plants.national_share)[stores].groupby(plants.state[stores]).sum())
    pump = share((plants.pump_mw.fillna(0) * plants.national_share).groupby(plants.state).sum())
    total = month.loc[2023].sum()
    # Run-of-river of a state: its hydropower of the year less its part of the storage plants.
    river = (year.hydro - storage * (total[AT + "Hydro water reservoir"] + total[AT + "Hydro pumped storage"])).clip(lower=0)
    river /= river.sum()
    rows = []
    for r in named.itertuples():
        m = month.loc[(r.year, r.month)]

        def g(*kinds: str, m: pd.Series = m) -> float:
            return sum(m.get(AT + c, 0.0) for c in kinds)

        net = (g("Wind onshore") * share(year.wind) + g("Solar") * share(year.pv) + g("Hydro Run-of-River") * river
               + g("Hydro water reservoir", "Hydro pumped storage") * storage + g("Hydro pumped storage consumption") * pump
               + g("Fossil gas", "Fossil hard coal") * share(year.fossil) + g("Biomass", "Others", "Waste") * share(year.other)
               - g("Load") * share(year.use))
        net += (-sum(m[f"flow_{c}"] for c in COUNTRIES) - net.sum()) * share(year.use)
        rows.append((r.year, r.month, r.state, r.gwh, net[r.state]))
    t = pd.DataFrame(rows, columns=["year", "month", "state", "apg", "model"])
    sign, error = (np.sign(t.apg) == np.sign(t.model)).mean(), (t.apg - t.model).abs().mean()
    print(t.round(0).to_string(index=False))
    ok = sign >= 0.8 and error <= 100
    print(f"(c) state balances: {len(t)}, sign {sign:.2f}, mean absolute error {error:.0f} GWh -> {'met' if ok else 'NOT MET'}")
    return bool(ok)


def game_hours(work: pathlib.Path) -> pd.DataFrame:
    """Hours of the game's balance by UTC; the game runs in standard time (UTC+1)."""
    g = pd.read_csv(work / "game-hours.csv")
    g.index = pd.to_datetime(g.date) + pd.to_timedelta(g.hour - 1, unit="h")
    return g[~g.index.duplicated()].rename(columns={"pv": "sun", "ror": "river"})


def game_inputs(work: pathlib.Path, frozen: dict, x: pd.DataFrame) -> pd.DataFrame:
    """Rule (g): the drivers of Austria from the game. The game counts the whole country, the public series a part of it: one
    factor for each quantity, set on the years of the fit. A campaign without decisions keeps the recorded schedules."""
    g = game_hours(work).reindex(x.index)[GAME].dropna()
    x = x.loc[g.index].copy()
    for key in GAME:
        x[key] = g[key] * frozen["public_part"][key]
    return x


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=("fetch", "fit", "test"))
    parser.add_argument("work", type=pathlib.Path)
    for name in ("main_data", "package", "states", "frozen"):
        parser.add_argument(name, type=pathlib.Path, nargs="?")
    parser.add_argument("--open-the-seal", action="store_true")
    args = parser.parse_args()
    if args.command == "fetch":
        fetch(args.work)
        return
    if args.command == "fit":
        frozen = fit(args.work, Network(args.main_data, args.package, args.states))
        args.frozen.write_text(json.dumps(frozen, indent=1) + "\n")
        print(json.dumps(frozen["constants"], indent=1), {k: v["r2"] for k, v in frozen["market_flow"].items()}, frozen["border_part"], frozen["public_part"])
        x = hourly(args.work, FIT)
        x = x[(x.index >= "2018-12-31 23:00") & (x.index < "2022-12-31 23:00")]
        seen = measures(args.work, FIT, "apg-open")
        print("In the years of the fit (no test):")
        score(frozen, x, seen, "fit")
        score(frozen, game_inputs(args.work, frozen, x), seen, "fit, game")
        return
    if not args.open_the_seal:
        raise SystemExit("the test runs once: give --open-the-seal")
    frozen = json.loads(args.frozen.read_text())
    x = hourly(args.work, TEST)
    x = x[(x.index >= "2022-12-31 23:00") & (x.index < LAST)]
    seen = measures(args.work, TEST, "apg-sealed")
    ok = score(frozen, x, seen, "test")
    game = game_inputs(args.work, frozen, x[x.index < "2023-12-31 23:00"])
    ok &= score(frozen, game, seen, "(g) game")
    ok &= state_balances(args.work, args.main_data, args.package, args.states)
    print("ALL RULES MET" if ok else "FAILED")


if __name__ == "__main__":
    main()
