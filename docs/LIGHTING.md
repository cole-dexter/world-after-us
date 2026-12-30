# Light in Bellwater

Stand beside the bakery and watch the sun cross the overhead cable. On the right, the cinema wall catches the shadow of a tree. When it rains, look down at the tram lines and turn slowly. The glints follow the viewing angle and the shape of the street.

All images on this page came directly from the Linux desktop window on Mesa llvmpipe. They use seed 1979. Click any image to see the full capture. The paired views use Balanced at 1280 × 720 with matching poses and times.

## The tram line

| [Previous preview](https://github.com/cole-dexter/world-after-us/commit/f4659b466bfde34facf6aaed22325353279a91b5) | [Updated renderer](https://github.com/cole-dexter/world-after-us/commit/d9116f780acf9d7b95b902c7733969d2cdc45d00) |
| --- | --- |
| [![Previous afternoon on Tideway](images/light/base.png)](images/light/base.png) | [![Sun on leaves, paving and the exchange](images/light/spring.png)](images/light/spring.png) |
| [![Previous rain on Tideway](images/light/base-wet.png)](images/light/base-wet.png) | [![Rain on the rails 136 days later](images/light/wet.png)](images/light/wet.png) |

Follow the drain along the left edge of the frame. Asphalt wears differently in the wheel paths, around repairs and next to the rails. Moisture changes its colour and roughness. The wettest patches reflect nearby silhouettes even when the corresponding roof or tree is outside the camera frame.

## East breakwater

| Previous preview | Updated renderer |
| --- | --- |
| [![The original quay](images/light/base5.png)](images/light/base5.png) | [![Launch moored below the crane](images/light/quay.png)](images/light/quay.png) |

Press **5** to reach the quay. Look along the gunwale for the mooring lines and hanging fenders. The harbour surface catches the light as its normals shift. **M** toggles motion. The off-grid boats, pier and crane use the district's shoreline exposure to estimate their condition.

## High at 1920 × 1080

[![Soft-edged shadows on Tideway](images/light/shadows.png)](images/light/shadows.png)

Press **P** to cycle through presets. On High, compare the dark contact beneath the car with the softer edge of a shadow cast from several storeys up. High also adds volumetric fog and reflections of visible objects. **F2** hides the display. **F12** takes a picture.

## A century and a millennium

| Year 100 | Year 1,000 |
| --- | --- |
| [![The tram line becomes a meadow](images/light/century.png)](images/light/century.png) | [![Under the canopy on the former tram line](images/light/forest.png)](images/light/forest.png) |

Press **1** to return to Tideway. Press **K**, type **100** or **1000**, then press **Enter**. Compare the light on the road as roofs fall and tree crowns spread. The same [material history](DECAY.md) drives the remaining geometry. Existing version 4 saves work unchanged.

## Reproduce the captures

[Build from source](BUILD.md) at either commit linked above. For the previous preview use the first three camera settings and different output names. Temporal filtering and the software driver can produce small differences between captures.

```sh
app=target/release/world-after-us
capture_bellwater() {
    name=$1
    shift
    "$app" --windowed --seed 1979 --hide-ui --capture "$name.png" "$@"
}
capture_bellwater spring --medium --size 1280x720 --view 1 --profile 4
capture_bellwater wet --medium --size 1280x720 --view 1 --days 136 --profile 2
capture_bellwater quay --medium --size 1280x720 --view 5
capture_bellwater shadows --high --size 1920x1080 --view 1 --profile 3
capture_bellwater century --medium --size 1280x720 --view 1 --year 100
capture_bellwater forest --medium --size 1280x720 --view 1 --year 1000
```

## What the renderer loaded

These are the static geometry counts logged by the desktop application when each view settled. The paired street and quay views keep the same batch counts despite the added detail. Changing presets also changes the distance at which that detail appears.

| View | Preset | Static vertices | Static batches | Trees |
| --- | --- | ---: | ---: | ---: |
| Previous street | Balanced | 1,258,771 | 174 | 232 |
| Updated street | Balanced | 1,384,681 | 174 | 232 |
| Updated street | High | 1,925,162 | 189 | 232 |
| Previous quay | Balanced | 548,088 | 152 | 220 |
| Updated quay | Balanced | 591,830 | 152 | 220 |
| Street at year 100 | Balanced | 2,334,313 | 172 | 1,335 |
| Street at year 1,000 | Balanced | 1,547,486 | 96 | 2,388 |

The [renderer notes](ARCHITECTURE.md#light-and-motion) explain the approximations. The light field uses four-metre cells. Reflections can miss fine objects and temporal filtering can leave short trails. On High, wgpu warned that exact depth comparisons could cause artifacts on some drivers. The images demonstrate appearance on software Vulkan. Hardware performance remains unmeasured.
