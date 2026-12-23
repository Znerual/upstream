"""Installed wind and PV capacity of a country at the end of every year, from Eurostat.

Format conversion only. Source: Eurostat, dataset nrg_inf_epcrw "Renewables and wastes' electricity production capacities"
(https://doi.org/10.2908/NRG_INF_EPCRW, CC BY 4.0, JSON API without key), MW of net maximum electrical capacity
(`CAP_NET_ELC`) of wind (`RA300`) and solar photovoltaic (`RA420`). The dataset states PV in AC and in DC
(`CAP_NET_ELC_AC`, `CAP_NET_ELC_DC`); the total is the smaller of the two, or the one reported (metadata
nrg_inf_epc_esms). For Austria AC is zero in every year and the total equals DC from 2005, so `pv_mw` is the DC (module)
capacity; for 1990 to 2004 (27 MW and less) neither is stated. The script prints which one the total matches.

Writes OUT.csv: year, wind_mw, pv_mw, source (changed from the Eurostat layout: two series side by side).

Usage: uv run --project pipeline python -I pipeline/energy_capacity.py RAW_DIR GEO OUT.csv
"""

import argparse
import json
import pathlib
import urllib.request

import pandas as pd

URL = ("https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/nrg_inf_epcrw"
       "?geo={geo}&unit=MW&siec=RA300&siec=RA420&format=JSON")
SOURCE = "Eurostat nrg_inf_epcrw (CC BY 4.0)"


def series(data: dict, siec: str, tec: str) -> dict[int, float]:
    """Values by year of one product and technology from a JSON-stat answer."""
    ids, sizes = data["id"], data["size"]
    wanted = {"siec": siec, "plant_tec": tec}
    out = {}
    for year, j in data["dimension"]["time"]["category"]["index"].items():
        position = 0
        for name, size in zip(ids, sizes):
            category = data["dimension"][name]["category"]["index"]
            if name == "time":
                k = j
            elif name in wanted:
                if wanted[name] not in category:
                    return {}
                k = category[wanted[name]]
            else:
                k = 0
            position = position * size + k
        value = data["value"].get(str(position))
        if value is not None:
            out[int(year)] = float(value)
    return out


def capacity(data: dict) -> pd.DataFrame:
    wind, pv = series(data, "RA300", "CAP_NET_ELC"), series(data, "RA420", "CAP_NET_ELC")
    years = sorted(wind.keys() & pv.keys())
    return pd.DataFrame({"year": years, "wind_mw": [wind[y] for y in years], "pv_mw": [pv[y] for y in years],
                         "source": SOURCE})


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("geo")
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()
    path = args.raw / f"nrg_inf_epcrw-{args.geo}.json"
    if not path.exists():
        with urllib.request.urlopen(URL.format(geo=args.geo), timeout=300) as r:
            text = r.read()
        args.raw.mkdir(parents=True, exist_ok=True)
        path.write_bytes(text)
    data = json.loads(path.read_text())
    table = capacity(data)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    table.to_csv(args.out, index=False)
    total = series(data, "RA420", "CAP_NET_ELC")
    for tec in ("AC", "DC"):
        other = series(data, "RA420", f"CAP_NET_ELC_{tec}")
        same = sum(other.get(y) == v for y, v in total.items())
        print(f"pv: total equals {tec} in {same} of {len(total)} years, largest {tec} {max(other.values(), default=0):.0f} MW")
    print(f"{args.out}: {table.year.min()} to {table.year.max()}; last wind {table.wind_mw.iloc[-1]:.0f} MW, "
          f"pv {table.pv_mw.iloc[-1]:.0f} MW (data of {data.get('updated', '?')})")


if __name__ == "__main__":
    main()
