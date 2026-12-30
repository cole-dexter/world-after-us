# Strata hardware preview, model 9

These results describe the previous build at `abdc806e07`. See [the tidal meadow report](../MARSH.md) for model 10.

Follow the [quick start](../QUICKSTART.txt) to test on a desktop. The [local build and verification commands](../BUILD.md#strata-preview-packages) reproduce this preview from the pinned dependencies.

## Verification

The local release suite passed all 213 tests, formatting and Clippy with warnings denied. All 59 millennium runs completed the rewind check. The audit verified the solver inputs, output checksums, floor histories and accounting limits. The four packaged year-1,000 visits agreed with the corresponding independently simulated endpoints.

Both ZIPs were extracted and checked locally. On Linux the executable reopened all 16 visits. A fresh process restored a year-1,000 point and saved identical bytes. The [62-step keyboard replay](../../scripts/rehearsal.py) exercised camera controls, the field guide, time changes, settings, screenshots, save and restore, photo cancellation and a normal exit.

## Performance and limits

Linux used Mesa 25.0.7 llvmpipe, a CPU Vulkan renderer. All five presets produced offscreen images. The keyboard replay peaked at 4.21 GiB of resident memory. At 800 × 450 the High forest check at visit 08 took about 20 seconds per frame at the median under concurrent load. All 12 timing samples completed before a 450-second timeout during PNG capture. A second launch completed the readback and exited successfully. These measurements cannot predict hardware frame rates.

The live harbour can show repeated wave patterns. Low-sample CPU photographs can show noise. Windows x64 was cross-compiled with GNU tools and checked for system imports. The host could not start Wine or a display server. Windows launch, a physical GPU, desktop input, audio playback and controller hardware still need testing. Both builds are unsigned. There is no macOS build of this preview.

## Reading the tables

The full new survey output remains local. The CSVs in this directory are earlier comparison data. In particular, the Hourly chronology and outcome predate the latest precipitation and snowpack changes. The older readings file has fewer columns. Regenerate current results in a fresh directory using the commands above. The [snow comparison](../SNOW.md), [station records](../STATIONS.md) and [tree checks](../GROVES.md) describe their own data and limits. The millennium scenarios illustrate possible histories. They cannot establish actual building lifetimes or future shoreline positions.
