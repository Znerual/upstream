"""Download DWD daily soil temperature, air temperature and snow depth for Bavarian stations and convert them.

Source: DWD Climate Data Center, opendata.dwd.de/climate_environment/CDC/observations_germany/climate/daily/
(`soil_temperature` = EB, `kl` = daily station observations), historical and recent files. Licence:
CC BY 4.0 (https://opendata.dwd.de/climate_environment/CDC/Terms_of_use.txt, https://www.dwd.de/copyright),
source note "Quelle: Deutscher Wetterdienst".

Writes RAW/<id>/ with the unpacked product files and OUT/<id>.csv (date, tmk air temperature of the
day [degC], sh snow depth [cm], te002 te005 te010 te020 te050 soil temperature at 2, 5, 10, 20 and
50 cm [degC]; empty where DWD marks missing, -999) and OUT/stations.csv (id, name, lat, lon, elevation m).
Format conversion only.

Usage: uv run --project pipeline python -I pipeline/dwd_soil_download.py RAW OUT ID [ID ...]
"""

import argparse
import csv
import io
import pathlib
import re
import urllib.request
import zipfile

BASE = "https://opendata.dwd.de/climate_environment/CDC/observations_germany/climate/daily"


def get(url: str) -> bytes:
    with urllib.request.urlopen(url, timeout=120) as response:
        return response.read()


def listing(kind: str, period: str) -> str:
    return get(f"{BASE}/{kind}/{period}/").decode("latin1")


def fetch_product(kind: str, prefix: str, station: str, raw: pathlib.Path, listings: dict) -> list[pathlib.Path]:
    """Download the historical and recent zip of one station and return the product files."""
    files = []
    for period in ("historical", "recent"):
        names = re.findall(rf'href="(tageswerte_{prefix}_{station}_[^"]*\.zip)"', listings[(kind, period)])
        for name in names:
            target = raw / name
            if not target.exists():
                target.write_bytes(get(f"{BASE}/{kind}/{period}/{name}"))
            with zipfile.ZipFile(target) as zf:
                zf.extractall(raw / name[:-4])
            files += sorted((raw / name[:-4]).glob("produkt_*.txt"))
    return files


def read_product(files: list[pathlib.Path], columns: dict[str, str]) -> dict[str, dict[str, float]]:
    """date -> {name: value} from DWD product files (`;` separated, -999 missing); recent overrides."""
    out: dict[str, dict[str, float]] = {}
    for path in files:
        with open(path, encoding="latin1") as handle:
            reader = csv.reader(handle, delimiter=";")
            header = [h.strip() for h in next(reader)]
            index = {name: header.index(col) for col, name in columns.items() if col in header}
            for row in reader:
                if len(row) < len(header):
                    continue
                date = row[header.index("MESS_DATUM")].strip()
                for name, i in index.items():
                    value = float(row[i])
                    if value != -999:
                        out.setdefault(date, {})[name] = value
    return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("raw", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("stations", nargs="+")
    args = parser.parse_args()
    args.raw.mkdir(parents=True, exist_ok=True)
    args.out.mkdir(parents=True, exist_ok=True)
    listings = {(k, p): listing(k, p) for k in ("soil_temperature", "kl") for p in ("historical", "recent")}
    meta = get(f"{BASE}/soil_temperature/historical/EB_Tageswerte_Beschreibung_Stationen.txt").decode("latin1")
    (args.raw / "EB_Tageswerte_Beschreibung_Stationen.txt").write_text(meta, encoding="utf-8")
    info = {}
    for line in meta.splitlines()[2:]:
        parts = line.split()
        if len(parts) > 6:
            info[parts[0]] = (" ".join(parts[6:-2]) if parts[-1] in ("Frei", "Abgabe") else " ".join(parts[6:-1]), parts[4], parts[5], parts[3])
    rows = []
    for station in args.stations:
        (args.raw / "eb").mkdir(exist_ok=True)
        (args.raw / "kl").mkdir(exist_ok=True)
        eb = fetch_product("soil_temperature", "EB", station, args.raw / "eb", listings)
        kl = fetch_product("kl", "KL", station, args.raw / "kl", listings)
        soil = read_product(eb, {"V_TE002M": "te002", "V_TE005M": "te005", "V_TE010M": "te010", "V_TE020M": "te020", "V_TE050M": "te050"})
        air = read_product(kl, {"TMK": "tmk", "SHK_TAG": "sh"})
        dates = sorted(set(soil) | set(air))
        names = ["tmk", "sh", "te002", "te005", "te010", "te020", "te050"]
        with open(args.out / f"{station}.csv", "w", newline="") as handle:
            writer = csv.writer(handle)
            writer.writerow(["date"] + names)
            for d in dates:
                merged = {**air.get(d, {}), **soil.get(d, {})}
                writer.writerow([f"{d[:4]}-{d[4:6]}-{d[6:]}"] + [merged.get(n, "") for n in names])
        name, lat, lon, elevation = info.get(station.zfill(5), ("?", "", "", ""))
        rows.append([station, name, lat, lon, elevation])
        print(station, name, len(soil), "soil days", len(air), "air days", flush=True)
    with open(args.out / "stations.csv", "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["id", "name", "lat", "lon", "elevation_m"])
        writer.writerows(rows)


if __name__ == "__main__":
    main()
