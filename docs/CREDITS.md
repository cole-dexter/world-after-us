# Source and credits

## Bellwater

The neighborhood, street names, signs, transit livery, cinema artwork, plan, car bodies, procedural materials, tree forms and emblem were made for this project. Bellwater has no real address. The [project license](../LICENSE) covers this original work and the original source code. Third-party components keep their own terms.

* [Building plans](../district/src/map.rs) and [architecture](../src/world/architecture.rs) set out the lots, shop interiors, window bays, cornices, roof gardens, structures and exposed party walls.
* [Street furniture](../src/world/streets.rs), [the harbor](../src/world/harbour.rs) and [the horizon](../src/world/horizon.rs) use procedural geometry. The small type on the shopfronts is a [drawn alphabet](../src/world/letters.rs).
* [Water and fixture maps](../src/world/surfaces.rs), [trees and understory](../src/world/botany.rs), [reflection probes](../src/reflections.rs) and [precipitation](../src/air.wesl) are generated within the application.
* The [icon generator](../scripts/mark.py) writes the embedded PNG and Windows icon. The macOS package uses the same drawing.
* The views in the documentation are captures from the native window. The [camera script](../scripts/walkthrough.py) describes the silent film's route. The model files below are embedded. There is no map service or streamed content.

## Photographic material sources

[Poly Haven](https://polyhaven.com/license) distributes these sources under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). The [material and model credits](../assets/scans/CREDITS.txt) and [plant credits](../assets/scans/foliage/CREDITS.txt) ship in the portable notices. No network access is required to build the maps or run the app. The new soil, snow and rubble scans omit editor metadata. The acquisition script checks original digests before removing those fields and verifies the bundled digests afterward. The compressed picture data is unchanged.

| Source | Artists | Use |
| --- | --- | --- |
| [Red Oak Veneer](https://polyhaven.com/a/red_oak_veneer) | Jenelle van Heerden | Seats, cab joinery and tram floor, 1 m repeat |
| [Snow 02](https://polyhaven.com/a/snow_02) | Rob Tuytel | Street snow, 2 m repeat |
| [Brown Mud](https://polyhaven.com/a/brown_mud) | Rob Tuytel | Accumulated soil, 1.3 m repeat |
| [Rubble](https://polyhaven.com/a/rubble) | Amal Kumar | Broken masonry, 2 m repeat |
| [Mud Forest](https://polyhaven.com/a/mud_forest) | eye-candy.xyz | Patches of leaf litter on the forest floor |
| [Aerial Grass Rock](https://polyhaven.com/a/aerial_grass_rock) | Rob Tuytel | Heath and exposed rock on the outlying islands, nominal 25 m repeat |
| [Asphalt 01](https://polyhaven.com/a/asphalt_01) | Charlotte Baglioni, Dario Barresi | Street surface, 2.08 m repeat |
| [Brick Wall 005](https://polyhaven.com/a/brick_wall_005) | Dimitrios Savva, Dario Barresi | Masonry, 1.44 m repeat |
| [Concrete Floor 02](https://polyhaven.com/a/concrete_floor_02) | Rob Tuytel | Pale stone, concrete and paving, 2 m repeat |
| [Bark Brown 01](https://polyhaven.com/a/bark_brown_01) | Rob Tuytel | Trunks and branches, 1 m reference scale |
| [Forest Leaves 02](https://polyhaven.com/a/forest_leaves_02) | Rob Tuytel | Leaf litter and moss patches, variable footprint |
| [Kloofendal 48d Partly Cloudy (Pure Sky)](https://polyhaven.com/a/kloofendal_48d_partly_cloudy_puresky) | Greg Zaal, Jarod Guest | Cloud coverage in the [sky shader](../src/sky.wesl) |
| [Worn Cracked Plaster](https://polyhaven.com/a/worn_cracked_plaster) | Amal Kumar | Cinema, hotel, terrace and market walls, 1.8 m repeat |
| [Stone Brick Wall 001](https://polyhaven.com/a/stone_brick_wall_001) | Dimitrios Savva, Rico Cilliers | Arcade and exchange stone courses, 2.5 m repeat |
| [Plaster Brick 01](https://polyhaven.com/a/plaster_brick_01) | Rob Tuytel | Ground-floor tide marks, exposed brick and plaster, 2.7 m repeat |
| [Green Metal Rust](https://polyhaven.com/a/green_metal_rust) | Rob Tuytel | Fine wear beneath tinted body paint, 1 m repeat |
| [Rusty Metal 02](https://polyhaven.com/a/rusty_metal_02) | Rob Tuytel | Surface oxidation and exposed vehicle frames, 1 m repeat |
| [Old Tyre](https://polyhaven.com/a/old_tyre) | MP | Near wheel geometry, tread, sidewalls and packed material maps |
| [Dry Branches Medium 01](https://polyhaven.com/a/dry_branches_medium_01) | Rico Cilliers | Three photoscanned branches on the forest floor |
| [Croissant](https://polyhaven.com/a/croissant) | Dario Barresi (scanning), Greg Zaal (processing) | Pastries in the east windows of the Tideway bakery |
| [Carrot Cake](https://polyhaven.com/a/carrot_cake) | Greg Zaal (photography), James Ray Cock (processing) | Iced cake on a ceramic stand |
| [Shelf 01](https://polyhaven.com/a/Shelf_01) | Gabriel Radić | Painted timber cabinets in the shops and some exposed rooms |
| [Wooden Table 01](https://polyhaven.com/a/WoodenTable_01) | Ethan Place | Tea tables in the cafés and hotel |
| [Island Tree 01](https://polyhaven.com/a/island_tree_01) | Rob Tuytel, Rico Cilliers | Broadleaf sprays from scanned leaves |
| [Pine Tree 01](https://polyhaven.com/a/pine_tree_01) | Rob Tuytel, Rico Cilliers | Photographic needle clusters |
| [Shrub 01](https://polyhaven.com/a/shrub_01) | Rico Cilliers | Leaves on shrubs and broadleaf trees |
| [Grass Medium 01](https://polyhaven.com/a/grass_medium_01) | Rob Tuytel, Rico Cilliers | Photographic meadow blades and seed heads |
| [Fern 02](https://polyhaven.com/a/fern_02) | Rob Tuytel, Rico Cilliers | Scanned fronds on the forest floor |

The ten tiling surfaces use the original 1K diffuse, OpenGL normal and roughness JPEGs. The renderer recenters the color for tinting, adjusts normal strength, packs roughness into the green channel and builds mipmaps. The upper half of the 4K HDR panorama is exposed one stop lower before conversion to a 4096 × 1024 sRGB JPEG. The sky shader derives cloud density from its colors and combines this with moving banks, weather and solar lighting.

[Old Tyre](../assets/scans/objects/old_tyre) and [Dry Branches](../assets/scans/objects/dry_branches_medium_01) supply geometry and matching 1K maps. The original UV layouts and normals are retained. The [plant sampler](../src/world/surfaces/foliage.rs) crops individual specimens from five pairs of colour and opacity maps, then assembles new sprays and tufts. The [shop interiors](../src/world/architecture/interiors.rs) place the four new objects inside the procedural rooms. Poly Haven credits scanning for the croissant and photography and processing for the cake. The two pieces of furniture are supplied models. The rooms themselves are original to Bellwater. The painted bodywork uses a metal surface sample, and the car design is original.

Run `python3 scripts/scans.py` for an offline check against the [surface and object](../assets/scans/SHA256SUMS) and [plant](../assets/scans/foliage/SHA256SUMS) SHA-256 manifests. The optional `--fetch` flag restores these files directly from Poly Haven. Reproducing the sky conversion uses FFmpeg 7.1.5, ImageMagick 7.1.1-43 Q16 and matching JPEG libraries. The [script](../scripts/scans.py) verifies the original HDR digest and rejects any final file that differs from the manifest.

## Climate and sound

[NOAA NCEI](https://www.ncei.noaa.gov/data/normals-monthly/1991-2020/access/USW00014764.csv) provides the 1991–2020 monthly normals from Portland International Jetport, Maine. The [weather comparison](CLIMATE.md) identifies the five columns, conversions, assumptions and checks. The historical scenario also uses [NOAA GHCN-Daily](https://www.ncei.noaa.gov/data/global-historical-climatology-network-daily/access/USW00014764.csv) for station USW00014764. The [calibration notes](CALIBRATION.md) cite Harvard Forest's CC0 HF001 and HF003 records, the USDA Forest Service pine study and published carbon steel rates. Only the NOAA weather tables ship with the game.

The audio is original procedural synthesis distributed under the project license. The [CPAL](https://github.com/RustAudio/cpal) output library is covered by Apache 2.0. Target-specific credits ship with each build.

## Letterforms

All three typefaces use the SIL Open Font License 1.1. Their respective license and copyright notices accompany the source and the portable packages.

| Use | Work and source | Notice |
| --- | --- | --- |
| Controls and field notes | [Atkinson Hyperlegible Regular](https://github.com/google/fonts/tree/d50d12f162efc7bde4ce60f64b03949c56c9f317/ofl/atkinsonhyperlegible), Braille Institute of America, Inc. | [OFL](../assets/fonts/Atkinson-OFL.txt) |
| Titles and dates | [Newsreader variable](https://github.com/google/fonts/tree/d50d12f162efc7bde4ce60f64b03949c56c9f317/ofl/newsreader), The Newsreader Project Authors | [OFL](../assets/fonts/Newsreader-OFL.txt) |
| Small labels and numbers | [Fira Mono subset](https://github.com/bevyengine/bevy/tree/a0577b5c6a7b208719dd761c5c6a7a539e472a97/crates/bevy_text/src) supplied within Bevy, The Mozilla Foundation and Telefonica S.A. | [OFL](../assets/fonts/FiraMono-OFL.txt) |

From the repository root, `python3 scripts/fonts.py` verifies both checked-in fonts and all three notices without network access. The optional `--fetch` flag restores those five files from pinned revisions after checking their SHA-256 values. Cargo verifies the package containing the Fira Mono subset against the lockfile.

## Engine and dependencies

The desktop uses [Bevy 0.20.1](https://docs.rs/crate/bevy/0.20.1) and its native wgpu renderer. [Cargo.lock](../Cargo.lock) records exact dependency versions. [The packaging script](../scripts/package.py) includes the project license, the Rust standard library's copyright inventory and license texts, and a `THIRD-PARTY.txt` prepared for the target. Keep these with the application when distributing it.

[The notice generator](../scripts/notices.py) reads Cargo's target-filtered metadata, including build tools. It checks license identifiers, records the upstream license expressions, deduplicates equal texts and stops for unrecognized terms or missing required texts. A component offering Apache-2.0 as an alternative can use the common Apache text. The encase macros share their package family's MIT-0 license.

Some projects supply notices in an upstream repository or source header instead of a top-level file in every published crate. The following material is preserved in [licenses](../licenses).

| Component | Source of additional text |
| --- | --- |
| bevy_mikktspace | Original MikkTSpace notice in the [1.0.0 source header](https://docs.rs/crate/bevy_mikktspace/1.0.0/source/src/lib.rs) |
| mutants 0.0.3 | [cargo-mutants MIT license](https://github.com/sourcefrog/cargo-mutants/blob/9685de346012afb9c379432eaf9c6960e22185df/LICENSE) |
| taffy 0.14.0 | [Taffy license](https://github.com/DioxusLabs/taffy/blob/77f385683c1d698c91a23a259f87fdddf26925fb/LICENSE) |
| Objective-C support crates | [Steven Sheldon MIT text](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) and [objc2 notices](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md) |
