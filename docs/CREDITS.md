# Source and credits

## Bellwater

The neighborhood, street names, signs, transit livery, cinema artwork, plan, models, procedural materials, vegetation and emblem were made for this project. Bellwater has no real address. The [project license](../LICENSE) covers this original work and the original source code. Third-party components keep their own terms.

* [Building plans](../district/src/map.rs) and [architecture](../src/world/architecture.rs) set out the lots, shop interiors, window bays, cornices, roof gardens, structures and exposed party walls.
* [Street furniture](../src/world/streets.rs), [the harbor](../src/world/harbour.rs) and [the horizon](../src/world/horizon.rs) use procedural geometry. The small type on the shopfronts is a [drawn alphabet](../src/world/letters.rs).
* [Foliage, water and metal maps](../src/world/surfaces.rs), [trees and understory](../src/world/botany.rs), [reflection probes](../src/reflections.rs) and [precipitation](../src/air.wesl) are generated within the application.
* The [icon generator](../scripts/mark.py) writes the embedded PNG and Windows icon. The macOS package uses the same drawing.
* The views in the documentation are captures from the native window. The [camera script](../scripts/walkthrough.py) describes the silent film's route. There are no imported sound recordings, songs, asset packs, external map tiles or remote models.

## Photographic material sources

[Poly Haven](https://polyhaven.com/license) distributes these sources under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). The [attribution file](../assets/scans/CREDITS.txt) ships in the portable notices. No network access is required to build the maps or run the app.

| Source | Artists | Use |
| --- | --- | --- |
| [Asphalt 01](https://polyhaven.com/a/asphalt_01) | Charlotte Baglioni, Dario Barresi | Street surface, 2.08 m repeat |
| [Brick Wall 005](https://polyhaven.com/a/brick_wall_005) | Dimitrios Savva, Dario Barresi | Masonry, 1.44 m repeat |
| [Concrete Floor 02](https://polyhaven.com/a/concrete_floor_02) | Rob Tuytel | Pale stone, concrete and paving, 2 m repeat |
| [Bark Brown 01](https://polyhaven.com/a/bark_brown_01) | Rob Tuytel | Trunks and branches, 1 m reference scale |
| [Forest Leaves 02](https://polyhaven.com/a/forest_leaves_02) | Rob Tuytel | Leaf litter and moss patches, variable footprint |
| [Kloofendal 48d Partly Cloudy (Pure Sky)](https://polyhaven.com/a/kloofendal_48d_partly_cloudy_puresky) | Greg Zaal, Jarod Guest | Cloud coverage in the [sky shader](../src/sky.wesl) |

Each surface uses the original 1K diffuse, OpenGL normal and roughness JPEGs. The renderer recenters the color for tinting, adjusts normal strength, packs roughness into the green channel and builds mipmaps. The upper half of the 4K HDR panorama is exposed one stop lower before conversion to a 4096 × 1024 sRGB JPEG. The sky shader derives cloud density from its colors and combines this with moving banks, weather and solar lighting.

Run `python3 scripts/scans.py` for an offline check against [the SHA-256 manifest](../assets/scans/SHA256SUMS). The optional `--fetch` flag restores these files directly from Poly Haven. Reproducing the sky conversion uses FFmpeg 7.1.5, ImageMagick 7.1.1-43 Q16 and matching JPEG libraries. The [script](../scripts/scans.py) verifies the original HDR digest and rejects any final file that differs from the manifest.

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
