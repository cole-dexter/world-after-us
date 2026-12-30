# Build, package and test

A portable ZIP already contains everything the program reads from this project. [Quick start](QUICKSTART.txt) is also included inside the ZIP. The instructions below are for building, testing or recording from source.

Surface maps, plant samples, glTFs and typefaces are embedded in the executable. The packager runs [offline map verification](CREDITS.md#photographic-material-sources). Reproducing the sky conversion from the original HDR also uses FFmpeg and ImageMagick.

## Requirements

Use a checkout that contains `Cargo.lock` and Git history. The packager records the current commit. Start with a clean tree and build the exact revision you intend to package. Downloaded source archives without a `.git` directory can still run Cargo.

* [Rust 1.101.0](https://doc.rust-lang.org/stable/releases.html) via rustup, including rustfmt and Clippy. [The toolchain file](../rust-toolchain.toml) selects the version automatically.
* [Bevy 0.20.1](https://docs.rs/crate/bevy/0.20.1) with native rendering, keyboard, mouse, gamepad and UI. The [manifest](../Cargo.toml) selects individual features. Both workspace crates use the 2024 edition. The checked-in lockfile fixes transitive packages.
* Git and Python 3.10 or later for packaging. The scripts use the Python standard library. The optional MP4 encoder needs FFmpeg with libx264.
* A native graphics driver for running the window. A display is unnecessary for the model tests, the CPU fixture or `--verify`.
* Internet access for the initial toolchain, system packages and Cargo fetch. There is no resource download at application startup.

**Windows x64.** Install the Visual Studio C++ build tools and Windows SDK, including the resource compiler. Use the x64 MSVC Rust host. For the portable build, set the following in PowerShell before invoking Cargo. CI builds with this flag to link the C runtime statically.

```powershell
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = "-C target-feature=+crt-static"
rustc -vV
```

**Apple silicon.** Use an arm64 shell with the Xcode command-line tools, `codesign` and the native `aarch64-apple-darwin` Rust host. The Mac package includes a Finder app with a local ad hoc signature. There is no Developer ID signature or Apple notarization.

**Linux x64.** Use an X11 session or XWayland, a Vulkan driver, ALSA and libudev. The Ubuntu CI build uses the packages below. The second line of packages adds a software Vulkan driver and a virtual display for testing. For actual exploration use the Vulkan driver for your graphics card.

```sh
sudo apt-get update
sudo apt-get install -y build-essential pkg-config git python3 libasound2-dev libudev-dev libx11-dev libxi-dev libxrandr-dev libxkbcommon-x11-0 libvulkan1
sudo apt-get install -y mesa-vulkan-drivers xvfb xauth xdotool
```

## Build and check the checkout

Run from the repository root. On platforms where the interpreter is named `python`, substitute that for `python3`. On memory-constrained build machines reduce parallelism with `CARGO_BUILD_JOBS=2`.

```sh
rustup toolchain install 1.101.0 --profile minimal --component rustfmt,clippy
rustc -vV
python3 scripts/fonts.py
python3 scripts/scans.py
cargo fmt --all --check
cargo build --release --locked
cargo test --workspace --release --locked
cargo clippy --workspace --all-targets --release --locked -- -D warnings
cargo run --release --locked -- --verify
cargo run --release --locked
```

The first Bevy build compiles the render stack and can take several minutes. A focused model run is much smaller.

```sh
cargo test --release --locked -p district
cargo run --release --locked -p district --example century -- 1979
```

The example uses the same 20-block model as the desktop. It checks the final state, rewinds to a non-boundary second and verifies exact restoration. See [measurement notes](BENCHMARKS.md) for interpretation.

## Make a portable copy

```sh
python3 scripts/package.py
```

The packager verifies the fonts, generates target-specific [notices](CREDITS.md), creates a ZIP and a SHA-256 sidecar under `dist`, extracts the binary into a temporary directory, compares executable hashes and launches it with `--verify`. That mode exercises serialization, replay and mesh attributes without a window. Add `--display-test` on a machine with a display to require a real window readback and PNG. Running an explicit cross-target package on the wrong host skips executing it.

Each folder contains `BUILD.txt` with the target, Git revision, rustc details and executable digest. The sidecar covers the whole ZIP. Check the filename against the expected platform and compare the digest to the one supplied for that workflow run. Do this before running a downloaded review build.

```powershell
Get-FileHash .\The-World-After-Us-0.1.0-windows-x64.zip -Algorithm SHA256
Get-Content .\The-World-After-Us-0.1.0-windows-x64.zip.sha256
```

```sh
# Linux, from the directory holding the ZIP and its matching sidecar
sha256sum -c The-World-After-Us-0.1.0-linux-x64.zip.sha256
# macOS
shasum -a 256 -c The-World-After-Us-0.1.0-macos-arm64.zip.sha256
```

Unpack the entire directory. Double-click the Windows executable, open the Mac app, or run `./world-after-us` from the extracted Linux folder. If an extractor drops the Unix execute bit, use `chmod +x world-after-us` on Linux. The binaries use the host OS, windowing and graphics stack. No Rust installation or working copy of this repository is required.

The [workflow](../.github/workflows/desktop.yml) runs on pushed feature revisions, main and pull requests. Same-repository feature PRs reuse the push run for the actual head commit. Look for that commit in [Native desktop](https://github.com/cole-dexter/world-after-us/actions/workflows/desktop.yml). Actions run at pinned commits with read-only repository contents and no persistent checkout credentials. Review artifacts have a 30-day retention setting. GitHub may require sign-in to download them. The workflow does not publish a release or merge changes.

## Strata preview packages

Build locally from a clean review checkout with the commands above. The preview contains sixteen reference saves generated by the executable, including three coast scenarios at year 1,000. Keep them beside the executable in `Bellwater/`. Use the reference host for the saved visits in both packages. Regeneration takes several minutes. When working outside the checkout, use absolute paths for both the executable and its destination.

```sh
cargo build --release --locked
mkdir -p dist/Bellwater
target/release/world-after-us --make-field dist/Bellwater
python3 scripts/package.py --preview-points dist/Bellwater
```

For an x64 Windows cross-build on Linux, install the MinGW-w64 x64 compiler, resource compiler and binutils, including `x86_64-w64-mingw32-strip`. Use the pinned Rust toolchain.

```sh
rustup target add x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
cargo build --locked --release --target x86_64-pc-windows-gnu
python3 scripts/package.py --target x86_64-pc-windows-gnu --preview-points dist/Bellwater
```

The packager checks the visit headers, records the Git commit and tree, hashes the embedded visit files, compares every extracted file, and runs `--verify` on the native host. The optional `--revision` accepts a local commit only if its Git tree is identical. A successful cross-build still needs a Windows launch test. Both preview builds are unsigned.

For a Linux software Vulkan regression, extract the ZIP and set `app` to the absolute executable path. Use fresh output directories. The command below injects keyboard input into the normal Bevy systems on an offscreen texture. It does not exercise the window manager, controller hardware or presentation to a physical display.

```sh
"$app" --verify
python3 scripts/rehearsal.py --binary "$app" --directory dist/keyboard
"$app" --field 14 --high --offscreen --size 800x450 --profile 12 --capture dist/quay.png
"$app" --field 11 --write-point dist/point.json
"$app" --restore dist/point.json --write-point dist/reopened.json
cmp dist/point.json dist/reopened.json
```

Use the [tidal meadow instructions](MARSH.md) to run nine matched sediment scenarios and the photo error check.

To repeat the [previous 59-case design](evidence/README.md) on the current solver and audit its visits, follow the commands below. Results for tidal coasts will differ from version 9. This is optional and CPU intensive. It runs on the local machine and makes no network requests once the Rust dependencies are in the cache.

```sh
python3 scripts/strata_runs.py dist/runs --jobs 3
python3 scripts/field_tables.py dist/runs dist/tables --points dist/Bellwater
```

## Linux desktop regression

Use an isolated X server. The tests send real mouse and keyboard input to a window and change its fullscreen state. This example targets Debian or Ubuntu on x86-64. Look under `/usr/share/vulkan/icd.d/` if the software driver's JSON filename differs. Omit the `VK_DRIVER_FILES` line to test the normal system driver.

```sh
export WGPU_BACKEND=vulkan
export VK_DRIVER_FILES="$(find /usr/share/vulkan/icd.d -name 'lvp*.json' -print -quit)"
export XDG_RUNTIME_DIR="$(mktemp -d)"
screen="-screen 0 1920x1080x24 -nolisten tcp"
xvfb-run -a -s "$screen" python3 scripts/package.py --display-test
archive=dist/The-World-After-Us-0.1.0-linux-x64.zip
xvfb-run -a -s "$screen" python3 scripts/first_launch.py "$archive" dist/first
xvfb-run -a -s "$screen" python3 scripts/desktop_test.py "$archive" dist/session --full
xvfb-run -a -s "$screen" python3 scripts/desktop_test.py "$archive" dist/light --lighting
xvfb-run -a -s "$screen" python3 scripts/desktop_test.py "$archive" dist/failure --collapse
xvfb-run -a -s "$screen" python3 scripts/desktop_test.py "$archive" dist/seasons --seasons
xvfb-run -a -s "$screen" python3 scripts/desktop_test.py "$archive" dist/water --watershed
```

* `first_launch.py` opens the freshly extracted executable with no flags, a fresh data directory and a PATH without Rust. It captures the opening, saves a point and quits using Ctrl+Q.
* `desktop_test.py --watershed` saves a wet autumn, checks retained leaves and cellar water, selects the historical station record, inspects the new district, restores the original and compares the complete saved simulation.
* `desktop_test.py --seasons` opens the time panel, visits the four noons with R, saves October, reverses to January from April with Shift R, then restores October. It checks the clock, camera, resident detail levels and vertex counts.
* `desktop_test.py --lighting` changes presets and camera views in one running process. It captures the harbour on Balanced, the tram on High and Ultra, then the bakery on Low, then quits.
* `desktop_test.py --full` drives a second extraction at 800 × 450. It checks pointer capture and release, movement, flight, landmark jumps, block eviction, time travel, saved data, menus, settings, overlays, keyboard navigation, the mouse dial, all presets and exit. It writes native images, renderer logs and a per-frame trace. The display tests [check the renderer log](../scripts/render_log.py) for shader and validation failures even if the process produced a PNG and exited successfully.
* `--collapse` starts five simulated seconds before a known transition for seed 1979 and lets the simulation cross the boundary at real time. It checks that the event count changes, fragments are in flight and then settle. The date is a regression fixture in the test, absent from the model.

## Still images and film

The program accepts `--seed`, `--view 1..6`, `--year 0..1000` and additive `--days`, `--hours` and `--seconds`. The total cannot exceed year 1,000. For example, start at the final anniversary with `--year 1000`. Use `--climate historical` for the repeating 1991–2020 observations. Also available are `--windowed`, `--size WIDTHxHEIGHT`, `--paused`, `--hide-ui`, `--low`, `--medium` and `--high`. To keep preferences and saves separate, set `WORLD_AFTER_US_HOME` to a new directory.

```sh
app=target/release/world-after-us
"$app" --windowed --medium --size 1280x720 --days 1 --hide-ui --capture before.png
"$app" --windowed --medium --size 1280x720 --year 100 --days 1 --hide-ui --capture after.png
python3 scripts/field_views.py "$app" dist/field watershed
python3 scripts/field_views.py "$app" dist/field squall
python3 scripts/field_views.py "$app" dist/field seasons
python3 scripts/field_views.py "$app" dist/field colour
python3 scripts/walkthrough.py "$app" dist/rehearsal --sample
python3 scripts/walkthrough.py "$app" dist/film --encode
```

The commands require a display. In headless Linux prefix each command with `xvfb-run -a -s "$screen"` using the setup above. Choose a fresh output directory for each recording. A still exits once the settled window is written. The [watershed track](WATERSHED.md) has six stops on Balanced and squall has two on High. The seasons and colour tracks have four each on Balanced. Each stop records four frames. Frames 000003, 000007, 000011 and 000015 give the four noons on the seasons track. The cinema and car on the colour track are frames 000007 and 000011. The [seasonal comparison](PHENOLOGY.md) lists the source revisions. The rehearsal records 13 frames across the route. The full pass records 768 native PNGs and encodes 32 seconds at 24 fps without audio. This is an offline capture. Playback rate says nothing about interactive performance. Allow several gigabytes of temporary space and substantial time on a software renderer.

To keep the PNGs and encode later, omit `--encode` on the full pass. The following commands use the saved track and all 768 frames without opening another window. Move any previous MP4 out of the way first. The script refuses to overwrite it. FFmpeg needs the libx264 encoder. The resulting movie has one H.264 video stream with BT.709 color tags. Use the optional probe to check the stream, length and frame count.

```sh
python3 scripts/walkthrough.py --encode-only dist/film
ffprobe -v error -show_entries stream=codec_name,nb_frames,duration,color_space,color_primaries,color_transfer dist/film/The-World-After-Us.mp4
```

The script sends a camera track to `--sequence`. The JSON contains `fps` and a `frames` list. Each entry specifies elapsed `seconds`, a one-based landmark `view`, and three-component `eye` and `focus` positions in metres. All entries use the live simulation. Lighting is eased between poses within a shot. Output is placed beside the JSON in a new folder with the extension `.frames`. The recorder refuses an existing output folder. Escape or Ctrl+Q cancels a pass.
