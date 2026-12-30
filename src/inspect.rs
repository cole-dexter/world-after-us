//! Centre-line sampling of model volumes. The optional heat map is a
//! transparent mesh rebuilt only on a tick or a change of map layer.
use crate::{
    camera::Observer,
    clock::Session,
    controls::{Interface, Lens},
    world::{Canvas, Finish, ink},
};
use bevy::{light::NotShadowCaster, math::vec3, prelude::*};
use district::{CURB_M, District, FLOOR_M, HALF_X, HALF_Z, Site, Snapshot, TILES, center, index};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Column(usize, usize),
    Ground(usize, usize),
}
fn ground(p: Vec3) -> Focus {
    let i = index(p.x, p.z);
    let [x, z] = center(i);
    let tile = |d: f32| (((d + 2.) * 2.) as usize).min(TILES - 1);
    Focus::Ground(i, tile(p.x - x) + TILES * tile(p.z - z))
}
pub fn probe(eye: &Observer, s: &Session) -> Focus {
    let t = eye.transform();
    let dir = *t.forward();
    for i in 1..=320 {
        let p = t.translation + dir * (0.31 * i as f32);
        if p.x.abs() > HALF_X || p.z.abs() > HALF_Z {
            break;
        }
        let id = index(p.x, p.z);
        let site = s.map.sites[id];
        if let Some(lot) = site.lot {
            let k = s.map.lots[lot].bay(p.x, p.z);
            let bay = s.snapshot.buildings[lot][k];
            if p.y
                < CURB_M
                    + FLOOR_M * bay.levels as f32
                    + (if s.snapshot.version >= district::STRATA {
                        district::terrace_m(s.map.lots[lot].x)
                    } else {
                        0.
                    })
                && bay.levels > 0
            {
                return Focus::Column(lot, k);
            }
        }
        if p.y < site.surface.height() + s.snapshot.land.elevation(p.x, p.z) + 0.09 {
            return ground(p);
        }
    }
    let p = t.translation + dir * 4.;
    ground(p)
}

pub struct Readout {
    pub title: String,
    pub coordinate: String,
    pub rows: [(&'static str, f32); 5],
    pub reason: &'static str,
    pub detail: String,
}
pub fn read(target: Focus, s: &Session) -> Readout {
    match target {
        Focus::Column(id, k) => {
            let b = s.snapshot.buildings[id][k];
            let lot = &s.map.lots[id];
            let cellar = s.water()[lot.roof[k]].cycle.basement_mm;
            let why = if cellar > 0.5 && b.levels > 0 {
                "Trapped water keeps the foundation wet."
            } else if b.levels < lot.floors {
                "Lost floors expose slabs and reduce lateral support."
            } else if b.capacity - b.demand < 0.08 {
                "Little reserve remains to carry the roof above."
            } else if b.spall > 0.13 {
                "Expanding rust and freeze cycles shed the outer skin."
            } else if b.ivy > 0.18 {
                "Climbers hold water against the wall, feeding decay."
            } else if b.damp > 0.36 {
                "Roof leaks and damp footings feed corrosion."
            } else {
                "The adjacent bays help carry this corner."
            };
            Readout {
                title: lot.style.label().into(),
                coordinate: if s.snapshot.version >= 5 {
                    format!(
                        "BAY {}   {}/{} FL   CARBONATION {:.0} MM",
                        k + 1,
                        b.levels,
                        lot.floors,
                        b.weathering.carbonation_mm
                    )
                } else {
                    format!("BAY {}    {} / {} FLOORS", k + 1, b.levels, lot.floors)
                },
                rows: [
                    ("Damp", b.damp),
                    if s.snapshot.version >= 5 && b.weathering.chloride > b.crack {
                        ("Chloride", b.weathering.chloride)
                    } else {
                        ("Cracking", b.crack)
                    },
                    ("Corrosion", b.corrosion),
                    ("Wood decay", b.rot),
                    ("Spalling", b.spall),
                ],
                reason: why,
                detail: if s.snapshot.version >= 6 && b.levels > 0 && cellar > 0.05 {
                    format!(
                        "Base {:.1} mm   Support {:.2} / {:.2}",
                        cellar, b.capacity, b.demand
                    )
                } else {
                    format!("Support {:.2}   /   Load {:.2}", b.capacity, b.demand)
                },
            }
        }
        Focus::Ground(i, tile) => {
            let c = s.water()[i];
            let site = s.map.sites[i];
            let [x, z] = center(i);
            let ground = s.snapshot.remains[i];
            let ruin = site
                .lot
                .filter(|_| c.exposed)
                .map(|id| s.snapshot.ruins[id][s.map.lots[id].bay(x, z)]);
            let access = district::site_light(&s.map, &s.snapshot, i) * 100.;
            let modern = s.snapshot.version >= 5;
            let debris = site
                .lot
                .filter(|_| modern && c.exposed)
                .map(|lot| s.snapshot.buildings[lot][s.map.lots[lot].bay(x, z)].weathering);
            let coupled = s.snapshot.version >= 6;
            let flow = c.cycle;
            let why = if coupled && site.drain && flow.grate_kg > 0.02 {
                "Leaves slow this inlet. A strong surge can tear the mat free."
            } else if coupled && flow.branch_snow_mm > 0.04 {
                "Snow held by branches can melt and drip onto the ground."
            } else if coupled && flow.canopy_mm > 0.01 {
                "The crown holds rain. Only part reaches the ground at once."
            } else if c.snow > 0.1 {
                "Snow depth and the water it releases differ as it settles."
            } else if ruin.is_some_and(|r| r.disintegration > 0.65) {
                "Frost and roots split the rubble. Fine debris buries the base."
            } else if c.exposed {
                "The roof has gone. Water now soaks into rubble."
            } else if ground.breakup > 0.75 {
                "Litter and fine soil collect between pieces of the old surface."
            } else if ground.breakup > 0.15 {
                "Water enters through connected cracks. Roots pry pieces loose."
            } else if site.drain && c.clog > 0.41 {
                "Debris at this grate slows the escape of water."
            } else if c.pool > 9. {
                "Runoff collects here faster than the ground absorbs it."
            } else if c.roots > 0.23 {
                "Roots are widening joints, admitting more water."
            } else if c.tree > 0.25 {
                "Canopy shade slows evaporation and grass growth."
            } else if site.depth < 0.68 {
                "Shallow fill limits trees. Herbs can use narrow cracks."
            } else if c.damage > 0.12 {
                "Cracks trap seeds drifting from nearby patches."
            } else {
                "Soil depth and nearby seed sources shape what grows."
            };
            Readout {
                title: if ruin.is_some_and(|r| r.disintegration > 0.65) {
                    "Buried masonry".into()
                } else if c.exposed {
                    "Broken slab".into()
                } else if ground.breakup > 0.75 {
                    "Former street".into()
                } else {
                    site.surface.label().into()
                },
                coordinate: if modern && c.pool > 0. {
                    let depths = district::Basin::new(i, &site).depths(&c, &ground);
                    format!(
                        "CELL {i:04}   0.5 M SAMPLE   {:.1} MM",
                        depths[tile].max(0.)
                    )
                } else {
                    format!("CELL {i:04}  {x:+.0}/{z:+.0} M   LIGHT {access:.0}%")
                },
                rows: [
                    ("Moisture", c.wet),
                    if let Some(r) = ruin {
                        ("Rubble loss", r.disintegration)
                    } else if ground.breakup > 0.05 {
                        ("Breakup", ground.breakup)
                    } else {
                        ("Damage", c.damage)
                    },
                    if modern && site.drain {
                        ("Blocked grate", c.clog)
                    } else if modern && c.groundwater > 1. {
                        ("Aquifer", c.groundwater / district::AQUIFER_MM)
                    } else {
                        ("Seed bank", c.seeds)
                    },
                    if modern && c.cohort.deadwood > 0.01 {
                        ("Deadwood", c.cohort.deadwood)
                    } else if site.surface.road() {
                        ("Metal wear", c.metal)
                    } else {
                        ("Grass", c.grass)
                    },
                    ("Roots", c.roots),
                ],
                reason: why,
                detail: if coupled && site.drain {
                    format!(
                        "Grate {:.0} g   Pool {:.1} mm",
                        flow.grate_kg * 1000.,
                        c.pool
                    )
                } else if let Some(w) = debris {
                    format!(
                        "Rubble {:.1} t   Fines {:.1} t",
                        w.rubble_kg * 0.001,
                        w.fines_kg * 0.001
                    )
                } else if modern && c.tree > 0. {
                    let species = c.species(&site);
                    let growth = district::phenology(s.map.seed, s.snapshot.climate, s.shown)
                        [species as usize];
                    if coupled && flow.branch_snow_mm > 0.04 {
                        format!("{species:?}   Branch snow {:.1} mm", flow.branch_snow_mm)
                    } else if coupled && (flow.canopy_mm > 0.01 || flow.drip_mm > 0.1) {
                        format!(
                            "{species:?}   Held {:.1}   Drip {:.1} mm",
                            flow.canopy_mm, flow.drip_mm
                        )
                    } else {
                        format!(
                            "{species:?}   {:.0} yr   Leaves {:.0}%",
                            c.age,
                            growth.leaves * 100.
                        )
                    }
                } else if c.snow > 0.1 {
                    format!(
                        "Snow {:.0} mm   /   Water {:.1} mm",
                        c.snow_depth_mm(),
                        c.snow
                    )
                } else if let Some(r) = ruin {
                    format!("Burial {:.0} mm   /   Pool {:.1} mm", r.burial_mm, c.pool)
                } else if !site.surface.soil() && ground.loss_mm > 0.01 {
                    format!(
                        "Steel loss {:.2} mm   Cover {:.0} mm",
                        ground.loss_mm, ground.cover_mm
                    )
                } else {
                    let depth = site.depth
                        + if s.snapshot.version >= 4 {
                            ground.rooting_gain()
                        } else {
                            0.
                        };
                    format!("Pool {:.1} mm   /   Soil {:.2} m", c.pool, depth)
                },
            }
        }
    }
}

fn overlay_value(lens: Lens, i: usize, site: Site, map: &District, state: &Snapshot) -> (f32, f32) {
    let c = state.cells[i];
    let bed = state.land.bed.get(i).copied().unwrap_or_default();
    let extra = match lens {
        Lens::Ground => ((bed.rise_m + 1.) / 2.).clamp(0., 1.),
        Lens::Salt => bed.brine,
        Lens::Humus => (bed.humus / 18.).clamp(0., 1.),
        _ => 0.,
    };
    if let Some(id) = site.lot
        && !c.exposed
    {
        let [x, z] = center(i);
        let b = state.buildings[id][map.lots[id].bay(x, z)];
        let v = match lens {
            Lens::Moisture => b.damp,
            Lens::Roots => b.ivy,
            Lens::Damage => 1. - b.capacity,
            Lens::Off => 0.,
            Lens::Ground | Lens::Humus | Lens::Salt => extra,
        };
        let base = if state.land.bed.is_empty() {
            0.
        } else {
            district::terrace_m(map.lots[id].x)
        };
        (v, base + CURB_M + b.levels as f32 * FLOOR_M)
    } else {
        let v = match lens {
            Lens::Moisture => c.wet,
            Lens::Roots => c.roots,
            Lens::Damage => {
                if site.surface.soil() {
                    0.
                } else {
                    c.damage
                }
            }
            Lens::Off => 0.,
            Lens::Ground | Lens::Humus | Lens::Salt => extra,
        };
        let [x, z] = center(i);
        (v, site.surface.height() + state.land.elevation(x, z))
    }
}
#[derive(Default)]
pub struct Heatmap {
    stamp: Option<(u64, u64, Lens, usize)>,
    entity: Option<Entity>,
    material: Option<Handle<StandardMaterial>>,
}
pub fn overlay(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cache: Local<Heatmap>,
    ui: Res<Interface>,
    s: Res<Session>,
    eye: Res<Observer>,
) {
    let lens = if ui.hide { Lens::Off } else { ui.lens };
    let focus = if lens == Lens::Moisture {
        index(eye.pose.xyz[0], eye.pose.xyz[2])
    } else {
        0
    };
    let stamp = (s.generation, s.water_time(), lens, focus);
    if cache.stamp == Some(stamp) {
        return;
    }
    cache.stamp = Some(stamp);
    if let Some(e) = cache.entity.take() {
        commands.entity(e).despawn();
    }
    if lens == Lens::Off {
        return;
    }
    let material = cache
        .material
        .get_or_insert_with(|| {
            materials.add(StandardMaterial {
                base_color: Color::WHITE.with_alpha(0.57),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            })
        })
        .clone();
    let mut canvas = Canvas::default();
    let [ex, ez] = center(focus);
    let water = s.water();
    for (id, &site) in s.map.sites.iter().enumerate() {
        let [x, z] = center(id);
        let (v, h) = overlay_value(lens, id, site, &s.map, &s.snapshot);
        let mid = ink(0x50bcab);
        let c = if v <= 0.5 {
            ink(0x213859).lerp(mid, 2. * v)
        } else {
            mid.lerp(ink(0xffac45), 2. * v - 1.)
        };
        let cell = water[id];
        if lens == Lens::Moisture
            && s.snapshot.version >= 5
            && cell.pool > 0.1
            && (site.lot.is_none() || cell.exposed)
            && (ex - x).abs() < 30.
            && (ez - z).abs() < 30.
        {
            let depths = district::Basin::new(id, &site).depths(&cell, &s.snapshot.remains[id]);
            for (tile, d) in depths.into_iter().enumerate() {
                let p = vec3(
                    x + (tile % TILES) as f32 * 0.5 - 1.75,
                    h + 0.17,
                    z + (tile / TILES) as f32 * 0.5 - 1.75,
                );
                let color = c.lerp(ink(0x7de6ff), (d * 0.08).clamp(0., 1.));
                canvas.ground(Finish::Pane, p, 0.47, 0.47, color);
            }
        } else {
            canvas.ground(Finish::Pane, vec3(x, h + 0.17, z), 3.84, 3.84, c);
        }
    }
    let (_, mesh) = canvas.bake().pop().unwrap();
    cache.entity = Some(
        commands
            .spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material),
                NotShadowCaster,
            ))
            .id(),
    );
}
