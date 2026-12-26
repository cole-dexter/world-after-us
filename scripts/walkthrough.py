"""Record real, fully settled desktop frames. Optionally encode a silent film with FFmpeg."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

FPS = 24
DAY = 86400
YEAR = 360 * DAY
STREET = [-1.78, 1.69, 18.48]
CLOCK = [0.2, 5.6, -15.0]


def between(a, b, f):
    return [x + (y - x) * f for x, y in zip(a, b)]


def route():
    frames = []

    def glide(view, length, year, day, a, b, focus_a, focus_b):
        for i in range(length * FPS):
            u = i / (length * FPS - 1)
            t = u * u * (3.0 - 2.0 * u)
            frames.append(
                dict(
                    seconds=year * YEAR + day * DAY + i // FPS,
                    view=view,
                    eye=between(a, b, t),
                    focus=between(focus_a, focus_b, t),
                )
            )

    glide(
        5,
        4,
        0,
        0,
        [115.5, 5.6, 18.6],
        [116.75, 6.7, 13.1],
        [157.0, 3.8, -31.0],
        [155.0, 3.95, -32.0],
    )
    glide(
        6,
        4,
        0,
        1,
        [-5.81, 1.64, 3.3],
        [-5.32, 1.76, 5.38],
        [-10.34, 1.82, 12.85],
        [-10.43, 1.91, 12.88],
    )
    glide(1, 4, 0, 1, [-1.86, 1.71, 22.45], STREET, [0.3, 5.86, -15.0], CLOCK)
    # A fixed tripod, one observation every year on the same spring afternoon.
    # The display rate changes at the ends. The world integrates all the ticks.
    for i in range(10 * FPS):
        t = i / (10 * FPS - 1)
        year = round(100 * t * t * (3 - 2 * t))
        frames.append(dict(seconds=year * YEAR + DAY + 4, view=1, eye=STREET, focus=CLOCK))
    glide(
        2, 5, 148, 3, [-18.8, 34.6, 33.3], [-11.2, 37.1, 31.2], [3.1, 13.6, -8.1], [2.9, 10.2, -9.2]
    )
    glide(1, 5, 216, 4, STREET, [-1.14, 1.78, 13.5], CLOCK, [0.1, 3.82, -15.4])
    return frames


def capture(args, plan, track):
    plan.parent.mkdir(parents=True, exist_ok=True)
    with plan.open("x") as f:
        json.dump(track, f, separators=(",", ":"))
    with tempfile.TemporaryDirectory() as home:
        subprocess.run(
            [
                args.executable.resolve(),
                "--sequence",
                plan,
                "--windowed",
                "--" + args.preset,
                "--size",
                args.size,
                "--seed",
                "1979",
            ],
            env=dict(os.environ, WORLD_AFTER_US_HOME=home),
            check=True,
        )


def record(args):
    folder = args.folder.resolve()
    movie = folder / "The-World-After-Us.mp4"
    if args.encode or args.encode_only:
        if movie.exists():
            raise SystemExit(f"{movie} already exists. Move it before encoding again.")
        try:
            encoders = subprocess.check_output(["ffmpeg", "-hide_banner", "-encoders"])
        except (OSError, subprocess.CalledProcessError):
            encoders = b""
        if b"libx264" not in encoders.split():
            raise SystemExit(
                "FFmpeg with libx264 is needed to encode the film. Omit --encode for PNGs."
            )
    frames = route()
    if args.sample:
        frames = [frames[n] for n in [0, 95, 96, 191, 192, 287, 351, 410, 527, 528, 647, 648, 767]]
    plan = folder / "bellwater.json"
    track = {"fps": FPS, "frames": frames}
    if args.encode_only:
        try:
            recorded = json.loads(plan.read_bytes())
        except (OSError, ValueError):
            recorded = None
        if recorded != track:
            raise SystemExit("This folder does not contain the full Bellwater camera track.")
    else:
        capture(args, plan, track)
    output = plan.with_suffix(".frames")
    for i in range(len(frames)):
        image = output / f"{i:06}.png"
        if not image.is_file() or image.stat().st_size < 30_000:
            raise SystemExit(f"Incomplete frame {image.name}")
    print(f"Verified {len(frames)} PNGs in {output}", flush=True)
    if args.encode or args.encode_only:
        subprocess.run(
            [
                "ffmpeg",
                "-v",
                "error",
                "-xerror",
                "-n",
                "-framerate",
                str(FPS),
                "-i",
                output / "%06d.png",
                "-frames:v",
                str(len(frames)),
                "-an",
                "-vf",
                # FFmpeg 7 can discard output color options while negotiating
                # the PNG conversion. Mark the converted frames themselves.
                "scale=in_range=full:out_range=limited:out_color_matrix=bt709,"
                "setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709",
                "-metadata",
                "title=The World After Us / Bellwater",
                "-c:v",
                "libx264",
                "-preset",
                "slow",
                "-pix_fmt",
                "yuv420p",
                "-crf",
                "16",
                "-movflags",
                "+faststart",
                movie,
            ],
            check=True,
        )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path, nargs="?", help="Desktop app for recording")
    parser.add_argument("folder", type=Path, help="Folder for the camera track and PNGs")
    parser.add_argument("--preset", choices=["low", "medium", "high"], default="medium")
    parser.add_argument("--size", default="1280x720")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--sample", action="store_true", help="Check the framing with 13 stills")
    mode.add_argument("--encode", action="store_true", help="Also encode MP4 with FFmpeg")
    mode.add_argument("--encode-only", action="store_true", help="Use a complete existing capture")
    options = parser.parse_args()
    if options.encode_only and options.executable:
        parser.error("Use --encode-only with just the recording folder.")
    if not options.encode_only and not options.executable:
        parser.error("Recording needs both the executable and a new folder.")
    record(options)
