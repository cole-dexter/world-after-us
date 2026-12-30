# A walk through Bellwater in v0.1.0

These views and event dates belong to the [v0.1.0 release](https://github.com/cole-dexter/world-after-us/tree/v0.1.0). Use that tag to reproduce them. See the [new build comparison](COMPARISON.md) for updated photographs and the revised simulation.

All photographs on this page are native window captures from the Linux release build. The camera sees one district running seed **1979**. These are unedited PNGs. No guides, date captions or masks were added afterwards.

## The morning bakery

No one has collected the bicycle. The scale and loaves are still in the windows. Look for the wheat ears, the enamel signs and the number on the entrance pier.

![A bicycle outside the pale blue bakery, with loaves behind the gold lettering](images/bakery.png)

## The same stretch of rail

One day after the start. The level crossing, track bed and overhead wires lead to the stopped tram. Across the tracks is the Oriel cinema.

![The bakery and tram on a sunny afternoon](images/rails-spring.png)

A century later. The vehicle is in the same place. Look through the trees for the dome of the exchange and the windows below it. The bicycle has fallen. The pavement at the bakery is littered with sections of the upper floors.

![The tram in gathering woodland with broken windows and a canopy closing over the rails](images/rails-century.png)

## Oriel roofline

From above, the water tanks, lines of chimneys and glass skylights mark the ends of individual lots. Try **2** to move here, then **F** to return to the ground.

![The clock tower and waterfront seen over the roofs](images/oriel.png)

At year 148, the horizontal bands on exposed walls mark former floors. The concrete viaduct on the far bank stays in the distance. The simulation ends at the seawall.

![Broken cornices, trees growing between roofs and a view through to the viaduct](images/oriel-148.png)

## A change of weather

| Autumn rain | Winter snow |
| --- | --- |
| ![Rain falling across the tram tracks](images/rain.png) | ![Snow falling between the shops](images/snow.png) |

The two views use the same seed and street. Temperature determines how precipitation looks. Water enters the surface balance at the next five-day update.

## East breakwater

The pier, fishing boats, crane and lighthouse are visible from **5**. Turn back toward the island and fly up to read the street plan.

![A red crane, lighthouse and moored boats in the low sun](images/breakwater.png)

## The old route

More than two centuries have passed. The rails still point toward the tram. In the application, **C** returns the observer to the first afternoon and the same key brings the trees back.

![A meadow of flowers, pavement fragments and the tram in year 216](images/tideway-216.png)

## A few seconds at the bakery

On 23 March in year 51, watch the ground just beyond the bicycle. A corner above this shop loses a floor. Fragments land by the trunk and in the street. These two frames come from the same 800 × 450 Low session, running through that moment at real time.

| Before | After the fragments settle |
| --- | --- |
| ![The overgrown pavement beyond the bike](images/bakery-before.png) | ![Fresh blocks of masonry with exposed steel by the tree](images/bakery-after.png) |

To watch this happen, start with the command below. Wait for the view to finish loading, then press **Space**. The next monthly update will cross the failure threshold. The date comes from this seed’s history. It will vary in other districts.

~~~sh
target/release/world-after-us --windowed --size 800x450 --low --seed 1979 --view 6 --paused --seconds 1612223995
~~~

## Reading a site

In this capture from an extracted 800 × 450 Low build, **I** and **O** are both on. The reticle samples the ground near the camera. Metal wear, root pressure and damage are model values, and the map shows the moisture at neighboring sites.

![The site inspector and moisture map over the reclaimed street](images/inspection.png)

## Recreate a view

Run the following command from the repository root using the executable built by [the build guide](BUILD.md). Use a different filename and the arguments below for each view. A day offset is counted after the indicated anniversary. All stills were captured with Mesa software Vulkan under Xvfb. The inspector came from the [desktop session test](../scripts/desktop_test.py) with the full option.

```sh
target/release/world-after-us --windowed --size 1280x720 --medium --seed 1979 --hide-ui --view 6 --year 0 --days 1 --capture bakery.png
```

| Photograph | View | Year | Days |
| --- | ---: | ---: | ---: |
| Bakery | 6 | 0 | 1 |
| Tideway, spring | 1 | 0 | 1 |
| Tideway, one century | 1 | 100 | 1 |
| Oriel roofline | 2 | 0 | 0 |
| Oriel roofline, later | 2 | 148 | 3 |
| Autumn rain | 1 | 0 | 136 |
| Winter snow | 1 | 0 | 232 |
| East breakwater | 5 | 0 | 0 |
| The old route | 1 | 216 | 4 |

The [silent camera pass](BUILD.md#still-images-and-film) moves between these landmarks. It records the renderer's output frame by frame and accelerates time along the rails. The capture process can take much longer than the resulting film.
