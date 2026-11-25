"""Fetch the raw data that no build step downloads itself (pipeline/raw_sources.toml, docs/reproduce.md).

The manifest lists every folder of data/raw/ with how it is obtained: by a build step, a standalone script, this
fetcher (`how = "fetch"`), by hand (`manual`) or not at all (`offline`). This script downloads the `fetch` entries of the
chosen groups into data/raw/<folder>/, unpacks them, runs their post commands (for example pdftotext) and writes a
SOURCE.txt with the URLs and the licence where the folder has none. Existing files are kept (resumable); a download goes
to `<name>.part` first.

Usage: uv run --project pipeline python -I pipeline/raw_fetch.py [--groups game,country] [--folders a,b]
       [--list] [--check] [--raw data/raw]
--list   prints the manifest (folder, how, group, account, size on disk if present)
--check  verifies that every folder of the raw directory is in the manifest and every manifest folder of the chosen
         groups is present (exit 1 otherwise); downloads nothing
"""

import argparse
import hashlib
import json
import pathlib
import shutil
import subprocess
import sys
import time
import tomllib
import urllib.request
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
MANIFEST = pathlib.Path(__file__).resolve().parent / "raw_sources.toml"
USER_AGENT = "upstream-pipeline/0.1 (reproducible data fetch)"


def load() -> list[dict]:
    return tomllib.loads(MANIFEST.read_text())["source"]


def figshare_url(record: int, name: str) -> str:
    with urllib.request.urlopen(f"https://api.figshare.com/v2/articles/{record}", timeout=60) as r:
        files = json.load(r)["files"]
    for f in files:
        if f["name"] == name:
            return f["download_url"]
    raise SystemExit(f"figshare {record}: no file {name}")


def download(url: str, path: pathlib.Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    part = path.with_name(path.name + ".part")
    for attempt in range(4):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
            with urllib.request.urlopen(req, timeout=600) as r, open(part, "wb") as f:
                shutil.copyfileobj(r, f, length=1 << 20)
            part.rename(path)
            return
        except OSError as e:
            if attempt == 3:
                raise SystemExit(f"download failed: {url}: {e}")
            print(f"  retry ({e})", flush=True)
            time.sleep(10 * (attempt + 1))


def sha256(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def unpack(archive: pathlib.Path, kind: str, into: pathlib.Path) -> None:
    marker = into / f".unpacked-{archive.name}"
    if marker.exists():
        return
    into.mkdir(parents=True, exist_ok=True)
    print(f"  unpack {archive.name} -> {into}", flush=True)
    if kind == "zip":
        with zipfile.ZipFile(archive) as z:
            z.extractall(into)
    elif kind == "7z":
        if shutil.which("7z"):
            subprocess.run(["7z", "x", "-y", f"-o{into}", str(archive)], check=True, stdout=subprocess.DEVNULL)
        else:
            # Fallback without the system p7zip: py7zr in a throw-away uv environment.
            subprocess.run(["uv", "run", "-q", "--no-project", "--with", "py7zr", "python", "-I", "-c",
                            "import py7zr, sys; py7zr.SevenZipFile(sys.argv[1]).extractall(sys.argv[2])",
                            str(archive), str(into)], check=True)
    else:
        raise SystemExit(f"unknown unpack kind {kind}")
    marker.write_text("")


def source_text(s: dict, urls: list[str]) -> str:
    lines = [f"{s['folder']}: fetched by pipeline/raw_fetch.py (pipeline/raw_sources.toml)",
             f"Downloaded: {time.strftime('%Y-%m-%d')}", "URLs:"]
    lines += [f"  {u}" for u in urls]
    lines.append(f"Licence: {s.get('licence', 'not stated')}")
    if s.get("notes"):
        lines.append(f"Notes: {s['notes']}")
    return "\n".join(lines) + "\n"


def fetch(s: dict, raw: pathlib.Path) -> None:
    folder = raw / s["folder"]
    folder.mkdir(parents=True, exist_ok=True)
    urls = []
    for f in s.get("files", []):
        target = folder / f["name"]
        url = f.get("url") or figshare_url(f["figshare"], pathlib.Path(f["name"]).name)
        urls.append(url)
        if not target.exists():
            print(f"{s['folder']}: {f['name']}", flush=True)
            download(url, target)
            if f.get("sha256") and sha256(target) != f["sha256"]:
                print(f"  warning: sha256 of {target.name} differs from the recorded one (the source changed)")
        if f.get("unpack"):
            unpack(target, f["unpack"], folder / f.get("into", ""))
        if f.get("post"):
            done = folder / f".post-{target.name}"
            if not done.exists():
                tool = f["post"].split()[0]
                if shutil.which(tool) is None:
                    print(f"  warning: {tool} not found (system package); run in {folder}: {f['post']}")
                else:
                    subprocess.run(f["post"], shell=True, cwd=folder, check=True)
                    done.write_text("")
    source = folder / "SOURCE.txt"
    if not source.exists():
        source.write_text(source_text(s, urls))


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--groups", default="game,country")
    ap.add_argument("--folders", help="only these folders (comma-separated)")
    ap.add_argument("--raw", type=pathlib.Path, default=ROOT / "data" / "raw")
    ap.add_argument("--list", action="store_true")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    sources = load()
    groups = set(a.groups.split(","))
    if a.list:
        for s in sources:
            path = a.raw / s["folder"]
            size = ""
            if path.exists():
                # A listing aid only: a failing du leaves the size empty instead of ending the listing.
                du = subprocess.run(["du", "-sh", str(path)], capture_output=True, text=True, check=False).stdout.split()
                size = du[0] if du else ""
            account = " (account)" if s.get("account") else ""
            print(f"{s['folder']:<34} {s['how']:<7} {s['group']:<8} {size:>6}{account}")
        return
    if a.check:
        listed = {s["folder"].split("/")[0] for s in sources}
        status = 0
        if a.raw.exists():
            for p in sorted(a.raw.iterdir()):
                if p.is_dir() and p.name not in listed:
                    print(f"not in the manifest: {p.name}")
                    status = 1
        for s in sources:
            if s["group"] in groups and not (a.raw / s["folder"]).exists():
                print(f"missing ({s['how']}): {s['folder']}" + (f" - {s['notes']}" if s["how"] == "manual" else ""))
                status = 1
        print("RAW CHECK " + ("OK" if status == 0 else "INCOMPLETE"))
        sys.exit(status)
    chosen = [s for s in sources if s["how"] == "fetch" and s["group"] in groups]
    if a.folders:
        names = set(a.folders.split(","))
        chosen = [s for s in sources if s["folder"] in names and s["how"] == "fetch"]
    for s in chosen:
        fetch(s, a.raw)
    manual = [s for s in sources if s["how"] == "manual" and s["group"] in groups and not (a.raw / s["folder"]).exists()]
    for s in manual:
        print(f"by hand: {s['folder']}: {s['notes']}")
    print("done")


if __name__ == "__main__":
    main()
