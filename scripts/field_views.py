"""Record the light, storm and succession gallery from the running desktop app."""
import argparse
import json
from pathlib import Path
import subprocess

from material_views import CAR, CINEMA, STREET, YEAR
from render_log import check_renderer

STORM = (34 * 24 + 13) * 3600
GUTTER = ([1.62, 1.3, 15.55], [3.65, 0.08, 12.7])
QUAY = ([115.7, 5.1, 17.9], [155.0, 3.95, -32.0])
# Four noon stops reached by pressing R in a new world.
NOONS = [(55 + 90 * i) * 86400 - (4 * 3600 + 24 * 60) for i in range(4)]
COUNTER = ([-9.18, 1.83, 8.03], [-10.70, 1.505, 7.73])
BAKERY = ([-7.4, 1.76, 6.83], [-10.7, 1.46, 7.72])
INLET = ([117.43, 1.42, 3.23], [116., 0.035, 2.0])
TRACKS = {
    "watershed": [(0, BAKERY), (0, COUNTER), (135 * 86400 - 4 * 3600, STREET),
                  (175 * 86400, INLET), (75 * YEAR, BAKERY), (103 * YEAR, STREET)],
    "squall": [(STORM, STREET), (STORM, GUTTER)],
    "bakery": [(0, COUNTER), (0, BAKERY)],
    "seasons": [(t, STREET) for t in NOONS],
    "colour": [(145 * 86400, STREET), (145 * 86400, CINEMA),
               (155 * 86400, CAR), (239 * 86400 + 21 * 3600, STREET)],
    "light": [(0, STREET), (0, CAR), (0, CINEMA), (3 * 3600, STREET),
              (STORM, STREET), (STORM, GUTTER)],
    "growth": [(80 * YEAR, CAR), (150 * YEAR, STREET),
               (300 * YEAR, STREET), (1000 * YEAR, STREET)],
    "tide": [(0, QUAY), (18 * 3600, QUAY)],
}


def record(binary, directory, take):
    directory.mkdir(parents=True, exist_ok=True)
    sequence = directory / f"{take}.json"
    # A change of view ID cuts temporal weather interpolation between dates.
    frames = [
        dict(eye=eye, focus=focus, view=1 + (i % 6), seconds=seconds)
        for i, (seconds, (eye, focus)) in enumerate(TRACKS[take])
        for _ in range(4)
    ]
    with sequence.open("x", encoding="utf-8") as out:
        json.dump(dict(fps=24, frames=frames), out)
    log = sequence.with_suffix(".log")
    with log.open("xb") as out:
        subprocess.run([
            binary, "--windowed", "--high" if take == "squall" else "--medium",
            "--size", "1280x720", "--hide-ui",
            "--seed", "1979", "--sequence", sequence,
        ], stdout=out, stderr=subprocess.STDOUT, check=True)
    check_renderer(log.read_text(encoding="utf-8", errors="replace").splitlines())
    folder = sequence.with_suffix(".frames")
    for i in range(len(frames)):
        if (folder / f"{i:06}.png").stat().st_size < 30_000:
            raise ValueError(f"Unexpectedly small image at frame {i}")
    print(f"Verified {len(frames)} native frames in {folder}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("directory", type=Path)
    parser.add_argument("take", choices=TRACKS)
    args = parser.parse_args()
    record(args.binary.resolve(), args.directory.resolve(), args.take)
