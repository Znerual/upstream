"""Download the Austrian Glacier Inventories (offline validation and start geometry, never shipped).

Fetches the archives of the Little Ice Age maximum, GI 1 (1969), GI 2 (1998), GI 3 (2006), GI 4 (2015) and GI
5 (2021 to 2023) from PANGAEA and unpacks them into `OUT/gi-lia/` and `OUT/gi<N>/`. Licence: CC BY 3.0, GI 5
CC BY 4.0 (PANGAEA metadata, checked 2026-11 and 2026-12). Attribution: Patzelt 2015 (GI 1,
doi:10.1594/PANGAEA.844983), Kuhn et al. 2015 (GI 2, doi:10.1594/PANGAEA.844984), Fischer et al. 2015 (GI 3,
doi:10.1594/PANGAEA.844985), Buckel and Otto 2018 (GI 4, doi:10.1594/PANGAEA.887415), Fischer et al. 2015
(Little Ice Age, doi:10.1594/PANGAEA.844987), Hartl et al. 2026 (GI 5, doi:10.1594/PANGAEA.991106; The
Cryosphere 20, 5157-5180). GI 1 to GI 3 and the Little Ice Age come as one shapefile per mountain group, GI 5
as GeoJSON, GI 4 as one file for Austria; all are in MGI / Austria GK or Lambert conformal coordinates, which
`rasterize_glaciers.py` reprojects. The inventories cover Austria only.

Usage: uv run --project pipeline python -I pipeline/glacier_inventory_download.py OUT
"""

import argparse
import pathlib
import socket
import urllib.request
import zipfile

# A server that does not answer must fail fast, not block the step: every socket without its own timeout
# (urlretrieve, HEAD requests) gives up after this many seconds of connecting or waiting for data.
socket.setdefaulttimeout(60)

SOURCES = {
    "gi1": "https://hdl.handle.net/10013/epic.45270.d001",
    "gi2": "https://hdl.handle.net/10013/epic.45273.d001",
    "gi3": "https://download.pangaea.de/dataset/844985/files/GI_3_2026.zip",
    "gi4": "https://store.pangaea.de/Publications/Buckel-etal_2018/GI_4_2015.zip",
    "gi5": "https://download.pangaea.de/dataset/991106/files/GI5_vector_files.zip",
    "gi-lia": "https://hdl.handle.net/10013/epic.45268.d001",
}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()
    for name, url in SOURCES.items():
        folder = args.out / name
        if any(folder.rglob("*.shp")) or any(folder.rglob("*.geojson")):
            continue
        folder.mkdir(parents=True, exist_ok=True)
        archive = folder / f"{name}.zip"
        urllib.request.urlretrieve(url, archive)
        with zipfile.ZipFile(archive) as zf:
            zf.extractall(folder)
        files = [f for f in folder.rglob("*") if f.suffix in (".shp", ".geojson")]
        print(f"{name}: {len(files)} outline files")


if __name__ == "__main__":
    main()
