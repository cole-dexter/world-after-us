//! The instrument reads one committed cell or bay. The water line and
//! weather clock additionally expose the instantaneous, unsaved preview.
use crate::{clock::Session, inspect::Focus};
use district::{Climate, GaugeSource, Parameters, Station, YEAR, center, terrace_m};

pub const PAGES: usize = 10;
pub struct Panel {
    pub title: &'static str,
    pub coordinate: String,
    pub rows: [(&'static str, String); 6],
    pub note: String,
}

fn pct(q: f32) -> String {
    format!("{:.0}%", 100. * q)
}
fn mm(q: f32) -> String {
    format!("{q:.1} mm")
}
fn m(q: f32) -> String {
    format!("{q:.2} m")
}
fn ms(q: Option<f32>) -> String {
    q.map(|v| format!("{v:.1} m/s"))
        .unwrap_or("Unreported".into())
}
fn utc_reading(g: district::Harbour) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        g.year,
        g.month,
        g.date,
        g.minute / 60,
        g.minute % 60
    )
}

pub fn read(s: &Session, target: Focus, page: usize) -> Panel {
    let world = &s.snapshot;
    let climate = world.climate;
    let (i, section) = match target {
        Focus::Column(l, k) => (s.map.lots[l].feet[k], Some((l, k))),
        Focus::Ground(i, _) => {
            let [x, z] = center(i);
            (i, s.map.sites[i].lot.map(|l| (l, s.map.lots[l].bay(x, z))))
        }
    };
    let [x, z] = center(i);
    let cell = &s.water()[i];
    let ground = &s.map.sites[i];
    let mineral = world.remains[i];
    let bed = world.land.bed.get(i).copied().unwrap_or_default();
    let stand = bed.stand;
    let reach = climate.harbour(s.shown);
    let sky = climate.weather(s.map.seed, s.shown);
    let station = Station::at(s.shown);
    let source = match reach.source {
        GaugeSource::SixMinutes => "Six minutes",
        GaugeSource::Hourly => "Hourly",
        GaugeSource::Gap => "Gap estimate",
        GaugeSource::Synthetic => "Harmonic",
    };
    let basic = world.version < district::STRATA;
    let chart = |title, rows, note: &str| Panel {
        title,
        rows,
        note: note.to_owned(),
        coordinate: format!("{:02}/{PAGES:02}    X {x:+.0}   Z {z:+.0} m", page + 1),
    };
    let archived = climate == Climate::Hourly;
    if !basic
        && (page == 1 || page == 2)
        && let Some((l, k)) = section
    {
        let b = world.buildings[l][k];
        let f = b.frame;
        let last = world
            .failures
            .iter()
            .rev()
            .find(|e| e.lot == l && e.bay == k);
        if page == 1 {
            let broken = b.levels == 0;
            let (member, level, load, resistance, driver) = if broken && let Some(e) = last {
                let a = e.fracture;
                (a.member, a.origin, a.demand, a.capacity, a.audit.driver)
            } else {
                (f.critical, f.level, b.demand, b.capacity, f.audit.driver)
            };
            let event = last
                .map(|e| format!("Year {:.1}", e.time as f64 / YEAR as f64))
                .unwrap_or("None".into());
            return chart(
                if broken { "Final load" } else { "Load path" },
                [
                    (
                        "Bay / storeys",
                        format!("{} / {} of {}", k + 1, b.levels, s.map.lots[l].floors),
                    ),
                    (
                        "Governing check",
                        if level > 0 {
                            format!("{member:?} · {level}")
                        } else {
                            "Pending".into()
                        },
                    ),
                    ("Load / limit", format!("{load:.3} / {resistance:.3}")),
                    ("Largest loss", format!("{driver:?}")),
                    ("Settlement", mm(1000. * f.settlement_m)),
                    ("Last failure", event),
                ],
                if broken {
                    "The last failed support is shown. Its upper floors lost their bearing in the same event."
                } else {
                    "Ties share load with adjacent bays. The two load values are model indices."
                },
            );
        }
        return chart(
            "Wall exposure",
            [
                ("Damp", pct(b.damp)),
                ("Carbonation", mm(b.weathering.carbonation_mm)),
                ("Chloride index", pct(b.weathering.chloride)),
                ("Surface loss", pct(b.spall)),
                ("Timber decay", pct(b.rot)),
                (
                    "Cellar",
                    mm(s.water()[s.map.lots[l].roof[k]].cycle.basement_mm),
                ),
            ],
            if b.levels > 0 {
                "Moisture and salt attack joints and reinforcement. Cold wet cycles open more cracks."
            } else {
                "Damage at loss of the last wall. The cellar can continue to drain under the rubble."
            },
        );
    }
    match page {
        1 if !basic => chart(
            "New ground",
            [
                ("Relative rise", m(bed.rise_m)),
                ("Loose stone", format!("{:.1} kg", bed.blocks_kg)),
                ("Fine material", format!("{:.1} kg", bed.sand_kg)),
                ("Compaction", pct(bed.packing)),
                ("Root lift", mm(bed.heave_m * 1000.)),
                ("Settlement", m(bed.sag_m)),
            ],
            "The two mineral stocks cover 16 square metres. Pin a building to follow its critical member.",
        ),
        2 => chart(
            "Street exposure",
            [
                ("Wearing course", pct(1. - mineral.breakup)),
                ("Steel lost", format!("{:.3} mm", mineral.loss_mm)),
                ("Exposure", format!("{:.1} y", mineral.dose_years)),
                ("Seal damage", pct(mineral.rubber)),
                ("Pane failure", pct(mineral.glass)),
                ("Overburden", mm(mineral.cover_mm)),
            ],
            "These are local exposures. Thin steel can perforate while heavier sections remain.",
        ),
        3 if !basic => chart(
            "Water",
            [
                ("Surface mean", mm(cell.pool)),
                ("Aquifer", mm(cell.groundwater)),
                ("Seep, last step", mm(bed.seep_mm)),
                (
                    "Flood access",
                    if bed.sill_m < 30. {
                        m(bed.sill_m)
                    } else {
                        "Closed".into()
                    },
                ),
                (
                    "Sea depth",
                    mm(1000.
                        * bed.inundation(reach.water_m, ground.surface.height() + terrace_m(x))),
                ),
                ("Salt index", pct(bed.brine)),
            ],
            "Sea access needs a continuous low path. Seepage covers five days. Rain pools preview this storm.",
        ),
        4 if !basic && (bed.marsh.hydroperiod > 0.001 || bed.marsh.sediment_mm > 0.1) => chart(
            "Tidal meadow",
            [
                ("Time flooded", pct(bed.marsh.hydroperiod)),
                ("Tall cordgrass", pct(bed.marsh.tall)),
                ("Short meadow", pct(bed.marsh.short)),
                ("Tidal deposit", mm(bed.marsh.sediment_mm as f32)),
                ("Scour loss", mm(bed.marsh.exported_mm as f32)),
                ("Wave shelter", pct(1. - bed.marsh.shelter())),
            ],
            "Growing months count more. Flooding brings sediment. Stems slow erosion, raising the bed until the tide reaches it less often.",
        ),
        4 if !basic && cell.tree > 0. => chart(
            "Living stand",
            [
                ("Leading tree", format!("{:?}", cell.species(ground))),
                ("Age", format!("{:.1} y", cell.age)),
                ("Diameter", format!("{:.1} cm", stand.dbh_cm)),
                ("Height", m(stand.height_m(cell.species(ground)))),
                (
                    "Dry mass",
                    format!("{:.1} kg", stand.biomass_kg(cell.species(ground))),
                ),
                ("Root stress", pct(stand.anoxia)),
            ],
            "Diameter is estimated at breast height. A leading tree represents this site and shades its neighbours.",
        ),
        4 if !basic => chart(
            "Forest gap",
            [
                ("Seed bank", pct(cell.seeds)),
                ("Herbs", pct(cell.grass)),
                ("Scrub", pct(cell.scrub)),
                ("Prior loss", format!("{:?}", stand.cause)),
                ("Salt stress", pct(bed.brine)),
                ("Root stress", pct(stand.anoxia)),
            ],
            "Shade, flooding and salinity affect establishment. Recruitment comes from nearby trees and remote seed rain.",
        ),
        5 if !basic => chart(
            "Decomposition",
            [
                ("Last death", format!("{:?}", stand.cause)),
                (
                    "Dead wood",
                    format!("{:.1} kg", stand.chips_kg + stand.wood_kg),
                ),
                ("Fungal activity", pct(bed.fungi)),
                ("Litter", format!("{:.2} kg/m²", bed.detritus)),
                ("Humus", format!("{:.2} kg/m²", bed.humus)),
                ("Available N", format!("{:.1} g/m²", bed.nitrogen)),
            ],
            "Damp wood breaks down faster. Prolonged flooding and salt can slow that return to the soil.",
        ),
        6 => chart(
            "Experiment",
            [
                ("Model", world.version.to_string()),
                ("Seed", world.seed.to_string()),
                ("Trial", format!("{:02}", world.trial)),
                ("Lost floors", world.failures.len().to_string()),
                (
                    "Mineral export",
                    format!("{:.1} t", world.land.exported_kg / 1000.),
                ),
                ("Slumps", world.land.slumps.to_string()),
            ],
            &format!(
                "{}. Press N then R to change the trial. The outputs are illustrative.",
                Parameters::label(world.trial)
            ),
        ),
        7 => chart(
            "Climate",
            [
                ("History", climate.label().to_owned()),
                (
                    "Gauge record",
                    if climate.has_gauge() {
                        utc_reading(reach)
                    } else {
                        "—".into()
                    },
                ),
                ("Tide source", source.into()),
                ("Sea level", m(reach.water_m)),
                ("Air", format!("{:.1} °C", sky.temp_c)),
                ("Precipitation", format!("{:.2} mm/h", sky.rain_mm_h)),
            ],
            if climate.has_gauge() {
                "Gauge time follows the 1991–2020 record on repeat. Height is relative to the street."
            } else {
                "The harbour uses a harmonic tide. Scenario differences are illustrative."
            },
        ),
        8 => {
            let et = station.demand(sky.temp_c, sky.wind_ms, sky.sun_height, sky.cloud);
            chart(
                "Sky and air",
                [
                    (
                        "Sun altitude",
                        format!("{:.1}°", sky.sun_height.clamp(-1., 1.).asin().to_degrees()),
                    ),
                    ("Cloud cover", pct(sky.cloud)),
                    (
                        "Visibility",
                        station
                            .visibility_km
                            .filter(|_| archived)
                            .map(|v| format!("{v:.1} km"))
                            .unwrap_or("Estimated".into()),
                    ),
                    (
                        "Humidity",
                        station
                            .humidity
                            .filter(|_| archived)
                            .map(pct)
                            .unwrap_or("—".into()),
                    ),
                    (
                        "Pressure",
                        station
                            .pressure_kpa
                            .filter(|_| archived)
                            .map(|p| format!("{p:.1} kPa"))
                            .unwrap_or("—".into()),
                    ),
                    (
                        "Grass demand",
                        et.filter(|_| archived)
                            .map(|v| format!("{v:.3} mm/h"))
                            .unwrap_or("Daily rule".into()),
                    ),
                ],
                "Grass demand estimates potential drying. Actual loss also depends on water, shade and foliage.",
            )
        }
        9 => chart(
            "Wind and rain",
            [
                ("Speed", ms(Some(sky.wind_ms))),
                ("Reported gust", ms(station.gust_ms.filter(|_| archived))),
                (
                    "Wind from",
                    station
                        .direction_deg
                        .filter(|_| archived)
                        .map(|d| format!("{d:.0}°"))
                        .unwrap_or("—".into()),
                ),
                (
                    "Temperature",
                    if archived && station.temp_c.is_some() {
                        "Station"
                    } else {
                        "Daily curve"
                    }
                    .into(),
                ),
                (
                    "Wind source",
                    if archived && station.wind_ms.is_some() {
                        "Station"
                    } else {
                        "Estimated"
                    }
                    .into(),
                ),
                (
                    "Rain timing",
                    if archived && !station.estimated_rain {
                        "Station"
                    } else {
                        "Estimated"
                    }
                    .into(),
                ),
            ],
            "Missing gusts say nothing about calm conditions. The measured weather history repeats every 30 years.",
        ),
        _ => chart(
            "Earlier history",
            [
                ("Model", world.version.to_string()),
                ("Seed", world.seed.to_string()),
                ("Ground wetness", pct(cell.wet)),
                ("Surface mean", mm(cell.pool)),
                ("Roots", pct(cell.roots)),
                ("Damage", pct(cell.damage)),
            ],
            "This point predates the new site histories. A new world activates the expanded model.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn panels_follow_a_real_bay_and_distinguish_modeled_and_observed_air() {
        let mut session = Session::new(district::Timeline::new(1979));
        let target = Focus::Column(31, 3);
        assert_eq!(read(&session, target, 1).title, "Load path");
        for page in 1..PAGES {
            for focus in [target, Focus::Ground(0, 0)] {
                let panel = read(&session, focus, page);
                assert!(panel.rows.iter().all(|(_, v)| !v.contains("NaN")));
            }
        }
        assert_eq!(read(&session, target, 7).rows[2].1, "Harmonic");
        session.replace(district::Timeline::scenario(1979, Climate::Hourly));
        assert_ne!(read(&session, target, 7).rows[2].1, "Harmonic");
    }
}
