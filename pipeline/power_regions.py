"""Electricity of the nine regions and flows over the borders: fit and test (docs/modules/power.md, section 7).

Commands:

fetch   Net imports of electricity by partner (Eurostat nrg_ti_eh, nrg_te_eh, CC BY 4.0) FROM to TO into WORK/trade-FROM-TO.csv.
fit     The constants of the model on the development years; writes FROZEN.json.
test    The rules of section 7.4 on the unseen years with FROZEN.json; refuses to run without --open-the-seal.
fit2    The states of the second form (section 7.6) with the record up to --last; writes FROZEN.json.
tables  The record for the game: regions/<region>/power_states.csv (2005 to the last year) and power_borders.csv (from 1990).
test2   The rules of section 7.6 on 2018 to 2023 and 2025; refuses to run without --open-the-seal.

WORK holds states-dev.csv and states-unseen.csv (outage_tables.py years, 1988 to 2012 and 2013 to 2025), trade-*.csv, mix.csv and
plants.csv (example power_states) and flows/ (energy-charts API, Fraunhofer ISE, CC BY 4.0). Energy in GWh.

Usage: uv run --project pipeline python -I pipeline/power_regions.py fit WORK PACKAGE FROZEN.json
"""

import argparse
import json
import pathlib
import urllib.request

import numpy as np
import pandas as pd

API = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data"
BORDERS = {"CZ": "Czech Republic", "DE": "Germany", "IT": "Italy", "HU": "Hungary", "SI": "Slovenia", "CH": "Switzerland"}
HYDRO_FIT, LAST_DEV = range(2005, 2013), 2012
FLOW_FIT, FLOW_TEST = range(2018, 2023), range(2015, 2018)
TEST = range(2013, 2018)
PATTERN_WEIGHT = 0.5
SOURCES = ["use", "wind_solar", "fossil", "other"]


def fetch(work: pathlib.Path, first: int, last: int) -> None:
    net = None
    for table, sign in (("nrg_ti_eh", 1.0), ("nrg_te_eh", -1.0)):
        url = f"{API}/{table}?format=JSON&lang=EN&geo=AT&siec=E7000&unit=GWH&sinceTimePeriod={first}&untilTimePeriod={last}"
        with urllib.request.urlopen(url, timeout=120) as answer:
            data = json.load(answer)
        partners, years = (list(data["dimension"][k]["category"]["index"]) for k in ("partner", "time"))
        n = len(years)
        table_ = pd.DataFrame({p: [data["value"].get(str(i * n + t), 0.0) for t in range(n)] for i, p in enumerate(partners)}, index=years)
        # Liechtenstein has no line of its own to the rest of Europe: it counts to Switzerland.
        table_["CH"] += table_.get("LI", 0.0)
        table_ = sign * table_[list(BORDERS)]
        net = table_ if net is None else net + table_
    # A year that is not published yet comes without values.
    net = net[(net != 0.0).any(axis=1)]
    net.rename_axis("year").to_csv(work / f"trade-{first}-{last}.csv", float_format="%.1f")


def states_table(path: pathlib.Path) -> pd.DataFrame:
    """Consumption and generation by source, GWh, index (year, state)."""
    d = pd.read_csv(path).set_index(["year", "state"]).sort_index() / 1000.0
    d["wind_solar"] = d.wind + d.pv
    d["generation"] = d.hydro + d.wind_solar + d.fossil + d.other
    return d[["use", "hydro", "wind_solar", "fossil", "other", "generation"]]


def plants_by_state(work: pathlib.Path, package: pathlib.Path) -> tuple[pd.DataFrame, pd.DataFrame]:
    """Output of the listed plants by year and state, and the mix of the country by year, GWh. The state of a unit is the one with most
    persons; a unit without one takes that of the next unit downstream that has one."""
    states = pd.read_csv(package / "economy/unit_states.csv").sort_values("persons", kind="stable").groupby("unit").state.last()
    down = pd.read_csv(package / "units.csv").set_index("unit").downstream

    def state(unit: int) -> int:
        while unit not in states.index:
            unit = down[unit]
        return states[unit]

    plants = pd.read_csv(work / "plants.csv")
    plants["state"] = plants.unit.map(state)
    by = plants.groupby(["year", "state"]).gwh.sum().unstack(fill_value=0.0).reindex(columns=range(1, 10), fill_value=0.0)
    return by, pd.read_csv(work / "mix.csv").groupby("year")[["hydro", "small"]].sum()


def seasons(work: pathlib.Path, years: range) -> pd.DataFrame:
    """Physical net import over every border by season, GWh; the year of a winter is that of its January. Complete seasons only."""
    parts = []
    for year in years:
        data = json.loads((work / "flows" / f"cbpf_at_{year}.json").read_text())
        name = {v: k for k, v in BORDERS.items()}
        frame = pd.DataFrame({name[c["name"]]: c["data"] for c in data["countries"] if c["name"] in name},
                             index=pd.to_datetime(data["unix_seconds"], unit="s"), dtype=float)
        parts.append(frame[list(BORDERS)].resample("h").mean())
    f = pd.concat(parts)
    f = f[~f.index.duplicated()]
    groups = f.groupby([(f.index.year + (f.index.month == 12)).rename("year"), (f.index.month % 12 // 3).rename("season")])
    return groups.sum()[groups.size() > 2100]


def shares(d: pd.DataFrame, key: str) -> pd.DataFrame:
    t = d[key].unstack()
    return t.div(t.sum(axis=1), axis=0)


def hydro_shares(k: dict, plants: pd.Series, small: float) -> np.ndarray:
    raw = plants.to_numpy() * np.array(k["plant_factor"]) + small * np.array(k["small_share"])
    return 0.5 * np.array(k["hydro_share"]) + 0.5 * raw / raw.sum()


def fit(work: pathlib.Path, package: pathlib.Path) -> dict:
    d = states_table(work / "states-dev.csv").loc[:LAST_DEV]
    plants, mix = plants_by_state(work, package)
    years = list(HYDRO_FIT)
    record, model = d.hydro.unstack().loc[years], plants.loc[years]
    rest = (record - model).mean()
    trade = pd.read_csv(work / "trade-1990-2012.csv", index_col="year").loc[:LAST_DEV]
    change = trade.diff().dropna()
    total = change.sum(axis=1)
    response = change.mul(total, axis=0).sum() / (total**2).sum()
    flows = seasons(work, FLOW_FIT)
    imports = flows.sum(axis=1)
    odd = flows - flows.groupby(level=0).transform("mean")
    odd -= np.outer(imports - imports.groupby(level=0).transform("mean"), response)
    pattern = PATTERN_WEIGHT * odd.groupby(level=1).mean()
    pattern = pattern - pattern.mean()
    out = {"hydro_share": record.div(record.sum(axis=1), axis=0).mean().tolist(),
           "plant_factor": (record.mean() / model.mean()).where(rest < 0, 1.0).tolist(),
           "small_share": (rest.clip(lower=0) / mix.small.loc[years].mean()).tolist(),
           "border_response": response.to_dict(), "border_season": {b: pattern[b].tolist() for b in BORDERS}}
    for key in ("use", "wind_solar"):
        out[key + "_share"] = shares(d, key).loc[LAST_DEV].tolist()
    for key in ("fossil", "other"):
        out[key + "_share"] = shares(d, key).loc[LAST_DEV - 2:LAST_DEV].mean().tolist()
    return out


def test(work: pathlib.Path, package: pathlib.Path, k: dict) -> bool:
    ok = {}

    def rule(name: str, text: str, met: bool) -> None:
        ok[name] = bool(met)
        print(f"{name:4} {'met' if met else 'NOT MET':8} {text}")

    dev, new = states_table(work / "states-dev.csv"), states_table(work / "states-unseen.csv")
    plants, mix = plants_by_state(work, package)
    years, big = list(TEST), slice(2, 9)
    record = new.hydro.unstack().loc[years]
    share = pd.DataFrame([hydro_shares(k, plants.loc[y], mix.small[y]) for y in years], index=years, columns=record.columns)
    model = share.mul(mix.hydro.loc[years], axis=0)
    relative = ((model - record).abs().mean() / record.mean()).loc[big]
    print("hydropower, mean error by state, %:", (100 * relative).round(1).to_dict())
    rule("H1", f"largest state {100 * relative.max():.1f} % (12)", relative.max() <= 0.12)
    total = record.sum(axis=1)
    errors = [(s.mul(total, axis=0) - record).loc[:, big].abs().stack().mean()
              for s in (share, pd.DataFrame([k["hydro_share"]] * len(years), index=years, columns=record.columns))]
    rule("H2", f"{errors[0]:.0f} GWh against {errors[1]:.0f} with constant shares", errors[0] < errors[1])

    def balance(y: int, hydro: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
        now = new.loc[y].sum()
        use = np.array(k["use_share"]) * now.use
        return hydro + sum(np.array(k[s + "_share"]) * now[s] for s in SOURCES[1:]) - use, use

    actual = (new.generation - new.use).unstack()
    net, use = (pd.DataFrame(x, index=years, columns=actual.columns) for x in zip(*(balance(y, model.loc[y].to_numpy()) for y in years)))
    error = (net - actual.loc[years]).abs()
    print("balance, mean error by state, GWh a year:", error.mean().round(0).to_dict())
    rule("S1", f"{error.stack().mean():.0f} GWh a year (700), largest state {error.mean().max():.0f} (1,500)",
         error.stack().mean() <= 700 and error.mean().max() <= 1500)
    sign = (np.sign(net) == np.sign(actual.loc[years])).to_numpy()
    rule("S2", f"direction {sign.sum()} of {sign.size} (85 %)", sign.mean() >= 0.85)
    old = (dev.generation - dev.use).unstack().loc[LAST_DEV - 2:LAST_DEV].mean()
    carried = (actual.loc[years] - old).abs().stack().mean()
    rule("S3", f"{error.stack().mean():.0f} against {carried:.0f} with the balance of 2010 to 2012", error.stack().mean() < carried)
    off = ((use - new.use.unstack().loc[years]).abs() / new.use.unstack().loc[years]).mean()
    print("consumption, mean error by state, %:", (100 * off).round(1).to_dict())
    rule("S4", f"largest state {100 * off.max():.1f} % (15)", off.max() <= 0.15)
    far, _ = balance(2024, np.array(k["hydro_share"]) * new.loc[2024].hydro.sum())
    miss, right = np.abs(far - actual.loc[2024]).mean(), int((np.sign(far) == np.sign(actual.loc[2024])).sum())
    print("2024:", pd.DataFrame({"model": far, "record": actual.loc[2024]}).round(0).astype(int).T.to_string())
    rule("S5", f"2024: {miss:.0f} GWh (1,000), direction {right} of 9 (7)", miss <= 1000 and right >= 7)

    trade = pd.concat([pd.read_csv(work / f"trade-{p}.csv", index_col="year") for p in ("1990-2012", "2013-2025")])
    response = pd.Series(k["border_response"])[list(BORDERS)]
    pattern = pd.DataFrame(k["border_season"])[list(BORDERS)]
    flows = seasons(work, FLOW_TEST)
    even = trade.loc[flows.index.get_level_values(0)].to_numpy() / 4
    extra = flows.sum(axis=1).to_numpy() - even.sum(axis=1)
    guess = even + pattern.loc[flows.index.get_level_values(1)].to_numpy() + np.outer(extra, response)
    a, b = np.abs(guess - flows).to_numpy().mean(), np.abs(even - flows).to_numpy().mean()
    print("borders by season, mean error, GWh:", np.abs(guess - flows).mean().round(0).to_dict(), f"{len(flows)} seasons")
    direction = (np.sign(guess) == np.sign(flows)).to_numpy().mean()
    rule("B1", f"{a:.0f} GWh a season (350), direction {100 * direction:.0f} % (90)", a <= 350 and direction >= 0.9)
    rule("B2", f"{a:.0f} against {b:.0f} with a quarter of the year", a < b)
    start, seen = trade.loc[LAST_DEV], trade.loc[years]
    later = pd.DataFrame([start + response * (seen.loc[y].sum() - start.sum()) for y in years], index=years)
    a, b = (later - seen).abs().to_numpy().mean(), (seen - start).abs().to_numpy().mean()
    print("borders by year, mean error, GWh:", (later - seen).abs().mean().round(0).to_dict())
    direction = (np.sign(later) == np.sign(seen)).to_numpy().mean()
    rule("B3", f"{a:.0f} GWh a year (1,700), direction {100 * direction:.0f} % (80)", a <= 1700 and direction >= 0.8)
    rule("B4", f"{a:.0f} against {b:.0f} with the flows of 2012", a < b)
    return all(ok.values())


def record_states(work: pathlib.Path) -> pd.DataFrame:
    """The record of the states 2005 to 2025 with wind and sun apart, GWh, index (year, state)."""
    raw = pd.concat([pd.read_csv(work / f"states-{p}.csv") for p in ("dev", "unseen")]).set_index(["year", "state"]).sort_index() / 1000.0
    return raw.loc[2005:].assign(generation=lambda d: d.hydro + d.wind + d.pv + d.fossil + d.other)


def plant_shares(k: dict, plants: pd.DataFrame, small: pd.Series) -> pd.DataFrame:
    raw = plants * np.array(k["plant_factor"]) + np.outer(small, k["small_share"])
    return raw.div(raw.sum(axis=1), axis=0)


def fit_states(work: pathlib.Path, package: pathlib.Path, last: int) -> dict:
    """Constants of the second form from the record up to the year `last` (hydropower: at most the last simulated year)."""
    d = record_states(work).loc[:last]
    plants, mix = plants_by_state(work, package)
    end = min(last, int(plants.index.max()))
    fitted, level = list(range(end - 7, end + 1)), list(range(end - 2, end + 1))
    record, model = d.hydro.unstack(), plants
    rest = (record.loc[fitted] - model.loc[fitted]).mean()
    k = {"last": last, "hydro_last": end,
         "plant_factor": (record.loc[fitted].mean() / model.loc[fitted].mean()).where(rest < 0, 1.0).tolist(),
         "small_share": (rest.clip(lower=0) / mix.small.loc[fitted].mean()).tolist()}
    k["hydro_share"] = shares(d, "hydro").loc[level].mean().tolist()
    k["plant_share"] = plant_shares(k, model.loc[level], mix.small.loc[level]).mean().tolist()
    for key, years in (("use", 1), ("wind", 1), ("pv", 1), ("fossil", 1), ("other", 3)):
        k[key + "_share"] = shares(d, key).loc[last - years + 1:last].mean().tolist()
    return k


def test_states(work: pathlib.Path, package: pathlib.Path, k: dict) -> bool:
    ok = {}

    def rule(name: str, text: str, met: bool) -> None:
        ok[name] = bool(met)
        print(f"{name:4} {'met' if met else 'NOT MET':8} {text}")

    d = record_states(work)
    plants, mix = plants_by_state(work, package)
    years, big = list(range(k["last"] + 1, 2024)), slice(2, 9)
    record = d.hydro.unstack().loc[years]
    share = np.array(k["hydro_share"]) + plant_shares(k, plants.loc[years], mix.small.loc[years]) - np.array(k["plant_share"])
    share = share.clip(lower=0)
    share = share.div(share.sum(axis=1), axis=0)
    model = share.mul(mix.hydro.loc[years], axis=0)
    relative = ((model - record).abs().mean() / record.mean()).loc[big]
    print("hydropower, mean error by state, %:", (100 * relative).round(1).to_dict())
    rule("H1", f"largest state {100 * relative.max():.1f} % (12)", relative.max() <= 0.12)
    total = record.sum(axis=1)
    still = pd.DataFrame([k["hydro_share"]] * len(years), index=years, columns=record.columns)
    a, b = ((s.mul(total, axis=0) - record).loc[:, big].abs().stack().mean() for s in (share, still))
    rule("H2", f"{a:.0f} GWh against {b:.0f} with constant shares", a < b)
    actual, use_record = (d.generation - d.use).unstack(), d.use.unstack()

    def rest(y: int) -> np.ndarray:
        now = d.loc[y].sum()
        return sum(np.array(k[s + "_share"]) * now[s] for s in ("wind", "pv", "fossil", "other")) - np.array(k["use_share"]) * now.use

    net = pd.DataFrame([model.loc[y].to_numpy() + rest(y) for y in years], index=years, columns=actual.columns)
    error = (net - actual.loc[years]).abs()
    print("balance, mean error by state, GWh a year:", error.mean().round(0).to_dict())
    s1 = error.stack().mean()
    rule("S1", f"{s1:.0f} GWh a year (700), largest state {error.mean().max():.0f} (1,500)", s1 <= 700 and error.mean().max() <= 1500)
    sign = (np.sign(net) == np.sign(actual.loc[years])).to_numpy()
    rule("S2", f"direction {sign.sum()} of {sign.size} (85 %)", sign.mean() >= 0.85)
    carried = (actual.loc[years] - actual.loc[k["last"] - 2:k["last"]].mean()).abs().stack().mean()
    rule("S3", f"{s1:.0f} against {carried:.0f} with the balance of the last three years", s1 < carried)
    off = ((np.outer(d.use.unstack().loc[years].sum(axis=1), k["use_share"]) - use_record.loc[years]).abs() / use_record.loc[years]).mean()
    print("consumption, mean error by state, %:", (100 * off).round(1).to_dict())
    rule("S4", f"largest state {100 * off.max():.1f} % (15)", off.max() <= 0.15)
    far = np.array(k["hydro_share"]) * d.loc[2025].hydro.sum() + rest(2025)
    miss, right = np.abs(far - actual.loc[2025]).mean(), int((np.sign(far) == np.sign(actual.loc[2025])).sum())
    print("2025:", pd.DataFrame({"model": far, "record": actual.loc[2025]}).round(0).astype(int).T.to_string())
    rule("S5", f"2025: {miss:.0f} GWh (1,000), direction {right} of 9 (7)", miss <= 1000 and right >= 7)
    return all(ok.values())


def tables(work: pathlib.Path, region: pathlib.Path) -> None:
    d = record_states(work)
    d["wind_solar"] = d.wind + d.pv
    note = "# Written by pipeline/power_regions.py tables; do not edit.\n"
    with open(region / "power_states.csv", "w", newline="") as f:
        f.write("# Electricity by federal state, GWh a year: consumption with the energy sector and losses, generation by source.\n"
                "# Source: STATISTIK AUSTRIA, Energiebilanzen der Bundeslaender 1988-2025; edited (summed over sectors and plant classes).\n" + note)
        d[["use", "hydro", "wind_solar", "fossil", "other"]].to_csv(f, float_format="%.1f")
    trade = pd.concat([pd.read_csv(work / f"trade-{p}.csv", index_col="year") for p in ("1990-2012", "2013-2025")])
    trade = trade[(trade != 0.0).any(axis=1)]
    with open(region / "power_borders.csv", "w", newline="") as f:
        f.write("# Net import of electricity over every border, GWh a year (negative: export).\n"
                "# Source: Eurostat, nrg_ti_eh and nrg_te_eh, CC BY 4.0; modified (imports less exports, Liechtenstein with Switzerland).\n" + note)
        trade.to_csv(f, float_format="%.1f")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    get = commands.add_parser("fetch")
    get.add_argument("work", type=pathlib.Path)
    get.add_argument("first", type=int)
    get.add_argument("last", type=int)
    write = commands.add_parser("tables")
    write.add_argument("work", type=pathlib.Path)
    write.add_argument("region", type=pathlib.Path)
    for name in ("fit", "test", "fit2", "test2"):
        c = commands.add_parser(name)
        c.add_argument("work", type=pathlib.Path)
        c.add_argument("package", type=pathlib.Path)
        c.add_argument("frozen", type=pathlib.Path)
        if name == "fit2":
            c.add_argument("--last", type=int, default=2017)
        if name.startswith("test"):
            c.add_argument("--open-the-seal", action="store_true")
    args = parser.parse_args()
    if args.command == "fetch":
        fetch(args.work, args.first, args.last)
    elif args.command == "tables":
        tables(args.work, args.region)
    elif args.command == "fit":
        args.frozen.write_text(json.dumps(fit(args.work, args.package), indent=1) + "\n")
    elif args.command == "fit2":
        args.frozen.write_text(json.dumps(fit_states(args.work, args.package, args.last), indent=1) + "\n")
    elif not args.open_the_seal:
        raise SystemExit("the unseen years are opened once, after the freeze: --open-the-seal")
    else:
        run = test if args.command == "test" else test_states
        print("passed" if run(args.work, args.package, json.loads(args.frozen.read_text())) else "failed")


if __name__ == "__main__":
    main()
