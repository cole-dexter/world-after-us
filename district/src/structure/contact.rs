//! Event-local collision samples preserve a trajectory after the terrain or
//! party walls that produced it have changed. Each piece uses 3 contacts max.
use super::*;
use crate::Land;
enum Mode<'a> {
    Live(&'a Land, &'a [Cell]),
    Recorded(Impact),
}
impl Failure {
    pub(super) fn ground(&mut self, map: &District, land: &Land, cells: &[Cell]) {
        for j in 0..PIECES {
            let (piece, hit) = self.simulate(map, j, Mode::Live(land, cells), |_| {});
            self.rubble[j] = piece;
            self.fracture.impacts[j] = hit;
        }
    }
    pub(super) fn replay(&self, map: &District, j: usize) -> Vec<[f32; 3]> {
        let mut path = Vec::new();
        let (frag, _) = self.simulate(map, j, Mode::Recorded(self.fracture.impacts[j]), |p| {
            path.push(p)
        });
        if path.is_empty() {
            path.push(frag.p);
        }
        path
    }
    fn simulate(
        &self,
        map: &District,
        j: usize,
        mode: Mode<'_>,
        mut sample_at: impl FnMut([f32; 3]),
    ) -> (Fragment, Impact) {
        let lot = &map.lots[self.lot];
        let bay = self.bay;
        let key = lot.key ^ self.time ^ ((bay as u64 + 1) * 701);
        let particle = key ^ ((j as u64 + 1) * 139) ^ (u64::from(self.level) * 9509);
        let outside_x = bay & 1 == lot.corner & 1;
        let outside_z = bay & 2 == lot.corner & 2;
        let along_x = if outside_x != outside_z {
            outside_x
        } else {
            sample(particle) > 0.5
        };
        let [cx, cz] = lot.bay_center(bay);
        let (vx, vz, dist) = if along_x {
            (sign(bay, 1), 0., lot.w * 0.5)
        } else {
            (0., sign(bay, 2), lot.d * 0.5)
        };
        let offset = (sample(particle ^ 1) - 0.5) * 5.6;
        let radius = 0.11 + sample(particle ^ 2).powi(2) * 0.53;
        let tilt = sample(particle ^ 6) * 2. - 1.;
        let mut x = cx + vx * (dist + radius) + vz * offset;
        let mut z = cz + vz * (dist + radius) + vx * offset;
        // The recorded settlement belongs to the instant of release.
        // Later damage must not change the parabolic arc on replay.
        let datum = crate::terrace_m(lot.x) + CURB_M - self.fracture.settlement_m;
        let mut y = datum + f32::from(self.level) * FLOOR_M;
        let mut up = sample(particle ^ 3) * 1.55;
        let mut speed = 0.6 + sample(particle ^ 4) * 2.25;
        let mut hit = Impact {
            trapped: match mode {
                Mode::Live(_, cells) => {
                    let start = index(x, z);
                    !(outside_x || outside_z)
                        && map.sites[start].lot.is_some()
                        && !cells[start].exposed
                }
                Mode::Recorded(h) => h.trapped,
            },
            ..Impact::default()
        };
        if hit.trapped {
            let height =
                datum + FLOOR_M * f32::from(self.fracture.origin.saturating_sub(1)) + radius * 0.63;
            return (
                Fragment {
                    p: [cx + offset, height, cz + speed - 1.2],
                    radius,
                    tilt,
                },
                hit,
            );
        }
        sample_at([x, y, z]);
        let mut bounces = 0;
        const DT: f32 = 1. / DEBRIS_HZ as f32;
        for step in 1..=MAX_FALL_STEPS as u16 {
            up -= 9.81 * DT;
            let nx = x + vx * speed * DT;
            let nz = z + vz * speed * DT;
            let i = index(nx, nz);
            let site = map.sites[i];
            let block = match mode {
                Mode::Live(_, cells) => {
                    hit.deflection == 0
                        && site.lot.is_some_and(|id| id != self.lot)
                        && !cells[i].exposed
                }
                Mode::Recorded(h) => h.deflection == step,
            };
            if block {
                hit.deflection = step;
                speed *= -0.18;
            } else {
                x = nx;
                z = nz;
            }
            y += up * DT;
            let plane = match mode {
                Mode::Live(land, _) => {
                    let floor = map.sites[index(x, z)].surface.height()
                        + land.elevation(x, z)
                        + radius * 0.63;
                    (y <= floor).then_some(floor)
                }
                Mode::Recorded(h) => {
                    let (time, level) = h.hits[bounces];
                    (step == time).then_some(level)
                }
            };
            if let Some(level) = plane {
                hit.hits[bounces] = (step, level);
                bounces += 1;
                y = level;
                up *= -0.18;
                speed *= 0.54;
                if up < 0.75 || bounces == hit.hits.len() {
                    sample_at([x, y, z]);
                    break;
                }
            }
            sample_at([x, y, z]);
        }
        (
            Fragment {
                p: [x, y, z],
                radius,
                tilt,
            },
            hit,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DEFAULT_SEED, MONTH, Snapshot};
    #[test]
    fn later_erosion_cannot_move_a_previous_contact() {
        let map = District::new(DEFAULT_SEED);
        let mut s = Snapshot::fresh(&map);
        let mut event = Failure::fall(&map, MONTH, 0, map.lots[0].corner, 2);
        event.fracture.origin = 1;
        event.fracture.settlement_m = 0.129;
        for b in &mut s.land.bed {
            b.rise_m = 1.3;
        }
        event.ground(&map, &s.land, &s.cells);
        for b in &mut s.land.bed {
            b.rise_m = 0.3;
        }
        for j in 0..PIECES {
            assert!(event.rubble[j].p[1] > 1.29);
            let trace = event.trajectory(&map, j);
            let launch = crate::terrace_m(map.lots[0].x) + CURB_M - 0.129 + 2. * FLOOR_M;
            assert_eq!(trace[0][1], launch);
            assert_eq!(trace.last(), Some(&event.rubble[j].p));
        }
    }
}
