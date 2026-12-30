"""Assemble a portable build, checksum it and run the binary from a fresh extraction."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import plistlib
import shutil
import struct
import sys
import subprocess
import tempfile
import zipfile

import fonts
import scans
import notices
from render_log import check_renderer

ROOT = notices.ROOT
LABELS = {
    "x86_64-unknown-linux-gnu": "linux-x64",
    "x86_64-pc-windows-msvc": "windows-x64",
    "x86_64-pc-windows-gnu": "windows-x64-gnu",
    "aarch64-apple-darwin": "macos-arm64",
}


def sha256(path):
    with path.open("rb") as f:
        digest = hashlib.sha256()
        for chunk in iter(lambda: f.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def command(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def mac_bundle(root, src, version, native):
    bundle = root / "The World After Us.app"
    contents = bundle / "Contents"
    exe = contents / "MacOS" / src.name
    exe.parent.mkdir(parents=True)
    shutil.copy2(src, exe)
    icon = contents / "Resources" / "Bellwater.icns"
    icon.parent.mkdir()
    png = (ROOT / "assets" / "bellwater.png").read_bytes()
    assert struct.unpack(">II", png[16:24]) == (256, 256)
    icon.write_bytes(struct.pack(">4sI4sI", b"icns", len(png) + 16, b"ic08", len(png) + 8) + png)
    (contents / "Info.plist").write_bytes(
        plistlib.dumps(
            {
                "CFBundleDisplayName": "The World After Us",
                "CFBundleName": "The World After Us",
                "CFBundleIdentifier": "com.coledexter.worldafterus",
                "CFBundleIconFile": icon.name,
                "CFBundleExecutable": exe.name,
                "CFBundleVersion": version,
                "CFBundleShortVersionString": version,
                "CFBundlePackageType": "APPL",
                "CFBundleInfoDictionaryVersion": "6.0",
                "NSHighResolutionCapable": True,
            }
        )
    )
    if native:
        # No developer identity, Apple service or credentials. Ad hoc only.
        subprocess.run(
            ["codesign", "--force", "--timestamp=none", "--sign", "-", bundle], check=True
        )
    return exe


def check_display(executable, path, env):
    # Redirect all three handles explicitly. A GUI-subsystem executable can
    # otherwise start with no usable stdout or stderr on Windows.
    args = [executable, "--low", "--size", "800x450", "--trace", "--capture", path]
    with tempfile.TemporaryFile() as log:
        with subprocess.Popen(
            args,
            cwd=executable.parent,
            env=env,
            stdin=subprocess.DEVNULL,
            stdout=log,
            stderr=subprocess.STDOUT,
        ) as proc:
            try:
                # The hosted Windows software adapter can spend several
                # minutes rendering a capture and closing the window.
                warp = os.name == "nt" and env.get("WGPU_FORCE_FALLBACK_ADAPTER") == "1"
                proc.wait(timeout=600 if warp else 180)
            except subprocess.TimeoutExpired:
                if sys.platform == "darwin":
                    # Limit the sample to this test's own process, and report
                    # only the first lines of its main thread on a timeout.
                    sample = Path(env["WORLD_AFTER_US_HOME"]).parent / "app.sample"
                    subprocess.run(
                        ["sample", str(proc.pid), "2", "10", "-file", sample],
                        timeout=15,
                        check=False,
                    )
                    if sample.exists():
                        trace = sample.read_text(errors="replace").partition("Call graph:")[2]
                        print("\n".join(trace.splitlines()[:38]))
                raise
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait()
                log.seek(0)
                lines = log.read().decode(errors="replace").splitlines()
                frames = [line for line in lines if line.startswith("FRAME ")]
                for line in [s for s in lines if not s.startswith("FRAME ")][-56:]:
                    print(line)
                if frames:
                    frame = json.loads(frames[-1][6:])
                    print(f"{len(frames)} frames / last geometry queue {frame['pending']}")
                if path.is_file():
                    print(f"Window readback / {path.name} / {path.stat().st_size} bytes")
            if proc.returncode != 0:
                raise RuntimeError(f"Window exited with status {proc.returncode}")
    check_renderer(lines)
    data = path.read_bytes()
    if (
        not data.startswith(b"\x89PNG")
        or not data.endswith(b"IEND\xaeB`\x82")
        or len(data) < 30_000
    ):
        raise RuntimeError("Empty or missing window readback")
    print("Extracted executable rendered a window, saved a PNG and exited successfully")


def attach_visits(source, directory):
    """Copy only the 16 reference points, never player slots or settings."""
    year = 360 * 86400
    bakery = 16050 * 86400
    stops = [("Bellwater", when) for when in
             (0, bakery-21600, bakery+64800, *(n*year for n in (70, 118, 171, 250, 1000, 1000)))]
    stops.extend([("Sheltered", 1000*year), ("Exposed", 1000*year),
                  ("Gauge", 494443080), ("Gauge", 494465400),
                  ("Hourly", 494443080), ("Hourly", 57272935), ("Hourly", 57607386)])
    directory.mkdir()
    for i, (climate, seconds) in enumerate(stops, start=1):
        src = source / f"{i:02}.json"
        obj = json.loads(src.read_bytes())
        world = obj["world"]
        fields = ("version", "seed", "trial", "climate", "seconds")
        if tuple(world[k] for k in fields) != (10, 1979, 0, climate, seconds):
            raise ValueError(f"Reference point {i} has the wrong date, model or climate")
        if set(obj) != {"camera", "world"} or len(world["cells"]) != 4636:
            raise ValueError(f"Invalid save envelope in point {i}")
        shutil.copyfile(src, directory / src.name)


def package(args):
    fonts.check()
    scans.check()
    rust = command("rustc", "-vV")
    host = next(line.split()[1] for line in rust.splitlines() if line.startswith("host: "))
    target = args.target or host
    meta = notices.metadata(target)
    version = next(p["version"] for p in meta["packages"] if p["name"] == "world-after-us")
    revision = command("git", "rev-parse", "--verify", "--end-of-options",
                       args.revision + "^{commit}")
    tree = command("git", "rev-parse", revision + "^{tree}")
    if tree != command("git", "rev-parse", "HEAD^{tree}"):
        raise ValueError("Revision does not match the checked out source tree")
    if args.preview_points:
        subprocess.run(["git", "diff", "--quiet", revision, "--"], cwd=ROOT, check=True)
    edition = f"Strata-preview-{revision[:10]}" if args.preview_points else version
    tag = f"The-World-After-Us-{edition}-{LABELS[target]}"
    binary = "world-after-us" + (".exe" if "windows" in target else "")
    base = Path(meta["target_directory"])
    if args.target:
        base /= target
    src = base / "release" / binary
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    archive = out / f"{tag}.zip"
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder) / tag
        root.mkdir()
        if "apple" in target:
            exe = mac_bundle(root, src, version, target == host)
        else:
            exe = root / binary
            shutil.copy2(src, exe)
        if "linux" in target:
            subprocess.run(["strip", "--strip-unneeded", exe], check=True)
        if "windows-gnu" in target:
            subprocess.run(["x86_64-w64-mingw32-strip", "--strip-unneeded", exe], check=True)
        if args.preview_points:
            attach_visits(args.preview_points, exe.parent / "Bellwater")
        shutil.copy2(ROOT / "LICENSE", root)
        shutil.copy2(ROOT / "docs" / "QUICKSTART.txt", root)
        (root / "THIRD-PARTY.txt").write_bytes(notices.generate(meta).encode())
        doc = Path(command("rustc", "--print", "sysroot")) / "share" / "doc" / "rust"
        shutil.copy2(doc / "COPYRIGHT-library.html", root)
        for item in ["MIT.txt", "Apache-2.0.txt"]:
            shutil.copy2(doc / "licenses" / item, root / ("Rust-" + item))
        build = (f"The World After Us {edition}\n{target}\n{revision}\nTree {tree}\n{rust}\n\n"
                 f"{sha256(exe)}  {exe.relative_to(root).as_posix()}\n")
        if args.preview_points:
            for path in sorted((exe.parent / "Bellwater").glob("*.json")):
                build += f"{sha256(path)}  {path.relative_to(root).as_posix()}\n"
        (root / "BUILD.txt").write_bytes(build.encode())
        if "windows" in target:
            (root / "Start in Low.cmd").write_bytes(
                b'@echo off\r\nstart "" "%~dp0world-after-us.exe" --low --windowed --size 960x540\r\n'
            )
        files = sorted(p for p in root.rglob("*") if p.is_file())
        with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as z:
            for path in files:
                # Make packaging of the same binary independent of mtimes and umask.
                info = zipfile.ZipInfo(
                    f"{tag}/{path.relative_to(root).as_posix()}", (2026, 1, 1, 0, 0, 0)
                )
                info.create_system = 3
                info.external_attr = (0o100755 if path == exe else 0o100644) << 16
                info.compress_type = zipfile.ZIP_DEFLATED
                with path.open("rb") as f, z.open(info, "w") as member:
                    shutil.copyfileobj(f, member, length=1 << 20)
        installed = sum(p.stat().st_size for p in files)
        print(f"{archive.name} / {archive.stat().st_size} bytes / {installed} bytes installed")
        print(f"Executable / {exe.stat().st_size} bytes / {sha256(exe)}")
        with zipfile.ZipFile(archive) as z:
            z.extractall(Path(folder) / "unpacked")
        unpacked = Path(folder) / "unpacked" / tag
        for original in files:
            if sha256(original) != sha256(unpacked / original.relative_to(root)):
                raise RuntimeError(f"Extracted file differs from original {original.name}")
        restored = Path(folder) / "unpacked" / tag / exe.relative_to(root)
        restored.chmod(0o755)
        if sha256(restored) != sha256(exe):
            raise RuntimeError("Incorrect extracted binary")
        if target == host:
            if "apple" in target:
                subprocess.run(
                    ["codesign", "--verify", "--strict", restored.parents[2]], check=True
                )
            clean = dict(os.environ, WORLD_AFTER_US_HOME=str(Path(folder) / "visitor"))
            subprocess.run(
                [restored, "--verify"], cwd=restored.parent, env=clean, check=True, timeout=120
            )
            print("Extracted executable passed --verify")
            if args.display_test:
                path = Path(folder) / f"{target}.png"
                check_display(restored, path, clean)
                shutil.copy2(path, out / path.name)
        else:
            print(f"Cross-built on {host}. Only ZIP extraction and binary integrity verified.")
    checksum = f"{sha256(archive)}  {archive.name}\n"
    print(checksum, end="")
    archive.with_suffix(".zip.sha256").write_bytes(checksum.encode())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", choices=LABELS, help="Use a cargo build --target output")
    parser.add_argument("--output", type=Path, default=ROOT / "dist")
    parser.add_argument("--preview-points", type=Path,
                        help="Bundle the 16 reference visits generated with --make-field")
    parser.add_argument("--revision", default="HEAD",
                        help="Exact local source revision with the same Git tree as HEAD")
    parser.add_argument("--display-test", action="store_true")
    package(parser.parse_args())
