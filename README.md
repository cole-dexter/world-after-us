# The World After Us

*It is 16:24 in Bellwater. The bread is still in the window. The tram will stay where it is.*

## Download v0.1.0

**[Windows x64 ZIP](https://github.com/cole-dexter/world-after-us/releases/download/v0.1.0/The-World-After-Us-0.1.0-windows-x64.zip)** · **[macOS Apple silicon ZIP](https://github.com/cole-dexter/world-after-us/releases/download/v0.1.0/The-World-After-Us-0.1.0-macos-arm64.zip)** · **[Linux x64 ZIP](https://github.com/cole-dexter/world-after-us/releases/download/v0.1.0/The-World-After-Us-0.1.0-linux-x64.zip)**

[Download the 32-second silent walkthrough (MP4)](https://github.com/cole-dexter/world-after-us/releases/download/v0.1.0/The-World-After-Us.mp4) · [SHA-256 checksums](https://github.com/cole-dexter/world-after-us/releases/download/v0.1.0/SHA256SUMS.txt) · [Release notes](https://github.com/cole-dexter/world-after-us/releases/tag/v0.1.0)

## Strata preview in this branch

The preview extends the timeline to **year 1,000**. The public release above remains at year 500. Use the [preview packaging instructions](docs/BUILD.md#strata-preview-packages) to generate the executable and all 16 saved visits locally.

In this build, **visit 11** shows the [tidal meadow](docs/MARSH.md). Watch for the short, matted grasses above the waterline and taller stands where the tide reaches more often. Pin a patch with **Z** and press **X** to reach the vegetation page. The same water that brings sediment changes which plants can grow there.

Press **F3** to open a visit. Try **02 and 03** for a bakery before and after a support fails, **09 through 11** for three histories of the same coast, or **12 through 16** for a storm tide, ebb and snowmelt. Press **F3**, then **Backspace** to return to your own world.

* **Z** pins a site. **X** turns the instrument page. Check the load path, sea level or tree history.
* **P** changes the live graphics preset. Start on Balanced, then try High, Ultra and Extreme. **F8** starts or cancels a CPU-traced photograph. **F7** reviews it.
* [Read the model 10 checks](docs/MARSH.md) and [the previous survey](docs/evidence/README.md), [follow individual floor failures](docs/evidence/fractures.csv) or compare [snow observations](docs/SNOW.md) and [tree measurements](docs/GROVES.md). Long-term outcomes remain illustrative.

## Explore Bellwater

The images below show the **development build**. [See the bakery now and 75 years later](docs/WATERSHED.md), [follow a storm and a thousand years of growth](docs/FIELD.md) or [see the v0.1.0 gallery](docs/GALLERY.md). The downloads and walkthrough above are for v0.1.0, which stops at year 500.

![Maple leaves and puddles on Tideway in early October](docs/images/watershed/october.png)

Walk a fictional harbor district in the first afternoon after everyone has gone. Fly above the clock tower or keep a camera fixed on one street for a thousand years. There is no protagonist, score or emergency. The only thing to do is look, leave time running, and look again.

![A shower over Tideway at dawn](docs/images/watershed/storm.png)

*The same camera on 8 October at 12:24 and during a summer shower at 05:24. Both views came from the native desktop app, seed 1979.* [Inspect a storm](docs/HYDROLOGY.md) · [Follow the stages of decay](docs/DECAY.md) · [Compare scanned materials](docs/SCANS.md)

Near the ochre car, look for pitting in the paint and wear across the tyre tread. On the cinema wall, rain darkens the cracked plaster. After the trees take root, watch for fallen branches among the ferns. [See the CC0 scans and photographs behind these surfaces](docs/CREDITS.md#photographic-material-sources).

In the [development build](docs/BUILD.md), press **P** for **High**, then again for **Ultra**. Look for relief in the mortar joints, shadows through the mist and reflections of the shopfronts. [See the view in Ultra](docs/images/tides/ultra.png).

## At number 62

| The first afternoon | 75 years later |
| --- | --- |
| [![The stocked window of Bellwater bakery](docs/images/watershed/bakery.png)](docs/images/watershed/counter.png) | [![Ferns and vines covering the same window](docs/images/watershed/ruin.png)](docs/images/watershed/ruin.png) |

Open the first picture to look through the glass. The [scanned cake and croissants](docs/SCANS.md#inside-the-bakery-in-the-development-build) disappear with accumulated warmth. The shelving lasts until the timber gives way. [See what happens along the rest of Tideway](docs/WATERSHED.md#back-on-the-tracks).

## From the branches to the cellar

In a new development world, trees hold rain and snow. Runoff carries leaves to the grates. A clogged drain can send water into a nearby cellar and accelerate damage to the lowest floor. Press **I** to inspect the stores and **O** for moisture. [Follow the water and leaves](docs/COUPLING.md).

To replay recorded weather, save with **F5**, then press **N**. Cycle **C** to **Portland 1991-2020**, enter **1979** and press **Enter**. The same streets now experience thirty years of daily weather from Maine. The record repeats as the city ages. [See the observations and how well the trees match them](docs/CALIBRATION.md).

## Four seasons on Tideway

In the development build, stand on the tracks and press **R** twice to visit October at noon. Watch the tree above the yellow car. Press **R** again to see the branches against the January sky. **Shift R** takes you back. Both controls pause the clock and keep your viewpoint. These two earlier captures predate calibration. The maples and birches now lose most of their leaves earlier in October.

| October 18 | January 18 |
| --- | --- |
| [![Gold leaves over the parked car, red maple by the bakery](docs/images/seasons/autumn.png)](docs/images/seasons/autumn.png) | [![Bare branches against the clock tower and snow between the rails](docs/images/seasons/winter.png)](docs/images/seasons/winter.png) |

[Compare all four native views and see how heat, frost and wind affect each species](docs/PHENOLOGY.md)

## Take a first walk

1. [Download the ZIP for your platform](#download-v010), [verify its checksum](docs/BUILD.md#make-a-portable-copy) and extract the entire folder.
2. Open **world-after-us.exe** on Windows x64, **The World After Us.app** on an Apple silicon Mac or **./world-after-us** on Linux x64. The scene, shaders and fonts travel with the executable. You can disconnect after download. First launch may take a moment while the graphics driver prepares shaders.
3. Press **G** for a six-stop walk. **Enter** goes forward, **Backspace** goes back and **Esc** leaves the guide. Or stay on the tracks and press **J** to visit year 100. Wait for the buildings and plants to settle, then press **C** twice to compare both moments.
4. Press **2** to see the rooftops. Use **I** to inspect a corner of a building and **O** to cycle through moisture, roots and surface damage. Press **1** to return to the tram.

The Windows and Linux builds are unsigned. The Mac app has an ad hoc signature and is not notarized by Apple. The operating system may warn or block execution. Use a current native graphics driver. Linux requires Vulkan, libudev and X11 or XWayland. On a slower desktop choose **Start in Low.cmd** on Windows or run with `--low --windowed --size 960x540`. [Build from source](docs/BUILD.md) with pinned stable Rust and Bevy.

## Controls

In the [development build](docs/BUILD.md), press **K**, type **1000** and press **Enter** to see the same view a thousand years later. The clock pauses there. Press **Shift + J** to go back a century. You can load an earlier save and continue past year 500. Use a different save slot if you want to revisit the original point in v0.1.0.

| To do this | Use |
| --- | --- |
| Open help, change pages, choose a row | **H** or **Esc**, **Tab** or left/right, up/down then **Enter** |
| Walk and look | **W A S D** and arrow keys, or click to look and **Tab** to release. Right-drag also looks around |
| Fly, rise and descend | **F**, **E**, **Q** |
| Set travel speed or move faster temporarily | Mouse wheel or **,** and **.**, hold **Shift** |
| Move to a landmark | **1**–**7** in the preview or **V** for the next one |
| Pause, resume or stop a jump | **Space** |
| Select a rate | Drag the dial or use **−** and **+**. Rates go from real time through minutes, hours, days, months, years and decades per second |
| Visit a year from 0 to 1,000 | **K**, type the year, **Enter** |
| Visit the next or previous seasonal noon (development) | **R** or **Shift R** |
| Move one year, decade or century | **Y**, **]**, **J**. Reverse with **Shift Y**, **[**, **Shift J** |
| Compare and return | **C**, then **C** again |
| Inspect a wall or the ground, cycle map layers | **I**, **O** |
| Choose a save point, save, restore | **F6** cycles three points. **F5** replaces the current point. **F9** loads it |
| Return to the beginning, change the numeric seed | **Home**, **N** |
| Choose a climate for a new district (development) | **N**, then **C** to cycle scenarios. Type the seed and press **Enter** |
| Toggle environmental sound (development) | **B** |
| Graphics, fullscreen, larger type | **P**, **F11**, **T** |
| Motion, look sensitivity, vertical inversion | **M**, **L**, **U** |
| Hide controls, capture a PNG, quit | **F2**, **F12**, **Ctrl Q** |

A standard dual-stick controller can drive the camera and menus. See the [quick reference](docs/QUICKSTART.txt) for buttons and number entry. The development build synthesizes [stereo environmental sound](docs/ARCHITECTURE.md#environmental-sound) as you move. The v0.1.0 release is silent. Linux previews also require the ALSA runtime (`libasound.so.2`).

The program remembers settings and the selected save slot. Each new launch begins at Tideway in year zero. Save explicitly before quitting and use **F9** to resume. The data folder contains `settings.json`, `point-1.json` through `point-3.json` and `captures/`.

| Platform | Data folder |
| --- | --- |
| Windows | `%LOCALAPPDATA%\world-after-us` |
| Linux | `$XDG_DATA_HOME/world-after-us` or `~/.local/share/world-after-us` |
| macOS | `~/Library/Application Support/world-after-us` |

## What changes

The default seed, **1979**, places 66 buildings in 20 blocks between the breakwater and the viaduct. Rain moves across 4,636 sites. Each four-metre square has 64 height samples that share its volume of standing water. Roots open the paving and litter can clog drains. Water, salt, freezing and vegetation affect the materials in four connected bays per building. A corner can lose a floor when the remaining supports no longer carry its load. The new opening admits rain and changes the support available next door. The same history drives walls, vines, puddles, rubble and the inspector.

In the development build, rusted car bodies fold onto their frames, old paving breaks into islands and collapsed masonry settles beneath fine debris. Try **K** at years **100**, **300** and **1000**. Use **I** over the road or the former footprint of a building to inspect local steel loss, breakup and burial.

New worlds track snow, temperature crossings, tides, tree disease and the extra infiltration and rooting depth opened by fragmented surfaces. Try the [original climate scenarios](docs/CLIMATE.md) or [station weather and tides](docs/STATIONS.md), including a higher harbour that slows drainage through the eastern gates. Earlier saves reconstruct the missing exposure history once. The first load can take a while. Use a separate slot to keep a copy for your older executable.

This is an illustrative model. Its coefficients cannot predict real structural failures or material lifetimes. Most rooms are glimpses through shop windows and exposed sections. Walking uses simplified collision footprints. Flight can pass through geometry. The district ends at the seawall. The skyline uses the island's weathering as a proxy.

* [Field guide](docs/FIELD.md) takes you from the cinema to the tidal gauge, with repeatable views and a sound recording command.
* [Storm drainage](docs/HYDROLOGY.md), [structural and forest changes](docs/LIVING.md) and [the five-seed comparison](docs/ENSEMBLE.md) document the model in detail.
* [What survives a thousand years](docs/DECAY.md) shows the same street through time, local measurements and the assumptions behind them.
* [Field notes and model limits](docs/MODEL.md) explain the interactions and how to observe them.
* [Architecture](docs/ARCHITECTURE.md) describes the worker, deterministic checkpoints, block streaming, shadows and GPU effects.
* [Measured performance](docs/BENCHMARKS.md) separates model throughput, main-world updates and software-rendered frame time.
* [Build, package and test](docs/BUILD.md) includes a headless suite, a real desktop regression and a reproducible silent walkthrough.
* [Credits and licenses](docs/CREDITS.md) document the procedural art, photographic materials, fonts and third-party notices. Original project code and art use the [MIT license](LICENSE).
