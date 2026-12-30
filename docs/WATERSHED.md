# From a bakery window to the storm drain

Start in Bellwater with seed **1979**. Pause at the opening, walk across the tram tracks and look through the glass at the bread shop. Save with **F5**. Use **K** to visit year **75** without moving. **F9** restores the view and the district.

| 23 May, first afternoon | The same window 75 years later |
| --- | --- |
| [![Lettered bakery glass, a stone surround and a stocked window](images/watershed/bakery.png)](images/watershed/bakery.png) | [![Ferns and climbing vines obscure the window at year 75](images/watershed/ruin.png)](images/watershed/ruin.png) |

## The last delivery

![A cake on a stand and a tray of pastries behind the rye and buns lettering](images/watershed/counter.png)

The [pastries](SCANS.md#inside-the-bakery-in-the-development-build) are photogrammetry. The shelf and cake stand are textured models. The street, room, lettering and architectural details are built procedurally. Warm days shorten the time the display survives. The counter and shelving respond to timber condition. At year 75 the number 62 remains legible but ferns and vines fill the window. The first simulated loss of a floor at this address occurs on day 24,330 in this run. Other seeds and weather histories can change it.

## Rain at 05:24

![Summer rain along the tracks](images/watershed/storm.png)

Start with `--days 34 --hours 13 --high`. On brighter days, watch for the shadows of high and low clouds crossing sunlit walls. In rain, look at the edges of the water as you move the camera. On High and Ultra the renderer looks for the reflected surface in the current frame. It falls back to a neighbourhood estimate when a reflected object goes out of view. [How the lighting works](ARCHITECTURE.md#what-lights-a-street).

![Looking down beside the car during the same shower](images/watershed/gutter.png)

## Where the autumn leaves go

![Patches of standing water between the tracks and pavement on 8 October](images/watershed/october.png)

Look left at the tree with red leaves. By 8 October at 16:24, the model's maples retain about 57% of full leaf cover. Ten days later only 4% remains. [Timing depends on weather and species](PHENOLOGY.md#one-year-in-bellwater). The whole street can share a storm and still have very different amounts of water reach the pavement. Rain or snow can stay in the crown, drip after a shower or fall from a branch in the wind.

![Leaves caught across the bars of the inlet on day 175](images/watershed/inlet.png)

This inlet is near the eastern edge, 116 m east and 2 m along the positive Z axis from the centre. At 16:24 on day 175 its bars hold **1.981 kg** of dry leaves. Leaf mass travels with runoff. A deposit can outlast the tree that supplied it. A heavy flow can clear part of the obstruction. The individual blades stand in for the stored mass. The solver does not track their separate paths or species.

Press **I** over the ground for a local reading. Inspect a nearby building to see how much water has reached its cellar. [Follow the transfers and check the balances](COUPLING.md). For a different run, open **N** and press **C** until **Portland 1991-2020** appears. Type **1979** and press **Enter**. This mode uses [daily observations](CALIBRATION.md) on a repeating 30-year cycle. It cannot forecast actual flood depths.

## Back on the tracks

![The tram street after 103 years](images/watershed/century.png)

This is the October camera at year 103. Compare the sight line along the rails with the opening. The buildings lose support one bay at a time. The forest responds to light, competition and the changing ground.

## Reproduce the views

All eight views are unedited 1280 × 720 PNGs from the [Linux desktop build at 11b1ef0](https://github.com/cole-dexter/world-after-us/commit/11b1ef085d44c7a4dc62a22b405cf0c0532f3742) under Xvfb with Mesa software Vulkan. The [packaged build](BENCHMARKS.md) changes one text character in the climate picker. Select any image to see the full frame.

```sh
app=target/release/world-after-us
python3 scripts/field_views.py "$app" dist/field watershed
python3 scripts/field_views.py "$app" dist/field squall
```

The [capture script](../scripts/field_views.py) specifies eye, target and elapsed seconds. Positions below are X, height and Z in metres. Read the last frame at each stop in `dist/field/<track>.frames`. For the display setup see [Build and test](BUILD.md#still-images-and-film).

| Track and preset | Frame | Eye | View |
| --- | ---: | --- | --- |
| watershed · Balanced | 000003 | −7.40, 1.76, 6.83 | Window |
| | 000007 | −9.18, 1.83, 8.03 | Counter |
| | 000011 | −1.78, 1.69, 18.48 | 8 October at 12:24 |
| | 000015 | 117.43, 1.42, 3.23 | Inlet at day 175 |
| | 000019 | −7.40, 1.76, 6.83 | Year 75 |
| | 000023 | −1.78, 1.69, 18.48 | Year 103 |
| squall · High | 000003 | −1.78, 1.69, 18.48 | Tracks in rain |
| | 000007 | 1.62, 1.30, 15.55 | Beside the car |
