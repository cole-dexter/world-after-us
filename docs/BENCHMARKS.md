# Measuring Bellwater

## Continuing decay after collapse

A local Linux release run of the century example on the four-vCPU workspace reached year 1,000 in 22.266 seconds. It rewound to year 53 plus one month and 1,337 seconds in 53.141 ms. The final snapshot serialized to 2,328,294 bytes. The measurements exclude rendering. See the [material history by year](DECAY.md#reproduce-the-default-run) for seed 1979. These model timings vary with concurrent loads.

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
