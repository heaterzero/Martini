"""Export the Martini Windows payload without changing the compiled binaries."""
# SPDX-License-Identifier: GPL-3.0-or-later
import argparse
import hashlib
import os
from pathlib import Path
import re
import shutil
import tempfile
import zipfile

NAMES = {"vodka.exe": "martini.exe", "vodka-launcher.exe": "martini-launcher.exe"}
MAX_TOTAL = 1024 * 1024 * 1024
MEMBER = re.compile(r"[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_.-]+)*\Z")


def digest(archive, info):
    h = hashlib.sha256()
    with archive.open(info) as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.digest()


def export(source, destination):
    source, destination = Path(source), Path(destination)
    if source.resolve() == destination.resolve():
        raise ValueError("Source and output must be different archives")
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".martini-export-", dir=destination.parent) as temp:
        staged = Path(temp) / "payload.zip"
        with zipfile.ZipFile(source) as old:
            members = old.infolist()
            names = set()
            expected = {}
            total = 0
            for info in members:
                name = info.filename
                if (info.is_dir() or not MEMBER.fullmatch(name)
                        or any(p in (".", "..") or p.endswith(".") for p in name.split("/"))
                        or name.lower() in names):
                    raise ValueError(f"Unexpected or duplicate portable member: {name}")
                names.add(name.lower())
                total += info.file_size
                if total > MAX_TOTAL:
                    raise ValueError("Portable payload exceeds size limit")
                if name.lower().endswith(".exe") and name not in NAMES:
                    raise ValueError(f"Unexpected executable: {name}")
                renamed = NAMES.get(name, name)
                expected[renamed] = (info, info.file_size)
            if not all(name in {i.filename for i in members} for name in NAMES):
                raise ValueError("Missing exact legacy executable pair")
            if len(expected) != len(members):
                raise ValueError("Renamed members collide")
            with zipfile.ZipFile(staged, "x", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as new:
                for name, (info, size) in expected.items():
                    with old.open(info) as src, new.open(name, "w") as dst:
                        shutil.copyfileobj(src, dst, length=1024 * 1024)
            with zipfile.ZipFile(staged) as new:
                if set(new.namelist()) != set(expected) or len(new.infolist()) != len(expected):
                    raise ValueError("Exported member list differs")
                for name, (info, size) in expected.items():
                    actual = new.getinfo(name)
                    if actual.file_size != size or digest(new, actual) != digest(old, info):
                        raise ValueError(f"Export changed payload bytes: {name}")
        os.replace(staged, destination)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    export(args.source, args.destination)
    print("Verified Martini executable names and unchanged payload bytes")


if __name__ == "__main__":
    main()
