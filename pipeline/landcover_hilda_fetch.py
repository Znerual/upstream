"""Fetch the HILDA+ states file (1899-2019, 1 km) from PANGAEA without unpacking the whole archive.

The 7.9 GB zip holds two deflate-compressed members; only `*_states.nc` (2.7 GB) is needed.
The script reads the zip's central directory by HTTP range requests, then streams that one
member through zlib to data/raw/hilda/ (needs about 2.8 GB of disk). Format handling only.

Source: Winkler, K., Fuchs, R., Rounsevell, M., Herold, M. (2020): HILDA+ Global Land Use
Change between 1960 and 2019 (vGLOB-1.0-f netCDF with the 1899-2019 extension), PANGAEA,
doi:10.1594/PANGAEA.921846, licence CC BY 4.0. Paper: Nature Communications 12, 2501 (2021).

Usage: uv run --project pipeline python -I pipeline/landcover_hilda_fetch.py [OUT_DIR]
"""

import io
import pathlib
import struct
import sys
import urllib.request
import zipfile
import zlib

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
            urllib.request.Request(self.url, headers={"Range": f"bytes={self.pos}-{end}"})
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
    print(f"streaming {info.compress_size / 1e9:.2f} GB to {target}", flush=True)
    request = urllib.request.Request(URL, headers={"Range": f"bytes={start}-{end}"})
    inflater = zlib.decompressobj(-15)
    partial = target.with_suffix(".part")
    written = 0
    with urllib.request.urlopen(request) as response, open(partial, "wb") as handle:
        while chunk := response.read(1 << 20):
            handle.write(inflater.decompress(chunk))
            written += len(chunk)
        handle.write(inflater.flush())
    if written != info.compress_size:
        raise SystemExit("incomplete download")
    partial.rename(target)
    print("done")


if __name__ == "__main__":
    main()
