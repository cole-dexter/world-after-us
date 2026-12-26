"""Run an extracted Linux ZIP with no application arguments in a fresh Xvfb session."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import zipfile

from desktop_test import xdo
from render_log import check_renderer


def test(archive, results):
    results.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as temp:
        with zipfile.ZipFile(archive) as z:
            z.extractall(temp)
        executable = next(Path(temp).glob("*/world-after-us"))
        executable.chmod(0o755)
        # Keep the real desktop's Vulkan driver paths. Expose no Rust tools.
        home = Path(temp) / "visitor"
        env = dict(
            os.environ,
            WORLD_AFTER_US_HOME=str(home),
            PATH="/usr/bin:/bin",
            RUST_LOG="info,wgpu_core=warn,wgpu_hal=warn,naga=warn",
        )
        log = results / "launch.log"
        started = time.monotonic()
        with log.open("wb") as f:
            process = subprocess.Popen(
                [executable], cwd=executable.parent, env=env, stdout=f, stderr=subprocess.STDOUT
            )

            def wait(label, ready, timeout=180):
                deadline = time.monotonic() + timeout
                while time.monotonic() < deadline:
                    if process.poll() is not None:
                        raise RuntimeError(f"Unexpected exit before {label}. See {log}")
                    if ready():
                        print(f"{time.monotonic() - started:.2f}s  {label}", flush=True)
                        return
                    time.sleep(0.1)
                raise TimeoutError(f"Timed out waiting for {label}. See {log}")

            try:
                wait("Default launch ready", lambda: b"READY " in log.read_bytes())
                window = xdo("search", "--name", "^The World After Us$").splitlines()[0]
                xdo("windowfocus", "--sync", window)
                xdo("key", "F12")

                def captured():
                    return any(
                        p.read_bytes().endswith(b"IEND\xaeB\x60\x82")
                        for p in (home / "captures").glob("*.png")
                    )

                wait("Saved default window", captured)
                image = next((home / "captures").glob("*.png"))
                assert image.stat().st_size > 30_000
                shutil.copy2(image, results / "launch.png")
                xdo("key", "F5")
                point = home / "point-1.json"
                wait("Saved default world", point.is_file)
                world = json.loads(point.read_text())["world"]
                assert world["seed"] == 1979 and len(world["cells"]) > 4000
                xdo("keydown", "ctrl")
                xdo("key", "q")
                assert process.wait(timeout=60) == 0
                check_renderer(log.read_text(errors="replace").splitlines())
                print("PASS  No-argument launch and clean exit", flush=True)
            finally:
                xdo("keyup", "ctrl")
                if process.poll() is None:
                    process.terminate()
                    process.wait(timeout=15)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("results", type=Path)
    args = parser.parse_args()
    test(args.archive.resolve(), args.results.resolve())
