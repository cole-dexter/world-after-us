# Measuring Bellwater

See [Strata preview verification](evidence/README.md) for the current desktop test and limitations. The earlier measurements below describe their named revisions.

## Watershed preview

The [build source](https://github.com/cole-dexter/world-after-us/commit/50c80d9bbe6d61cb0aac5478eac8e145af6d3742) uses Rust 1.101.0 and the locked release profile. Both unsigned local ZIPs include their Git revision and executable digest in BUILD.txt. These previews have the same package version as the older public v0.1.0 downloads. Check the revision or ZIP digest to distinguish them.

| Target | ZIP bytes | Installed bytes | SHA-256 of ZIP |
| --- | ---: | ---: | --- |
| Linux x64 | 58,578,182 | 120,615,723 | `d2034fb81329400ecc18263bdad6bdd5edc9ff9d5541365acba444c2f7359df1` |
| Windows x64 GNU | 64,912,819 | 127,682,122 | `b9ca91e82fb37762d79d7cb9260a7f193e5a42e88a680a2a82dd89d549e2ad4f` |

Both extracted executables passed `--verify` with seed 1979 and 7,719,775 geometry vertices in the fixture. On Linux the no-argument launch on Balanced reached the opening view at 151.26 s with 2,052,637 vertices and 250 batches. The app wrote a screenshot at 190.99 s, saved the world at 197.58 s and exited through Ctrl Q. The [gallery](WATERSHED.md) used the same application before a one-character climate-label correction. The High storm view reported 2,740,896 vertices and 274 batches.

The local release suite passed all **134 tests** at the packaged revision. We ran 131 tests together and the three with `millennium` in their names in parallel test binaries. The preceding build also passed all 134 in one workspace run. Formatting, Clippy with warnings denied, Python linting and asset checks passed. The [observation import](CALIBRATION.md#reproduce-the-checks) reproduced all three embedded data files byte for byte.

A second Linux extraction on Low at 800 × 450 saved a day-175 district with 1.981 kg of leaves at inlet 2377 and water in cellars. The [desktop test](BUILD.md#linux-desktop-regression) cycled all five climate choices, created a Portland 1991-2020 district, enabled the inspector, restored the first save, then saved it again. The two complete simulation states compared equal. The window closed cleanly. On Windows x64 GNU, the executable imported no separate MinGW runtime DLL. Under Wine 10 it rendered a 960 × 540 Balanced frame and exited normally.

The display runs used Xvfb, Mesa 25.0.7 llvmpipe Vulkan and a Linux VM with four CPUs of quota on AMD EPYC 9V74, shared with compilation, other renders and tests. There was no sound device. These wall times include contention and software shader compilation. They cannot establish GPU speed or first-launch time on a gaming PC. We did not test physical GPUs, a controller, a native Windows installation or macOS for this preview.

### A thousand years with connected drainage

Run `cargo run --release --locked -p district --example century` for the model without rendering. The [simulation revision](https://github.com/cole-dexter/world-after-us/commit/11b1ef085d44c7a4dc62a22b405cf0c0532f3742) reached year 1,000 in **224.547 seconds** on this shared host. This is one run, with changing load. It kept 101 checkpoints, restored year 53 plus one model month and 1,337 seconds in **656.308 ms**, and matched the original year-1,000 state exactly on returning to the end. The final serialized snapshot was 3,992,428 bytes.

| Elapsed years | Living stands | Standing bay floors | Accumulated failures |
| ---: | ---: | ---: | ---: |
| 0 | 232 | 1,268 | 0 |
| 75 | 682 | 1,172 | 96 |
| 100 | 964 | 837 | 431 |
| 300 | 2,237 | 61 | 1,207 |
| 500 | 2,504 | 4 | 1,264 |
| 1,000 | 2,666 | 0 | 1,268 |

Counts refer to seed 1979 in Bellwater. A lost floor can leave a footing, collapsed concrete or buried material. A stand represents the dominant tree in a site. The [water and leaf audit](COUPLING.md#reproduce-the-balances) holds the initial stand and buildings fixed for a separate one-year test. The [field comparison](CALIBRATION.md) describes where measurements are available.

## Seasonal crowns

Local preview builds used [8b2ca2e](https://github.com/cole-dexter/world-after-us/commit/8b2ca2e2eaf96d49bacf7203952dba7d4deb1fe9), Rust 1.101.0 and the locked release profile. The follow-up documentation commit adds the [paired climate diagnostic](PHENOLOGY.md#thirty-paired-springs). The comparison ran twice with identical CSV output. The embedded weather table matched all 60 selected values from NOAA station USW00014764. Neither check measures the accuracy of the leaf thresholds in nature.

| Target | ZIP bytes | Installed bytes | SHA-256 of ZIP |
| --- | ---: | ---: | --- |
| Linux x64 | 51,947,097 | 113,697,974 | `5f1b60fb7afa4183a2f2efecf0f5fd295a46844cd19811bce4f12d937323a0ff` |
| Windows x64 GNU | 58,340,250 | 120,822,613 | `075b6b6143dc03361c0a3945ec98337c5c1ae369462b02c5c2cb1cf3feb862fa` |

These are unsigned development packages. Check the source commit in BUILD.txt to distinguish them from release downloads. Both extracted executables passed `--verify` with 7,109,502 geometry vertices on the verification fixture. The Windows package had no separate MinGW runtime dependency. Wine 10 rendered the opening camera at 960 × 540 on Balanced, saved a PNG and exited.

On Linux, the no-argument executable from a fresh extraction reached the opening view in 84.31 s, wrote a screenshot at 100.83 s, saved a world at 104.80 s and closed through Ctrl Q. Other software renderers and tests shared the same four-CPU VM described below. The display runs used Xvfb and Mesa 25.0.7 llvmpipe Vulkan. The machine had no audio output and the application continued silently. This environment cannot establish physical GPU performance or verify native Windows drivers, controller hardware or macOS. [Reproduce the desktop checks](BUILD.md#linux-desktop-regression).

A second extraction on Low at 800 × 450 recorded 130 frames in the keyboard test. All four visits retained the original camera pose and paused at noon. The resident blocks stayed at four near, zero middle and sixteen distant once each view settled. After stepping back and loading the October save, the program exited normally through Ctrl Q.

| Visit | Static vertices on first visit | Repeat visit |
| --- | ---: | ---: |
| July | 1,423,711 | — |
| October | 1,431,149 | 1,431,149 after F9 |
| January | 1,415,394 | 1,415,394 after Shift R |
| April | 1,427,950 | — |

Matching counts check that the expected amount of geometry returned. They cannot establish pixel identity. A separate unit test checks that sampling late in one five-day interval preserves the number of vertices in a leaf drift.

## Storms, forest succession and structural loads

The [revision 5 code](https://github.com/cole-dexter/world-after-us/commit/8ee16361ad364780d5fa3f6452473296a3735cb5) ran locally on Linux x86-64 in a shared Debian VM with an AMD EPYC 9V74, a four-CPU quota and 16 GiB memory limit. Builds used the locked Rust 1.101.0 release profile and Bevy 0.20.1. Other build and rendering work shared the machine, so durations on this page can vary significantly.

The [century example](../district/examples/century.rs) started a fresh district using seed 1979 and the default Bellwater climate. These are cumulative wall times for one run with no window or graphics. Peak resident memory was 87,944 KiB. The full run used 72,000 five-day updates and 12,000 monthly updates.

| Year | Elapsed | Standing bay floors | Occupied tree sites |
| ---: | ---: | ---: | ---: |
| 0 | 0 s | 1,268 | 232 |
| 100 | 5.951 s | 919 | 895 |
| 300 | 18.498 s | 76 | 1,930 |
| 500 | 29.632 s | 6 | 2,136 |
| 1,000 | 58.845 s | 0 | 2,213 |

Rewind to year 53 plus one month and 1,337 seconds took 337.864 ms. Returning to the final checkpoint reproduced the snapshot exactly. The timeline retained 101 checkpoints and the final JSON snapshot occupied 3,408,875 bytes. The [material census](DECAY.md#reproduce-the-default-run) and [tree census](LIVING.md#reproduce-a-census) give more detail.

Reproduce this run and the [water budget](HYDROLOGY.md) locally from the repository root.

```sh
cargo run --release --locked -p district --example century -- 1979
cargo run --release --locked -p district --example storm_check -- 10
```

### Desktop and audio

The Linux x64 ZIP was 51,900,936 bytes and extracted to 113,573,607 bytes. An unconfigured launch of the extracted binary with no application arguments reached the default scene, saved a PNG and a world, and exited cleanly with **Ctrl Q**. The 104 s startup time includes shader processing and heavy contention from other software graphics sessions. The test machine did not have a physical GPU. The renderer was Mesa Vulkan llvmpipe, LLVM 19.1.7 (256 bits), under Xvfb.

A 20-frame profile of the paused opening street on Low at 800 × 450 used two llvmpipe threads, with a second renderer and the Windows cross-build sharing the VM. Median frame interval was 1,689.93 ms and the 95th percentile was 2,913.64 ms. The app's main-world updates measured 10.816 and 55.688 ms at those percentiles. Peak process residency, including the software renderer, was 1,579,392 KiB. The scene reported 224 static batches and 232 trees. This short, CPU-rendered test is too slow for interactive exploration and cannot establish performance on a discrete GPU. Repeat on the target machine with a fresh data directory.

```sh
target/release/world-after-us --windowed --paused --low --size 800x450 --profile 20
```

The full [desktop test](../scripts/desktop_test.py) drove a separate copy of the same Linux release executable before symbol stripping. It recorded 330 frames of input and state, from walking and flying through switching climates, all four graphics presets, fullscreen, the guided tour and a clean exit. At Low, 20 resident blocks on Tideway fell to 14 at the eastern breakwater and returned to 20. Across the run the worker queued at most four concurrent block tasks and the scene uploaded at most three finished blocks per frame. The test observed 394 block completions with 32.04 seconds of summed mesh work, which includes parallel tasks. From year 100 the visit to year 1,000 took 145.26 s for the clock and another 30.70 s for meshes to settle under software rendering. A save at the limit restored correctly after a jump to year 23.

| Settled opening view | Near / middle / distant blocks | Static vertices |
| --- | --- | ---: |
| Low | 4 / 0 / 16 | 1,418,517 |
| Balanced | 4 / 10 / 6 | 1,747,597 |
| High | 6 / 14 / 0 | 2,427,394 |
| Ultra | 10 / 10 / 0 | 3,284,534 |

When the advanced presets were enabled, wgpu emitted a portability warning about a vertex position without `@invariant` in a pipeline using equal-depth comparisons. The session rendered and returned to Low successfully. Small differences in depth between passes may still cause visual artefacts on some drivers.

A second test ran the **extracted** Linux executable at 800 × 450 on Low. It began five simulated seconds before the bakery failed on day 27,630. The test detected a new floor loss, observed fragments in flight, waited for them to settle and exited cleanly. The default district also passed a headless mesh check across all three geometry levels with 7,104,630 vertices inspected. That count combines detail levels that are never all displayed at once.

The Windows x64 GNU ZIP was 58,305,825 bytes and extracted to 120,712,454 bytes. Its dependency table had no external MinGW runtime DLLs. Under Wine 10 on the same Linux machine, the extracted executable passed `--verify` with the same 7,104,630 vertices and rendered a 960 × 540 Balanced view of Tideway. It saved the PNG and exited cleanly. The scene reported 1,747,597 static vertices and 246 batches. This tests the cross-build under Wine, without measuring Windows graphics drivers.

The default session handled a missing sound device by continuing in silence. A separate private ALSA loopback exercised the output callback at 48 kHz. Over 96,000 stereo frames, 95,955 had differing left and right samples. RMS level was −26.35 dBFS. The test muted and reopened the stream with **B**. This verifies routing and level at the software device. Speakers, physical controllers and native Windows hardware were unavailable.

## Continuing decay after collapse in revision 4

A local Linux release run of the century example on the four-vCPU workspace reached year 1,000 in 22.266 seconds. It rewound to year 53 plus one month and 1,337 seconds in 53.141 ms. The final snapshot serialized to 2,328,294 bytes. The measurements exclude rendering. The newer measurements above supersede this timing. These model timings vary with concurrent loads.

## A thousand years in the previous model

One local Linux release run of `cargo run --locked --release -p district --example century` reached year 500 in 8.490 seconds and year 1,000 in 15.381 seconds. Rewinding to year 53 plus one month and 1,337 seconds took 34.9 ms. Returning to the final checkpoint restored an identical snapshot. The timeline held 101 checkpoints and the last snapshot took 2,019,552 bytes in JSON. These timings exclude rendering and loading the application.

The default seed (1979) had 1,472 sites with trees at year 500, 1,494 at year 900 and 1,424 at year 1,000. All 1,268 floor failures had already happened by year 500. The district continues to evolve after the last collapse.

## Earlier development build

[Source revision 66f696e](https://github.com/cole-dexter/world-after-us/commit/66f696e7acaa3311ec3b4b630307f16c7cdb8b8c) adds snow, subdaily thermal forcing, structural shade and photographic materials. The Linux release profile ZIP measured 35,148,995 bytes, with 95,875,923 bytes extracted. The local test ran with the same software Vulkan environment described below. No physical GPU was available.

With concurrent rendering workloads on this VM, two runs of `cargo run --locked --release -p district --example century` reached year 100 in 1.55 and 4.58 seconds and year 500 in 10.16 and 15.32 seconds. Each restored the exact final state after rewinding to year 53 plus one month and 1,337 seconds. The rewind took 66.9 and 112.8 ms. The history had 51 checkpoints. With seed 1979, 1,196 tree sites and 669 standing bay floors remained at year 100. The first bakery floor loss occurred on day 20,040. These results describe this particular simulation and are sensitive to host scheduling.

## Earlier measurements for v0.1.0

These are local measurements from 26 December 2026 at [aaf2ebb](https://github.com/cole-dexter/world-after-us/commit/aaf2ebbc73084038ba7f65afca19e54755c3d2d1), using the default district and seed 1979. They include a **software renderer**. The window was slow enough that these results are useful mainly for finding bottlenecks, checking budgets and reproducing the measurements. Test on the intended graphics card before choosing a preset for an installation.

| Component | Test environment |
| --- | --- |
| Machine | Linux x86-64 virtual machine, AMD EPYC 9V74, 5 visible processors, 4 CPU quota, 16 GiB memory limit |
| Build | Debian 13, pinned Rust 1.101.0, Bevy 0.20.1, locked release profile |
| Display | Xvfb, 1920 × 1080, 24-bit depth, one window, scale factor 1 |
| Renderer | Vulkan, Mesa llvmpipe 25.0.7, LLVM 19.1.7, 256 bits, warm shader cache |
| Measurement | Monotonic wall time, maximum resident set from GNU time. Resident memory includes the software renderer. No physical GPU memory was measured. |

## Simulation without a window

[The century example](../district/examples/century.rs) runs the ordinary 4,636 sites, 66 buildings and 264 bays through 36,000 five-day updates and 6,000 monthly updates. It takes a checkpoint every decade. Times include intermediate statistics and state validation from previous stops. Each run started in a new process with no saved world.

| Measurement | Run 1 | Run 2 | Run 3 | Median |
| --- | ---: | ---: | ---: | ---: |
| First 100 years, seconds | 1.086 | 1.273 | 1.196 | 1.196 |
| All 500 years, seconds | 6.111 | 6.576 | 6.311 | 6.311 |
| Rewind to year 53 plus 30 days and 1,337 seconds, ms | 102.170 | 279.888 | 50.238 | 102.170 |
| Peak RSS, KiB | 28,688 | 28,664 | 28,620 | 28,664 |

Rewind restores the checkpoint at year 50 and advances to the requested second. In all three runs, returning to year 500 matched the original final snapshot exactly. The timeline held 51 checkpoints. The JSON for the last snapshot alone was 1,951,799 bytes. The first century averaged about 84 model years per wall second at the median. The virtual CPU varied considerably. In an earlier set of three runs of the same model at [a303022](https://github.com/cole-dexter/world-after-us/commit/a30302287e7dce936b2816e5fe4ca82f79107bc1), the corresponding median was 1.746 seconds for the first century. A visitor pressing **J** also waits for mesh work and drawing.

At the start, 1,268 individual floors were supported across the bays. After a century 650 remained and the tree count had risen from 232 to 1,233. At the limit all 1,268 floors had failed and 1,465 trees were present. Foundations, rubble and street furniture remain visible. These are outcomes for one seed under the [model assumptions](MODEL.md).

~~~sh
cargo build --release --locked -p district --example century
for run in 1 2 3; do
    /usr/bin/time -v target/release/examples/century 1979
done
~~~

## From an extracted ZIP

The [no-argument launch](../scripts/first_launch.py) ran from a clean extraction with a new data folder and a PATH containing only `/usr/bin:/bin`. At the default 1280 × 720 Balanced setting, the opening settled in 21.34 seconds. The first F12 image was complete at 26.73 seconds and the F5 save at 27.90 seconds. Ctrl+Q closed the process normally. The local Linux ZIP was 25,288,013 bytes, or 85,729,002 bytes extracted including notices. Packages built on other hosts can differ in size.

A second clean extraction ran the [desktop session](../scripts/desktop_test.py) at 800 × 450 Low, with mouse and keyboard events sent to the actual window. The test prints times when it observes matching frame records. The following states had no pending blocks. The static counts exclude tree instances and the distant scenery.

| Stop | Seconds from start | Near / middle / far blocks | Static vertices | Cumulative block builds |
| --- | ---: | ---: | ---: | ---: |
| Tideway | 14.18 | 4 / 0 / 16 | 837,736 | 20 |
| High crossing | 19.99 | 0 / 5 / 11 | 266,723 | 26 |
| East breakwater | 22.96 | 2 / 1 / 11 | 357,188 | 35 |
| Tideway again | 25.16 | 4 / 0 / 16 | 837,736 | 48 |
| Tideway after a century | 44.10 | 4 / 0 / 16 | 1,707,734 | 75 |

* Changing viewpoints evicted six blocks by the coast. Returning to view 1 restored the same counts and detail distribution. The return took 1.96 seconds from the first trace with the changed camera.
* The **J** request appeared at 26.17 seconds. The first observed year-100 state came 2.06 seconds later. All replacements finished 17.93 seconds after the request. The sum of elapsed mesh-worker times grew by 1.22 seconds across this transition. Tasks overlap, and block installation is limited per frame, so that sum cannot be subtracted from the total to find GPU time.
* Comparison restored year zero at 46.88 seconds, returned to 100 at 48.25 and rewound a decade to 90 at 49.37. Those timestamps include input handling and do not imply that the replacement meshes have finished. A second saved point at year 100 survived a load and save with exactly the same parsed contents.
* All 230 traced frames stayed within the limit of four active geometry jobs, three block installations per frame and 20 resident blocks. Across 229 nonzero main-world measurements, the median was 12.43 ms, the 95th percentile was 43.08 ms and a spike during the century transition reached 593.08 ms. The test changed presets and fullscreen mode, saved PNGs and exercised the menus. It exited normally after 168.39 seconds and peaked at 1,578,796 KiB RSS.

A separate [bakery session](GALLERY.md#a-few-seconds-at-the-bakery) started five model seconds before day 18,660 and continued at real time. The failure log grew from 42 to 44 entries during the next monthly step. The renderer tracked 13 moving mesh entities at peak and zero once they settled. Several material meshes can share a single fragment path. The test checks the transition and clean exit. The model tests check where the individual pieces come to rest.

## Software-rendered frame times

The following trials used the normal, visible controls and real-time clock at viewpoint 1. Each trial ran in a separate process, one after another. Five consecutive settled frames preceded sampling. Quantiles use nearest rank. Times are in milliseconds. Total frame intervals include waiting for the render pipeline. The main-world measurement spans the Bevy First through Last schedules. It excludes separate render-world work and can include time waiting for CPU scheduling.

| Preset and date | Window | Frames | Mean | p50 | p95 | Main p50 | Main p95 | Peak RSS, MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Low, opening | 800 × 450 | 36 | 874.90 | 781.90 | 1366.93 | 14.200 | 37.101 | 567 |
| Low, year 100 + 1 day | 800 × 450 | 36 | 1326.18 | 1114.42 | 2372.01 | 8.170 | 36.867 | 758 |
| Balanced, opening | 1280 × 720 | 36 | 1630.45 | 1451.53 | 2617.79 | 7.159 | 26.214 | 805 |
| Balanced, year 216 + 4 days | 1280 × 720 | 36 | 2600.63 | 2441.47 | 3890.70 | 7.791 | 22.648 | 866 |
| High, opening | 1280 × 720 | 24 | 3209.25 | 3028.78 | 4148.52 | 9.509 | 36.538 | 1,135 |

| Preset and date | Blocks | Block vertices | Material batches | Tree instances | Mesh time sum, ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Low, opening | 20 | 837,736 | 152 | 232 | 621.65 |
| Low, year 100 + 1 day | 20 | 1,707,734 | 152 | 1,195 | 376.40 |
| Balanced, opening | 20 | 1,155,328 | 170 | 232 | 149.27 |
| Balanced, year 216 + 4 days | 20 | 2,002,927 | 166 | 1,339 | 433.24 |
| High, opening | 20 | 1,588,856 | 183 | 232 | 364.33 |

The batch counts are the meshes stored per resident block, summed across the camera’s range. One tree can use several shared meshes. These numbers exclude additional passes and should not be read as GPU draw counts. The far distance limit on Low also omits some trees. Different camera positions see different totals.

For a repeatable software test, follow the [Linux display setup](BUILD.md#linux-desktop-regression), then use these flags from the repository root. Run the same executable on the target device without Xvfb or a software driver override to check its native GPU. Use a longer sample there and record driver details, power state, window size and any display frame cap.

~~~sh
export WORLD_AFTER_US_HOME="$(mktemp -d)"
profile_bellwater() {
    xvfb-run -a -s "$screen" /usr/bin/time -v target/release/world-after-us \
        --seed 1979 --windowed "$@"
}
profile_bellwater --low    --size 800x450   --profile 36
profile_bellwater --low    --size 800x450   --year 100 --days 1 --profile 36
profile_bellwater --medium --size 1280x720 --profile 36
profile_bellwater --medium --size 1280x720 --year 216 --days 4 --profile 36
profile_bellwater --high   --size 1280x720 --profile 24
~~~

To repeat the route and transition timings, use the [three extracted-archive tests](BUILD.md#linux-desktop-regression). The interactive session and failure test write one JSON line per frame. Subtract the trace’s `wall` values at the requested and settled states. Use `age` and `target` in model seconds, `pending` for block work still needed, and `resident` for the three levels of detail.

## Recording the walkthrough

On the same VM, a full [camera pass](BUILD.md#still-images-and-film) with the [f1f8b36 desktop executable](https://github.com/cole-dexter/world-after-us/commit/f1f8b3607f0927a8a10c10696cb5692ef5950f44) took 1 hour 9 minutes 14 seconds including the first encode. Several CPU tests ran during this recording. The window ran at 1280 × 720 on Balanced. Recording waits for blocks to finish at each new date. Each spring afternoon from year 0 through 100 appears on the same stretch of track, followed by a roof view in year 148 and a walk in year 216.

The 768 PNGs occupied 846.5 MiB. FFmpeg 7.1.5 encoded the same frames again with explicit BT.709 frame tags. The resulting silent H.264 file was 23.1 MiB. All frames decoded, the raw decoded pixels matched the first encode and each annual transition showed a distinct image. The 32-second duration describes video playback at 24 frames per second.

## Limits of this test

The figures describe a virtual machine under variable CPU scheduling and a CPU implementation of Vulkan. Software-rendered interactions were visibly slow even on Low. A screenshot, an offline film and a test on a hosted runner do not measure playability on a midrange graphics card. Physical gamepad input, multiple monitors and actual desktop graphics cards remain outside this measurement. The gamepad tests simulate button and axis changes.
