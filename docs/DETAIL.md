# Street geometry and wear

On Tideway, stand by the red hydrant in front of the Oriel. Move sideways until the sun reflects across the front wing of the parked car. Look through the windows and under the bumper. Follow the iron pipe up to the cinema cornice, then fly to the roof to see the fan above the parapet. These views use the same district geometry as walking mode.

## The car at the kerb

The [body builder](../src/world/streets/transport/car.rs) joins 17 cross sections of pressed steel. The spacing narrows to 7 mm at the ends. Each station shares a slope with the adjoining panels so the highlight travels around a corner without a vertical seam. The roof curves into each screen seal and the glass bows out 29 mm at the windscreen and 13 mm at the side windows. Front and rear suspension links, exhaust, inner sill channels and seat stitching sit behind the skin. The [front grille](../src/world/streets/transport/car/fascia.rs) has inclined slats and a dark radiator, with a fluted cover over each recessed headlamp.

Three separate measures at the parking site affect what survives.

| Model state | Visible effect |
| --- | --- |
| Local metal wear and steel loss | Coating loss, perforated rocker panels, lid deformation, loss of fittings, eventual buckling of the frame |
| Rubber deterioration | Axle settlement and flattening of the contact patch on the [near tyre mesh](../src/world/mesh/objects.rs). Snow deposits follow the chassis. |
| Glazing damage | Fine fractures before individual panes and headlamp lenses fail. Side and rear windows have lower thresholds than the laminated windscreen. Tram panes use the same local damage measure. |

The highest rubber damage lowers the axle from 340 to 217 mm, leaving a 200 mm radius wheel rim 17 mm above the original support plane. The tread spreads sideways near the contact patch. This is a geometric response to the [material history](../district/src/decay.rs). There is no tyre pressure solver or vehicle dynamics. Earlier snapshots that lack separate rubber and glazing histories continue to use metal wear as their proxy.

## Facades in the rain

The [street envelope](../src/world/architecture/envelope.rs) gives the Oriel a stepped copper crest and fan, canopy tie rods, side lettering and rows of unlit bulbs. Other buildings have staggered stone quoins, splayed lintel bricks, meter boxes, service lines and individual brackets. Along the roof edge the zinc trough feeds a hopper. Each storey has a separate length of iron pipe. A lost storey removes the gutter along with the roof. Weakening joints and iron corrosion can leave isolated lengths of pipe attached to a surviving wall. Chloride exposure colours the zinc. Mortar loss widens the joints and loosens individual blocks.

The fittings express [bay condition](../district/src/structure/members.rs). The district routes roof water through its own catchments. Water does not flow through the triangles of a pipe. The loose stones are rendered locally and never added a second time to the mineral inventory.

The [window builder](../src/world/architecture/windows.rs) opens the reveal to a wider room behind the sash. The nearest two upper street floors can reveal a pendant, books on a shelf, or torn-out fittings. The geometry extends 1.03 m behind the glass. The player sees parallax through the opening. These rooms have no traversable floor plan.

## Detail budget and verification

The close range uses denser glazing, mounted equipment, fitted tyres and pressed trim. Distant bodywork retains eight common cross sections, the same wheelbase and the same structural state. Fittings share material batches with the rest of their block. The generator uses keys tied to the lot, level, window or vehicle to retain locations across rebuilds and rewind.

Run the focused tests locally with the pinned toolchain.

```sh
cargo test --release --locked -p world-after-us -- world::streets::transport::car world::architecture::envelope world::snow
```

The tests cover tyre contact and rim clearance, shared body datums, glazing loss, corrosion order, roof deposits and independent damage to mortar and pipe brackets. For a repeatable camera sequence, follow [the material capture instructions](SCANS.md#reproduce-the-window-captures). The reference images on that page record the earlier preview.
