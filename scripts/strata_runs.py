"""Reproduce the offline Bellwater century survey on a local machine.

No CI jobs, network requests or concurrent writes to the same file.
Python 3.10+. Set CARGO_TARGET_DIR outside the checkout if needed.
"""

import argparse
import concurrent.futures
import csv
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
SEEDS = (1979, 1066, 7, 29, 274, 4413, 523609, 2024)
COASTS = ("Bellwater", "Sheltered", "Exposed")
OBSERVED = ("Historical", "Gauge", "Hourly")


def tidal_design():
    for seed in (1979, 829, 5017):
        for trial in (0, 17, 18):
            yield "Exposed", seed, trial


def design():
    yield from ((name, 1979, 0) for name in COASTS + OBSERVED)
    for n in range(1, 17):
        for seed in SEEDS[:2]:
            yield "Bellwater", seed, n
    for seed in SEEDS[1:]:
        for name in COASTS:
            yield name, seed, 0


def digest(p):
    with p.open("rb") as stream:
        return hashlib.sha256(stream.read()).hexdigest()


def fingerprint():
    district = ROOT / "district"
    files = [ROOT / "Cargo.lock", ROOT / "rust-toolchain.toml", district / "Cargo.toml",
             district / "examples" / "survey.rs"]
    for sub in ("src", "data"):
        files.extend(p for p in (district / sub).rglob("*") if p.is_file())
    return {p.relative_to(ROOT).as_posix(): digest(p) for p in sorted(files)}


def prepare(output):
    """Never reuse results from a different solver or silently mix binaries."""
    executable = "survey.exe" if os.name == "nt" else "survey"
    output.mkdir(exist_ok=True, parents=True)
    source = fingerprint()
    path = output / "inputs.json"
    if path.exists():
        old = json.loads(path.read_text())
        if old["source"] != source or digest(output / executable) != old["binary"]:
            raise ValueError("Inputs changed. Select a new results directory.")
    else:
        subprocess.run(["cargo", "build", "--release", "--locked", "-p", "district",
                        "--example", "survey"], cwd=ROOT, check=True)
        target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
        built = target / "release" / "examples" / executable
        if fingerprint() != source:
            raise ValueError("Source changed during the build.")
        shutil.copy2(built, output / executable)
        metadata = {"source": source, "binary": digest(built),
                    "rust": subprocess.check_output(["rustc", "-Vv"], cwd=ROOT, text=True)}
        path.write_text(json.dumps(metadata, indent=2) + "\n")
    return output / executable


def run(output, executable, case):
    climate, seed, trial = case
    tag = f"{climate}-{seed}-{trial:02}"
    result = output / tag
    if result.exists():
        receipt = json.loads((result / "timing.json").read_text())
        if any(digest(result / key) != value for key, value in receipt["outputs"].items()):
            raise ValueError(f"Modified results at {tag}")
        return
    print("Starting", tag, flush=True)
    with tempfile.TemporaryDirectory(dir=output) as directory:
        folder = Path(directory) / "survey"
        folder.mkdir()
        start = time.monotonic()
        with (folder / "visits.csv").open("wb") as log:
            subprocess.run([executable, climate, str(seed), str(trial), "--balance",
                            "--save=end.json", "--census=forest.csv"], cwd=folder,
                           stdout=log, check=True)
        elapsed = time.monotonic() - start
        with (folder / "visits.csv").open() as stream:
            end = list(csv.DictReader(stream))[-1]
        if (int(end["year"]) != 1000 or float(end["worst_step_mm"]) >= 1e-4
                or abs(float(end["error_kg"])) > 0.05):
            raise ValueError(f"Budget error at {tag}")
        receipt = {"run_seconds": elapsed,
                   "outputs": {p.name: digest(p) for p in sorted(folder.iterdir())}}
        (folder / "timing.json").write_text(json.dumps(receipt, indent=2) + "\n")
        folder.rename(result)
        print("Complete", tag, f"{elapsed:.2f} s", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--jobs", type=int, choices=range(1, 17), default=2)
    subset = parser.add_mutually_exclusive_group()
    subset.add_argument("--marsh", action="store_true", help="Three matched tidal supply runs per seed")
    subset.add_argument("--reference", action="store_true", help="Only the three reference coasts")
    args = parser.parse_args()
    output = args.out.resolve()
    executable = prepare(output)
    cases = list(tidal_design() if args.marsh else design())
    if args.reference:
        cases = cases[:3]
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        list(pool.map(lambda case: run(output, executable, case), cases))


if __name__ == "__main__":
    main()
