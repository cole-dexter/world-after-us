"""Record the street material comparisons in the native app, one take at a time."""

import argparse
import json
from pathlib import Path
import subprocess

from render_log import check_renderer

CAR = ([1.62, 1.15, 15.55], [4.54, 0.78, 11.89])
WHEEL = ([2.58, 0.6, 13.82], [4.28, 0.51, 12.78])
BAKERY = ([-5.48, 1.69, 4.64], [-10.2, 1.86, 12.93])
CINEMA = ([3.6, 1.91, 9.51], [10.1, 4.09, -0.1])
ARCADE = ([-4.3, 1.55, 18.71], [-7.1, 4.7, 8.12])
STREET = ([-1.78, 1.69, 18.48], [0.2, 5.6, -15.0])
YEAR = 360 * 86_400
VIEWS = {
    "street": [CAR, WHEEL, BAKERY, CINEMA, ARCADE, STREET],
    "high": [STREET, CAR, CINEMA],
    "clearing": [
        ([20.77, 0.74, -20.88], [20.26, 0.3, -21.44]),
        ([19.8, 0.84, -21.9], [20.26, 0.3, -21.44]),
        ([20.93, 1.27, -20.73], [20.26, 0.22, -21.44]),
    ],
    "growth": [
        CAR,
        ([21.04, 0.83, -20.78], [20.26, 0.29, -21.44]),
        ([-3.55, 0.6, 9.58], [-4.25, 0.14, 9.37]),
        ([15.2, 0.76, 3.08], [15.35, 0.27, 2.25]),
        STREET,
        WHEEL,
    ],
}


def track(take):
    # Repeat each pose for temporal history. The gallery uses the last frame.
    seconds = {"growth": 80 * YEAR, "clearing": 80 * YEAR + 20 * 3600}.get(take, 0)
    return {
        "fps": 24,
        "frames": [
            dict(eye=eye, focus=focus, view=1, seconds=seconds)
            for eye, focus in VIEWS[take]
            for _ in range(6 if take == "high" else 5)
        ],
    }


def record(binary, directory, take):
    directory.mkdir(parents=True, exist_ok=True)
    sequence = directory / f"{take}.json"
    data = track(take)
    with sequence.open("x", encoding="utf-8") as out:
        json.dump(data, out)
    high = take == "high"
    command = [
        binary, "--windowed", "--size", "1920x1080" if high else "1280x720",
        "--high" if high else "--medium", "--hide-ui", "--seed", "1979",
        "--sequence", sequence,
    ]
    log = sequence.with_suffix(".log")
    with log.open("xb") as out:
        subprocess.run(command, stdout=out, stderr=subprocess.STDOUT, check=True)
    check_renderer(log.read_text(encoding="utf-8", errors="replace").splitlines())
    folder = sequence.with_suffix(".frames")
    for i in range(len(data["frames"])):
        if (folder / f"{i:06}.png").stat().st_size < 30_000:
            raise ValueError(f"Unexpectedly small image at frame {i}")
    print(f"Verified {len(data['frames'])} native frames in {folder}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("directory", type=Path)
    parser.add_argument("take", choices=VIEWS)
    args = parser.parse_args()
    record(args.binary.resolve(), args.directory.resolve(), args.take)
