"""Generate the target's Rust crate and font notices from locked package metadata."""

import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LICENSES = ROOT / "licenses"
MATCH = re.compile("LICENSE|LICENCE|COPYING|UNLICENSE|NOTICE|COPYRIGHT", re.IGNORECASE)
ALLOWED = {
    "0BSD",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "CC0-1.0",
    "ISC",
    "MIT",
    "MIT-0",
    "Unicode-3.0",
    "Unlicense",
    "Zlib",
    "LLVM-exception",
    "AND",
    "OR",
    "WITH",
}


def metadata(target):
    args = ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target]
    return json.loads(subprocess.check_output(args, cwd=ROOT))


def generate(meta):
    packages = sorted((p for p in meta["packages"] if p["source"]), key=lambda p: p["id"])
    roots = {p["name"]: Path(p["manifest_path"]).parent for p in packages}
    apache = roots["bevy"] / "LICENSE-APACHE"
    texts = {}
    lines = [
        "The World After Us / Third-party notices",
        "",
        "This inventory includes build tools and target dependencies. Equal texts",
        "are printed once, with the corresponding reference after each component.",
        "The Rust standard library notices are included separately.",
        "",
        "Weather / NOAA National Centers for Environmental Information",
        "Portland International Jetport, Maine, station USW00014764.",
        "1991-2020 U.S. Climate Normals and GHCN-Daily observations.",
        "The simulation converts the daily record to a repeating 360-day calendar.",
        "Local Climatological Data 72606014764 for temperature, wind and humidity.",
        "https://www.ncei.noaa.gov/data/local-climatological-data/access/",
        "NOAA CO-OPS Portland tide station 8418150, verified heights relative to MSL.",
        "https://tidesandcurrents.noaa.gov/stationhome.html?id=8418150",
        "Processed observations include estimates and missing data. No NOAA endorsement.",
        "https://www.ncei.noaa.gov/data/global-historical-climatology-network-daily/access/USW00014764.csv",
        "",
        "Calibration / Harvard Forest, CC0 1.0",
        "O'Keefe and VanScoy, HF003 v37, https://doi.org/10.6073/pasta/bc5d2c15df4fa81aeadcd59ed7580c91",
        "Boose and VanScoy, HF001 v35, https://doi.org/10.6073/pasta/00eae8d70316abe9b27a18760093d3fb",
        "Sullivan, Ducey and Palace, HF339 v3, https://doi.org/10.6073/pasta/4de496ce2e8e3d0ce1242edfd1a0b4bd",
        "The app uses fitted parameters. Original observations are test inputs.",
        "",
    ]

    def add(path):
        text = path.read_text(encoding="utf-8-sig").strip()
        if not text:
            raise ValueError(f"Empty notice in {path.name}")
        ident = texts.setdefault(text, len(texts) + 1)
        return f"[{ident}]"

    for p in sorted((ROOT / "assets" / "fonts").glob("*-OFL.txt")):
        lines.append(f"{p.name.split('-')[0]} / SIL Open Font License 1.1  {add(p)}")
    for source in ("CREDITS.txt", "foliage/CREDITS.txt"):
        lines += ["", (ROOT / "assets" / "scans" / source).read_text(encoding="utf-8")]
    lines += ["", "Rust packages", ""]
    for p in packages:
        name = p["name"]
        desc = f"{name}-{p['version']}"
        expr = p["license"] or ""
        if not expr or set(re.findall(r"[a-zA-Z0-9.-]+", expr)) - ALLOWED:
            raise ValueError(f"Review license for {desc} ({expr})")
        root = Path(p["manifest_path"]).parent
        paths = sorted(f for f in root.iterdir() if f.is_file() and MATCH.match(f.name))
        if name == "bevy_mikktspace":
            paths.append(LICENSES / "mikktspace.txt")
        if not paths:
            extra = LICENSES / (desc + ".txt")
            if extra.is_file():
                paths = [extra]
            elif expr == "MIT-0" and name.startswith("encase_"):
                paths = [roots["encase"] / "LICENSE"]
            elif "Apache-2.0" in expr and "AND" not in expr:
                paths = [apache]
            elif expr == "MIT" and (name.startswith("objc") or name in {"block2", "dispatch"}):
                paths = [LICENSES / "objc-mit.txt", LICENSES / "objc2.md"]
            else:
                raise ValueError(f"Missing license file for {desc}")
        refs = " ".join(add(path) for path in paths)
        project = p["repository"] or f"https://crates.io/crates/{name}"
        lines.extend([f"{desc}  /  {expr}  {refs}", f"    {project}"])
    for text, ident in texts.items():
        lines.extend(["", "-" * 72, f"[{ident}]", "", text])
    print(f"Included notices for {len(packages)} Rust packages and three typefaces")
    return "\n".join(lines) + "\n"
