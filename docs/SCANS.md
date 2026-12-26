# What the street is made of

Walk up to the ochre car beside the red hydrant. Look along the lower edge of the doors, then across the street to the cinema. Press **K**, type **80** and press **Enter** to advance the simulation. Rust covers the car, wet leaves hide the tracks and plants crowd the pavement.

| First afternoon | Eighty years later |
| --- | --- |
| [![Parked by the hydrant](images/scans/car.png)](images/scans/car.png) | [![The same car in the rain after 80 years](images/scans/car-80.png)](images/scans/car-80.png) |

The same site and the same panels appear in both pictures. In this seed, the model's local metal wear index reaches 0.81 at year 80. Each panel has its own threshold for losing its paint. The wheel arches and lower door seams tend to rust first. The steel loss and burial model determines how long a shell stays visible. See [decay through year 1,000](DECAY.md) for the longer view and [the model notes](MODEL.md) for the limits of this approximation.

## Inside the bakery in the development build

[Compare the window at opening and 75 years later](WATERSHED.md)

Press **6** and follow the shopfront to the window marked **RYE** and **BUNS**. Look below the gold lettering. A cake stands on a ceramic foot and croissants rest on a tray. Compare the worn shelves behind the counter with those in the bookshop. The pavement is the viewing area. The interior is a shallow room built to give the glass depth as you walk past.

The [croissant](https://polyhaven.com/a/croissant) is a scan by Dario Barresi processed by Greg Zaal. The [cake](https://polyhaven.com/a/carrot_cake) comes from Greg Zaal's photographs processed by James Ray Cock. The shelves and tea tables are CC0 models. The building, locations of the props and remaining shop fittings are procedural. [What the renderer does with each object](ARCHITECTURE.md#photographic-surfaces-and-scanned-meshes).

Try **F5** before advancing. As warm days accumulate, the display darkens, shrinks and disappears, leaving the tray and stand in place until the joinery fails. Press **F9** to inspect the starting display again. The food changes are visual approximations on the five-day mesh clock.

To record the counter and then the street from the same two camera positions used during development, use a fresh output folder and the repository's [capture script](../scripts/field_views.py).

```sh
python3 scripts/field_views.py target/release/world-after-us dist/interiors bakery
```

## Compare the details

Both columns below use the same camera positions, seed 1979 and the same spring afternoon. These are unedited 1280 × 720 captures from the native Linux window on Balanced. Select an image to see the original size.

| [Previous lighting preview](https://github.com/cole-dexter/world-after-us/commit/40cec9824dea81537ea83854d0b38053bb7c3d93) | [Scanned materials](https://github.com/cole-dexter/world-after-us/commit/baf7033cf69d4fc23deecceab3cfef1bf4f334fa) |
| --- | --- |
| [![Previous wheel and fender](images/scans/tyre-before.png)](images/scans/tyre-before.png) | [![Tyre sidewall, rim and paint](images/scans/tyre.png)](images/scans/tyre.png) |
| [![Previous cinema exterior](images/scans/cinema-before.png)](images/scans/cinema-before.png) | [![Cracked plaster, stone piers and leaves](images/scans/cinema.png)](images/scans/cinema.png) |

**The car.** Look for tread wrapping around the shoulder of the tyre. The rubber uses the original UV layout of a [CC0 tyre model](https://polyhaven.com/a/old_tyre). The body and rims were built for Bellwater. Two sampled metal surfaces supply the imperfections in the enamel and the mottled oxide. A clear coat adds a second highlight that follows the curve of the panel.

**The cinema.** At the edge of the marquee, look for worn render and the damp band near ground level. A wall exposed by collapse reveals a different sample with broken plaster, brick and a mossy foot. **P** switches to High, which uses depth maps to change how the mortar looks when you view it from an angle. [Open the High capture](images/scans/high.png).

## Down among the ferns

| Fallen wood in deep shade | Ferns and grass beside the rails |
| --- | --- |
| [![A photoscanned fallen branch at year 80](images/scans/branch.png)](images/scans/branch.png) | [![Grass seed heads and ferns in the rain at year 80](images/scans/ferns.png)](images/scans/ferns.png) |

Three branches from [Rico Cilliers' photoscanned set](https://polyhaven.com/a/dry_branches_medium_01) appear in nearby cells with enough litter. Their individual knots and breaks are in the mesh. The ferns, meadow grass, pine shoots, shrubs and broad leaves use colour and opacity from five plant sources. The application assembles these into the district's trees and ground cover. Weather and simulated growth still control the stand.

[All artists and CC0 sources](CREDITS.md#photographic-material-sources) · [How the meshes and materials work](ARCHITECTURE.md#photographic-surfaces-and-scanned-meshes)

## Reproduce the window captures

[Build locally](BUILD.md) and run the following commands from the repository root in a graphical session. Use a new output directory for each build. The script holds each pose for several frames to let temporal antialiasing settle. For the previous preview, pass its executable to the same script and run the street take.

```sh
app=target/release/world-after-us
python3 scripts/material_views.py "$app" dist/samples street
python3 scripts/material_views.py "$app" dist/samples growth
python3 scripts/material_views.py "$app" dist/samples clearing
python3 scripts/material_views.py "$app" dist/samples high
```

| Output directory | Frames used here |
| --- | --- |
| `street.frames` | 000004 car, 000009 tyre, 000019 cinema, 000029 opening in the README |
| `growth.frames` | 000004 car at year 80, 000009 branch, 000014 ferns, 000024 street in the README |
| `clearing.frames` | Optional alternate views of the branch, 20 simulated hours later |
| `high.frames` | 000005 street at 1920 × 1080 |

These runs used Mesa llvmpipe software Vulkan. The opening on Balanced grew from 1,384,681 to 1,529,241 resident static vertices and from 174 to 246 static batches. Both openings had 232 tree instances. High loaded 2,128,238 static vertices and 268 batches. These counts exclude shadow passes and shared tree geometry. They cannot predict performance on a graphics card.

The city plan, vehicle bodies and tree forms remain procedural. Up close, thin cutout leaves can look flat and growth can intersect the bodywork. Height maps leave the silhouette of the wall unchanged. On High, wgpu warns that exact depth comparisons can produce artifacts on some drivers.
