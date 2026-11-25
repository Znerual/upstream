"""Fetch the HILDA+ states file (1899-2019, 1 km) from PANGAEA without unpacking the whole archive.

The 7.9 GB zip holds two deflate-compressed members; only `*_states.nc` (2.7 GB) is needed.
The script reads the zip's central directory by HTTP range requests, fetches that one member's
compressed bytes in ranges into a local file (a rerun continues a dropped transfer), then inflates it
to data/raw/hilda/ and deletes the compressed copy (needs about twice the member size on disk while it
runs). Format handling only.

Source: Winkler, K., Fuchs, R., Rounsevell, M., Herold, M. (2020): HILDA+ Global Land Use
Change between 1960 and 2019 (vGLOB-1.0-f netCDF with the 1899-2019 extension), PANGAEA,
doi:10.1594/PANGAEA.921846, licence CC BY 4.0. Paper: Nature Communications 12, 2501 (2021).

Usage: uv run --project pipeline python -I pipeline/landcover_hilda_fetch.py [OUT_DIR]
"""

import io
import pathlib
import socket
import struct
import sys
import urllib.request
import zipfile
import zlib

# A server that does not answer must fail fast, not block the step: every socket without its own timeout
# (urlretrieve, HEAD requests) gives up after this many seconds of connecting or waiting for data.
socket.setdefaulttimeout(60)

URL = "https://download.pangaea.de/dataset/921846/files/hildap_vGLOB-1.0-f_netcdf.zip"
MEMBER = "hildaplus_GLOB-1-0-f_states.nc"


class HttpFile(io.RawIOBase):
    """Seekable read-only view of a remote file through HTTP range requests."""

    def __init__(self, url: str):
        self.url, self.pos = url, 0
        self.size = int(urllib.request.urlopen(urllib.request.Request(url, method="HEAD")).headers["Content-Length"])

    def seekable(self):
        return True

    def readable(self):
        return True

    def tell(self):
        return self.pos

    def seek(self, offset, whence=0):
        self.pos = {0: offset, 1: self.pos + offset, 2: self.size + offset}[whence]
        return self.pos

    def readinto(self, buffer):
        if not len(buffer) or self.pos >= self.size:
            return 0
        end = min(self.pos + len(buffer), self.size) - 1
        data = urllib.request.urlopen(
            urllib.request.Request(self.url, headers={"Range": f"bytes={self.pos}-{end}"}), timeout=120
        ).read()
        buffer[: len(data)] = data
        self.pos += len(data)
        return len(data)


def main() -> None:
    out_dir = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "data/raw/hilda")
    target = out_dir / MEMBER
    if target.exists():
        print(f"{target} exists")
        return
    out_dir.mkdir(parents=True, exist_ok=True)
    remote = HttpFile(URL)
    info = next(i for i in zipfile.ZipFile(remote).infolist() if i.filename.endswith(MEMBER))
    remote.seek(info.header_offset)
    header = remote.read(30)
    name_len, extra_len = struct.unpack("<HH", header[26:30])
    start = info.header_offset + 30 + name_len + extra_len
    end = start + info.compress_size - 1
    print(f"fetching {info.compress_size / 1e9:.2f} GB (compressed) for {target}", flush=True)
    # The compressed member is fetched in ranges into a local file that a rerun continues (the server
    # drops long transfers now and then), then inflated locally.
    packed = target.with_suffix(".deflate")
    have = packed.stat().st_size if packed.exists() else 0
    step = 64 << 20
    with open(packed, "ab") as handle:
        while have < info.compress_size:
            stop = min(have + step, info.compress_size) - 1
            for attempt in range(10):
                try:
                    request = urllib.request.Request(URL, headers={"Range": f"bytes={start + have}-{start + stop}"})
                    with urllib.request.urlopen(request, timeout=120) as response:
                        data = response.read()
                    break
                except OSError as error:
                    print(f"  retry after {error}", flush=True)
            else:
                raise SystemExit("download failed; rerun to continue")
            handle.write(data)
            handle.flush()
            have += len(data)
            print(f"  {have / 1e9:.2f} GB", flush=True)
    inflater = zlib.decompressobj(-15)
    partial = target.with_suffix(".part")
    with open(packed, "rb") as source, open(partial, "wb") as out:
        while chunk := source.read(1 << 24):
            out.write(inflater.decompress(chunk))
        out.write(inflater.flush())
    partial.rename(target)
    packed.unlink()
    print("done")


if __name__ == "__main__":
    main()
