"""Check the two embedded typefaces and their notices. --fetch restores pinned originals."""

import argparse
import hashlib
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / "assets" / "fonts"
GOOGLE = (
    "https://raw.githubusercontent.com/google/fonts/d50d12f162efc7bde4ce60f64b03949c56c9f317/ofl/"
)
BEVY = "https://raw.githubusercontent.com/bevyengine/bevy/a0577b5c6a7b208719dd761c5c6a7a539e472a97/assets/fonts/"
FILES = [
    (
        "Atkinson.ttf",
        GOOGLE + "atkinsonhyperlegible/AtkinsonHyperlegible-Regular.ttf",
        "7fb917c89019896d0b52ee84b7cbb3304c18cb90b19a62f5e32712bd23e97669",
    ),
    (
        "Atkinson-OFL.txt",
        GOOGLE + "atkinsonhyperlegible/OFL.txt",
        "f32d22b3908fcad2c86a74000614ec22e6a7f66ea7e867e616026a27aebdc143",
    ),
    (
        "Newsreader.ttf",
        GOOGLE + "newsreader/Newsreader%5Bopsz,wght%5D.ttf",
        "8a08d13f8a6c0d51be379a60af84f945f65369a67e509ee3c3bdcc421254d7c1",
    ),
    (
        "Newsreader-OFL.txt",
        GOOGLE + "newsreader/OFL.txt",
        "fdfad38143ec470553cae82a1e45320bdd1b9ec70415d37bd0171051d8a4ded8",
    ),
    (
        "FiraMono-OFL.txt",
        BEVY + "FiraMono-LICENSE",
        "587dd9548304fd421cd254f7550bd101c1250ffc95417f2f7f92d55b44ecbe53",
    ),
]


def check(fetch=False):
    for name, url, digest in FILES:
        path = ROOT / name
        if fetch:
            with urllib.request.urlopen(url, timeout=45) as response:
                data = response.read()
        else:
            data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"Checksum mismatch in {name}")
        if fetch:
            ROOT.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        print(f"Verified {name}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fetch", action="store_true")
    check(parser.parse_args().fetch)
