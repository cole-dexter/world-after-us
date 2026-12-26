# Tideway in changing light

This walk records an earlier [development build](BUILD.md). [Visit the current gallery](WATERSHED.md) to see the street after changes to the clouds, water, shopfronts and leaf fall. These are unedited 1280 × 720 captures from the Linux desktop app, using the default seed **1979**, the Bellwater climate and Mesa software Vulkan. The camera stays at the same position for each pair.

| 16:24 | Three hours later |
| --- | --- |
| [![Sun across the rails](images/tides/afternoon.png)](images/tides/afternoon.png) | [![The last light above the clock tower](images/tides/evening.png)](images/tides/evening.png) |

Look at the shadow across the bakery, the reflected light on its shutters and the strip of sky above the Oriel. The renderer estimates direct sunlight and two passes of reflected light from the surrounding buildings and trees. Each fallen roof changes the next light calculation. The [lighting notes](ARCHITECTURE.md) explain the grid spacing, atmospheric approximation and detail lost between samples.

## Walk in the rain

Start with `--days 34 --hours 13` and turn toward the ochre car. The wet sheen fades after a shower. Individual depressions can hold water much longer. Press **I** over the street to read a depth, then **O** to show the wet areas.

| From the bakery | Beside the tracks |
| --- | --- |
| [![Rain on Tideway](images/tides/storm.png)](images/tides/storm.png) | [![Reflections beside the hydrant](images/tides/gutter.png)](images/tides/gutter.png) |

The [storm check](HYDROLOGY.md) measured 4.40 mm/h of rain here. Across a 432 m² strip of street, 205.75 m² held more than 1 mm of water. Twenty-four hours later only 94.75 m² did. The reflection also responds to surface roughness and a thin film, so brightness alone cannot tell you the depth.

Press **P** twice from Balanced to visit **Ultra**. Look for reflections under the tram and light scattered through mist along the far end of the street. Screen-space reflections lose information at the edge of the view. A local probe supplies an approximation outside it.

[![Tideway in the storm with the Ultra preset](images/tides/ultra.png)](images/tides/ultra.png)

## Along the kerb

| First afternoon | Year 80 |
| --- | --- |
| [![Chrome, glass and paint beside the Oriel](images/tides/car.png)](images/tides/car.png) | [![Pitted paint, damaged glass and new growth around the wheels](images/tides/car-80.png)](images/tides/car-80.png) |

Follow the reflections around the front wing. Look for changes in the seals, windows and the tyre's contact with the road. [Glass, rubber and steel](DETAIL.md) deteriorate separately. A coat of rust can survive on a frame after it loses a pane.

[![From the Oriel canopy to the roofline](images/tides/oriel.png)](images/tides/oriel.png)

Stand beneath the marquee. Move sideways to see behind the upper windows. Follow the iron pipe from its hopper down past the brackets. Roof water goes to the neighbouring catchment while the roof stands. A damaged pipe can lose sections as the joints fail.

## A forest over the tramway

Return to **1**. Press **K**, type the year and press **Enter**. Wait for the vegetation to settle. Use **C** to go back to the first afternoon and **C** again to return.

| Year 150 | Year 300 |
| --- | --- |
| [![Tideway after 150 years](images/tides/150.png)](images/tides/150.png) | [![Tideway after 300 years](images/tides/300.png)](images/tides/300.png) |

[![The view from the tracks at year 1000](images/tides/1000.png)](images/tides/1000.png)

In this run 494 bay floors still stood in year 150, 76 in year 300 and none in year 1,000. Some road aggregate, buried metal and fine masonry remain. [Track the materials](DECAY.md) or [follow the five tree groups](LIVING.md) as successive generations compete for the gaps. These are outcomes of a particular model and seed. They cannot date a real collapse.

## The eastern breakwater

Press **5** and watch a painted stripe on the tide staff. The boats rise and fall relative to the pier. These views are eighteen hours apart. The harbour drops from 0.97 m to 2.46 m below the street.

| First afternoon | Following morning |
| --- | --- |
| [![The eastern waterfront at the opening tide](images/tides/harbour.png)](images/tides/harbour.png) | [![The same pier as the harbour falls](images/tides/ebb.png)](images/tides/ebb.png) |

Press **H** to read the current sea level. To try the [higher harbour](HYDROLOGY.md#a-rising-harbour), save your current point, press **N** and cycle climates with **C**. Select High water and enter seed **1979**. This run uses Portland weather and raises mean sea level by 0.8 m. When the tide covers the outlets, the eastern grates drain more slowly. Compare with Portland at the same date to isolate the effect of sea level.

## Listen and reproduce

Stand by a grate, turn around and walk towards the trees. **B** toggles the [stereo ambient sound](ARCHITECTURE.md#environmental-sound). To save twelve seconds at the storm viewpoint use the first command below. The next one saves the Ultra image. Run from the repository root after a [local build](BUILD.md), with a fresh output directory for the three camera passes.

```sh
app=target/release/world-after-us
"$app" --seed 1979 --days 34 --hours 13 --listen tideway-rain.wav
"$app" --windowed --size 1280x720 --ultra --hide-ui --days 34 --hours 13 --capture ultra.png
python3 scripts/field_views.py "$app" dist/field light
python3 scripts/field_views.py "$app" dist/field growth
python3 scripts/field_views.py "$app" dist/field tide
```

The [camera script](../scripts/field_views.py) sets poses and simulation times, renders four frames for each and checks the renderer log. The gallery uses the fourth PNG of each group, starting at `000003.png`. All camera passes use Balanced. The Ultra image uses the separate command above. Weather, geometry and plants come from the running district. Rendering can vary with driver and platform.
