"""Verify the bundled CC0 sources offline or restore them with --fetch."""

import argparse
import hashlib
import subprocess
import tempfile
import urllib.request
from pathlib import Path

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


def check(fetch=False):
    entries = (ROOT / "SHA256SUMS").read_text(encoding="ascii").splitlines()
    if len(entries) != 16:
        raise ValueError("Expected five map triples and one sky")
    for line in entries:
        digest, name = line.split()
        path = ROOT / name
        if not fetch:
            data = path.read_bytes()
        elif name == "kloofendal.jpg":
            data = hemisphere()
        else:
            asset = name.removesuffix("_1k.jpg").removesuffix("_diff").removesuffix(
                "_nor_gl").removesuffix("_rough")
            source = name.replace("leaves_02_diff_", "leaves_02_diffuse_")
            data = download(f"Textures/jpg/1k/{asset}/{source}", digest)
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"Checksum mismatch in {name}")
        if fetch:
            path.write_bytes(data)
    print(f"Verified {len(entries)} embedded maps")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fetch", action="store_true")
    check(parser.parse_args().fetch)
