"""Acquire NOAA observations for reproducible offline Portland climate runs.

Uses the public CO-OPS verified harbour series in local standard time and
the airport LCD archive. This developer tool is never called by the game.
"""
from __future__ import annotations

import argparse
import calendar
import hashlib
from pathlib import Path
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "district" / "data"
YEARS = range(1991, 2021)
COOPS = "https://api.tidesandcurrents.noaa.gov/api/prod/datagetter?"
AIR = "https://www.ncei.noaa.gov/data/local-climatological-data/access"
STATION = "72606014764"


def observations():
    """CSV filename, public URL and required first line."""
    for y in YEARS:
        yield f"air-{y}.csv", f"{AIR}/{y}/{STATION}.csv", b'"STATION","DATE"'
        params = f"begin_date={y}0101&end_date={y}1231&station=8418150&product=hourly_height"
        yield (f"water-{y}.csv", COOPS + params + "&datum=MSL&time_zone=lst&units=metric&format=csv",
               b"Date Time, Water Level")
    for y, m in [(2007, 4), (2018, 1), (2018, 3)]:
        ym = f"{y}{m:02d}"
        params = f"begin_date={ym}01&end_date={ym}{calendar.monthrange(y, m)[1]}"
        yield (f"fine-{ym}.csv", COOPS + params + "&station=8418150&product=water_level"
               "&datum=MSL&time_zone=lst&units=metric&format=csv", b"Date Time, Water Level")


def acquire(folder, download):
    folder.mkdir(parents=True, exist_ok=True)
    entries = []
    for key, url, header in observations():
        dst = folder / key
        if download and not dst.exists():
            time.sleep(1)
            print("NOAA", key, flush=True)
            tmp = dst.with_suffix(".part")
            request = subprocess.run(
                ["curl", "--fail", "-LsS", "--retry", "3", "--max-time", "150",
                 "--output", tmp, url], check=False)
            if request.returncode == 0 and tmp.read_bytes().startswith(header):
                tmp.replace(dst)
            else:
                print("Missing", key, flush=True)
                continue
        data = dst.read_bytes()
        if not data.startswith(header) or len(data)<50000:
            raise ValueError(f"{key} has an unexpected schema")
        entries.append(f"{hashlib.sha256(data).hexdigest()}  {key}\n")
    if len(entries) != sum(1 for _ in observations()):
        raise ValueError("Missing station records")
    return "".join(entries).encode()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--download", action="store_true")
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    report = acquire(args.folder, args.download)
    dest = DATA / "station-inputs.sha256"
    if args.write:
        dest.write_bytes(report)
    elif dest.read_bytes() != report:
        raise ValueError("Inputs differ from the documented release. Check for NOAA revisions.")
    print(len(report.splitlines()), "NOAA inputs verified")
