# Source and credits

## Bellwater

The neighborhood, street names, signs, transit livery, cinema artwork, plan, models, material maps, vegetation and emblem were made for this project. Bellwater has no real address. The [project license](../LICENSE) covers this original work and the original source code. Third-party components keep their own terms.

* [Building plans](../district/src/map.rs) and [architecture](../src/world/architecture.rs) set out the lots, shop interiors, window bays, cornices, roof gardens, structures and exposed party walls.
* [Street furniture](../src/world/streets.rs), [the harbor](../src/world/harbour.rs) and [the horizon](../src/world/horizon.rs) use procedural geometry. The small type on the shopfronts is a [drawn alphabet](../src/world/letters.rs).
* [Surface maps](../src/world/surfaces.rs), [trees and understory](../src/world/botany.rs), [reflections](../src/reflections.rs), [sky](../src/sky.wesl) and [precipitation](../src/air.wesl) are generated within the application.
* The [icon generator](../scripts/mark.py) writes the embedded PNG and Windows icon. The macOS package uses the same drawing.
* The views in the documentation are captures from the native window. The [camera script](../scripts/walkthrough.py) describes the silent film's route. There are no imported sound recordings, songs, asset packs, external map tiles or remote models.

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
