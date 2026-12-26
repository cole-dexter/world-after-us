"""Verify or restore the five CC0 foliage texture pairs."""

import argparse
import hashlib
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / "assets" / "scans" / "foliage"
CDN = "https://dl.polyhaven.org/file/ph-assets/Models/jpg/1k/"
SHEETS = {
    "island_tree_01": "_leaves",
    "pine_tree_01": "_twig",
    "shrub_01": "",
    "fern_02": "",
    "grass_medium_01": "",
}


def check(fetch=False):
    entries = (ROOT / "SHA256SUMS").read_text(encoding="ascii").splitlines()
    hashes = {name: digest for digest, name in (line.split() for line in entries)}
    if len(entries) != 2 * len(SHEETS):
        raise ValueError("Expected a diffuse and alpha map for each foliage sheet")
    for model, part in SHEETS.items():
        for channel in ("diff", "alpha"):
            name = f"{model}{part}_{channel}_1k.jpg"
            path = ROOT / name
            if fetch:
                source = urllib.request.Request(
                    f"{CDN}{model}/{name}", headers={"User-Agent": "WorldAfterUs/0.1"}
                )
                with urllib.request.urlopen(source, timeout=60) as response:
                    data = response.read()
            else:
                data = path.read_bytes()
            if hashlib.sha256(data).hexdigest() != hashes.get(name):
                raise ValueError(f"Checksum mismatch in {name}")
            if fetch:
                path.write_bytes(data)
    print(f"Verified {len(entries)} foliage maps")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fetch", action="store_true")
    check(parser.parse_args().fetch)
