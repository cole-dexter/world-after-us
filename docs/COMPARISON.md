# Light and weather on Tideway

These are unedited captures from the native Bevy window at 1280 × 720 on the Balanced preset, seed 1979. The left side uses the [public release](GALLERY.md). The right side uses [this development build](https://github.com/cole-dexter/world-after-us/commit/66f696e7acaa3311ec3b4b630307f16c7cdb8b8c). Select an image to see it full size.

## First spring

| v0.1.0 | Development |
| --- | --- |
| [![The original tram line](images/rails-spring.png)](images/rails-spring.png) | [![The same street under the revised sky](images/tideway-spring.png)](images/tideway-spring.png) |
| [![The original bakery](images/bakery.png)](images/bakery.png) | [![Recessed windows and the new curb at the bakery](images/bakery-spring.png)](images/bakery-spring.png) |

Look at the reveals around the upper windows, the wheel wells of the parked car, the joints along the curb and the shadows beneath the canopy. The new materials include [five photographic surface sets](CREDITS.md#photographic-material-sources). Street geometry, weathering and plant forms are generated in the application.

## One century later

| v0.1.0 | Development |
| --- | --- |
| [![The original century view](images/rails-century.png)](images/rails-century.png) | [![The rails in new woodland](images/tideway-century.png)](images/tideway-century.png) |

The camera, seed and elapsed time match. The two histories diverge as different amounts of water reach roots and masonry. On new timelines snow retains water through cold spells. A falling floor can admit sunlight to a sidewalk that was previously in shade. Press **I** and look at the ground to see the site's light access. [The model notes](MODEL.md) describe the assumptions and tests.

## The first winter

![Snow deposited beneath the bare trees of the tram line](images/tideway-winter.png)

At this moment no snow is falling. The white patches come from the snow water stored in each site. Advance into spring and compare their persistence under different light conditions. The footprints use overlapping textured surfaces, and walking height stays constant.

## Reproduce the views

Use the [build instructions](BUILD.md) and run these commands from the project root. The program selects the Balanced preset with `--medium`. The development images were captured with Mesa llvmpipe under Xvfb. Timing on a physical graphics card was not measured.

```sh
app=target/release/world-after-us
"$app" --windowed --size 1280x720 --medium --seed 1979 --hide-ui --view 1 --days 1 --capture tideway-spring.png
"$app" --windowed --size 1280x720 --medium --seed 1979 --hide-ui --view 6 --days 1 --capture bakery-spring.png
"$app" --windowed --size 1280x720 --medium --seed 1979 --hide-ui --view 1 --year 100 --days 1 --capture tideway-century.png
"$app" --windowed --size 1280x720 --medium --seed 1979 --hide-ui --view 1 --days 239 --hours 21 --capture tideway-winter.png
```

To see a structural change, start the development build with the command below and press **Space** after it loads. Seed 1979 reaches the bakery's first floor loss five simulated seconds later, on day 27,630. The [benchmark](../district/examples/century.rs) reports this day from the simulated failure log.

```sh
target/release/world-after-us --windowed --low --seed 1979 --view 6 --paused --seconds 2387231995
```
