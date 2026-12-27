"""Verify the bundled CC0 sources offline or restore them with --fetch."""

import argparse
import hashlib
import subprocess
import tempfile
import urllib.request
from pathlib import Path

import foliage

ROOT = Path(__file__).resolve().parents[1] / "assets" / "scans"
CDN = "https://dl.polyhaven.org/file/ph-assets/"
SKY = "kloofendal_48d_partly_cloudy_puresky"
HDR_SHA = "3061c00a16ecae748e84fd6c44c04804f539c118bb66325db858bad87b11bf88"


def download(path, expected):
    request = urllib.request.Request(CDN + path, headers={"User-Agent": "WorldAfterUs/0.1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        data = response.read()
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError(f"Source file changed at {path}")
    return data


def hemisphere():
    # Reduce one stop in linear HDR before quantisation to retain cloud relief.
    # Rebuilding byte for byte requires FFmpeg 7.1.5, ImageMagick 7.1.1-43 Q16 and matching JPEG libs.
    hdr = download(f"HDRIs/hdr/4k/{SKY}_4k.hdr", HDR_SHA)
    with tempfile.TemporaryDirectory() as temp:
        src = Path(temp) / "sky.hdr"
        dst = Path(temp) / "sky.jpg"
        src.write_bytes(hdr)
        linear = Path(temp) / "sky.ppm"
        subprocess.run(
            ["ffmpeg", "-nostdin", "-loglevel", "error", "-i", src,
             "-vf", "crop=4096:1024:0:0,exposure=exposure=-1,format=rgb48be",
             "-vcodec", "ppm", "-frames:v", "1", linear], check=True
        )
        subprocess.run(
            ["magick", linear, "-set", "colorspace", "RGB", "-colorspace", "sRGB",
             "-quality", "96", dst], check=True
        )
        return dst.read_bytes()


def sources():
    """Map each checked-in path to an exact Poly Haven file location."""
    walls = {"brick_wall_005", "stone_brick_wall_001", "worn_cracked_plaster",
             "plaster_brick_01"}
    surfaces = walls | {"asphalt_01", "bark_brown_01", "concrete_floor_02",
                        "forest_leaves_02", "green_metal_rust", "rusty_metal_02",
                        "red_oak_veneer", "aerial_mud_1", "aerial_grass_rock"}
    for asset in sorted(surfaces):
        for channel in ("diff", "nor_gl", "rough", "disp"):
            if channel == "disp" and asset not in walls:
                continue
            name = f"{asset}_{channel}_1k.jpg"
            original = name.replace("leaves_02_diff_", "leaves_02_diffuse_")
            yield name, f"Textures/jpg/1k/{asset}/{original}"
    for asset, size in (
        ("old_tyre", "4k"), ("dry_branches_medium_01", "8k"),
        ("croissant", "8k"), ("carrot_cake", "8k"),
        ("Shelf_01", "4k"), ("WoodenTable_01", "4k"),
    ):
        folder = f"objects/{asset}/"
        # The 1K exports refer to the original, resolution-independent buffer.
        yield folder + asset + ".bin", f"Models/gltf/{size}/{asset}/{asset}.bin"
        yield folder + asset + "_1k.gltf", f"Models/gltf/1k/{asset}/{asset}_1k.gltf"
        for channel in ("diff", "nor_gl", "arm"):
            name = f"{asset}_{channel}_1k.jpg"
            yield folder + "textures/" + name, f"Models/jpg/1k/{asset}/{name}"
    yield "kloofendal.jpg", None


def check(fetch=False):
    entries = (ROOT / "SHA256SUMS").read_text(encoding="ascii").splitlines()
    files = dict(sources())
    digests = {name: digest for digest, name in (line.split() for line in entries)}
    if files.keys() != digests.keys() or len(entries) != len(files):
        raise ValueError("Scan manifest does not match the embedded source set")
    for name, source in files.items():
        digest = digests[name]
        path = ROOT / name
        if fetch:
            data = hemisphere() if source is None else download(source, digest)
        else:
            data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"Checksum mismatch in {name}")
        if fetch:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
    print(f"Verified {len(files)} embedded surface, model and sky files")
    foliage.check(fetch)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fetch", action="store_true")
    check(parser.parse_args().fetch)
