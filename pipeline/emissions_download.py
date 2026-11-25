"""Downloads the raw emissions data of the game's climate baseline into data/raw/emissions/.

Downloads and checks only; the splice, units and scenario logic are Rust (`upstream-cli climate
emissions`, docs/modules/climate-game.md). Files are taken from Zenodo records pinned by record id and
verified against the MD5 sums of the Zenodo API:

- RCMIP v4.0.0 emissions and radiative forcing, annual means (Nicholls et al. 2021, GMD 14, 5203,
  record doi:10.5281/zenodo.4589727), licence CC BY 4.0. The files are byte-identical (same MD5 sums, checked
  here against the API of the v5.1.0 record 4589756) to those of v5.1.0, whose record states CC BY-SA 4.0;
  the project takes the v4.0.0 record, which offers them under CC BY 4.0 (docs/verification.md 7.2).
- PRIMAP-hist v2.6.1 (Gueschow et al. 2025, doi:10.5281/zenodo.15016289), CC BY 4.0. Versions from
  v2.7 on are CC BY-NC-SA 4.0 and must not be used.

Usage: uv run --project pipeline python -I pipeline/emissions_download.py [OUT_DIR]
(default data/raw/emissions). Existing files with the right checksum are kept.
"""

import argparse
import hashlib
import json
import pathlib
import socket
import urllib.request

# A server that does not answer must fail fast, not block the step: every socket without its own timeout
# (urlretrieve, HEAD requests) gives up after this many seconds of connecting or waiting for data.
socket.setdefaulttimeout(60)

ROOT = pathlib.Path(__file__).resolve().parent.parent
API = "https://zenodo.org/api/records/{record}"
# (record id, folder, file name, allowed licence ids of the record)
FILES = [
    (4589727, "rcmip", "rcmip-emissions-annual-means-v4-0-0.csv", {"cc-by-4.0"}),
    (4589727, "rcmip", "rcmip-radiative-forcing-annual-means-v4-0-0.csv", {"cc-by-4.0"}),
    (15016289, "primap-hist", "Guetschow_et_al_2025-PRIMAP-hist_v2.6.1_final_13-Mar-2025.csv", {"cc-by-4.0"}),
]


def md5(path: pathlib.Path) -> str:
    h = hashlib.md5()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


# The v4.0.0 files must be the same bytes as the v5.1.0 ones (record 4589756, file names with v5-1-0).
IDENTICAL_TO = {4589727: (4589756, "v4-0-0", "v5-1-0")}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", nargs="?", type=pathlib.Path, default=ROOT / "data/raw/emissions")
    args = parser.parse_args()
    records = {}
    for record, folder, name, licences in FILES:
        if record not in records:
            with urllib.request.urlopen(API.format(record=record), timeout=60) as response:
                records[record] = json.load(response)
        meta = records[record]
        licence = meta["metadata"].get("license", {}).get("id")
        if licence not in licences:
            raise SystemExit(f"record {record}: licence is {licence!r}, expected one of {sorted(licences)}")
        entry = next((f for f in meta["files"] if f["key"] == name), None)
        if entry is None:
            raise SystemExit(f"record {record} has no file {name}")
        want = entry["checksum"].removeprefix("md5:")
        if record in IDENTICAL_TO:
            other, old, new = IDENTICAL_TO[record]
            if other not in records:
                with urllib.request.urlopen(API.format(record=other), timeout=60) as response:
                    records[other] = json.load(response)
            twin = next((f for f in records[other]["files"] if f["key"] == name.replace(old, new)), None)
            if twin is None or twin["checksum"].removeprefix("md5:") != want:
                raise SystemExit(f"{name}: not identical to the file of record {other}")
        target = args.out / folder / name
        if target.exists() and md5(target) == want:
            print(f"{target}: present, checksum ok ({meta['metadata']['version']}, {licence})")
            continue
        target.parent.mkdir(parents=True, exist_ok=True)
        print(f"{target}: downloading {entry['size'] / 1e6:.0f} MB ({meta['metadata']['version']}, {licence})", flush=True)
        urllib.request.urlretrieve(entry["links"]["self"], target)
        if md5(target) != want:
            target.unlink()
            raise SystemExit(f"{name}: checksum mismatch")
        print(f"{target}: checksum ok")


if __name__ == "__main__":
    main()
