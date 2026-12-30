//! Matched runs through the exact visitor timeline. Emit a small row at
//! each survey date. With --balance, also account for every five-day step.
use district::*;
use std::{env, io::Write};

/// Remeasure individual survivors on each decadal visit. The mixed
/// denominator for live area includes young and disturbed plots, while
/// diameter increment is conditional on the same stem surviving.
fn plot(t: &Timeline, last: &mut [(u16, f32)], out: &mut impl Write) {
    let mut groups = [[0f64; 7]; 5];
    let y = t.now.seconds / YEAR;
    for (i, b) in t.now.land.bed.iter().enumerate() {
        let c = &t.now.cells[i];
        let sp = c.species(&t.map.sites[i]);
        let row = &mut groups[sp as usize];
        if c.tree > 0. {
            row[0] += 1.;
            if b.stand.dbh_cm >= 12.7 {
                row[1] += 1.;
                row[2] += f64::from(b.stand.basal_area_m2());
            }
            if last[i].0 == c.cohort.generation && last[i].1 >= 12.7 {
                row[3] += 1.;
                row[4] += f64::from(b.stand.dbh_cm - last[i].1) / 10.;
            }
            row[5] += f64::from(b.stand.biomass_kg(sp));
        }
        groups[b.stand.log_species as usize][6] += f64::from(b.stand.wood_kg);
        last[i] = (c.cohort.generation, b.stand.dbh_cm);
    }
    for (sp, row) in TREE_TYPES.iter().zip(groups) {
        let values = row.map(|x| format!("{x:.6}"));
        writeln!(
            out,
            "{:?},{},{},{y},{sp:?},{}",
            t.now.climate,
            t.now.seed,
            t.now.trial,
            values.join(",")
        )
        .unwrap();
    }
}

#[derive(Default)]
struct Ledger {
    rain: f64,
    snow: f64,
    marine: f64,
    evaporation: f64,
    export: f64,
    residual: f64,
    absolute: f64,
    maximum: f64,
    storage: f64,
    max_salt: f32,
    peak_m: f32,
    submerged_celli_hours: f64,
    backflow: f64,
}

impl Ledger {
    fn read(&mut self, world: &Timeline) {
        let b = world.last_budget;
        let final_mm = storage(&world.now.cells);
        let error = (self.storage + b.rain + b.snowfall + b.marine_in
            - b.evaporated
            - b.exported
            - final_mm)
            / CELLS as f64;
        self.storage = final_mm;
        self.rain += b.rain / CELLS as f64;
        self.snow += b.snowfall / CELLS as f64;
        self.marine += b.marine_in / CELLS as f64;
        self.evaporation += b.evaporated / CELLS as f64;
        self.export += b.exported / CELLS as f64;
        self.backflow += b.backflow / CELLS as f64;
        self.residual += error;
        self.absolute += error.abs();
        self.maximum = self.maximum.max(error.abs());
        for b in &world.now.land.bed {
            self.max_salt = self.max_salt.max(b.brine);
            self.peak_m = self.peak_m.max(b.sea_mm * 0.001);
            self.submerged_celli_hours += f64::from(b.sea_hours);
        }
        assert!(
            error.abs() < 0.0001,
            "Water budget at {} s: {error} mm",
            world.now.seconds
        );
    }
}

fn report(t: &Timeline, a: &Ledger, balance: bool) {
    let state = &t.now;
    let year = state.seconds / YEAR;
    state.validate(&t.map).expect("survey outside model domain");
    let stats = state.statistics();
    let mut streets = 0;
    let mut breakup = 0_f64;
    let mut wear = 0_f64;
    let mut glazed = 0_f64;
    let mut trees = 0;
    let mut basal = 0_f64;
    let mut dead = 0_f64;
    let mut live = 0_f64;
    let mut height = 0_f64;
    let mut humus = 0_f64;
    let mut blocks = 0_f64;
    let mut fines = 0_f64;
    let mut salt = 0;
    let mut old = 0;
    for (i, s) in t.map.sites.iter().enumerate() {
        let c = &state.cells[i];
        let r = state.remains[i];
        let b = &state.land.bed[i];
        if s.surface.road() {
            streets += 1;
            breakup += f64::from(r.breakup);
            wear += f64::from(r.loss_mm);
            glazed += f64::from(r.glass);
        }
        if c.tree > 0. {
            let sp = c.species(s);
            if b.stand.dbh_cm >= 12.7 {
                trees += 1;
                basal += f64::from(b.stand.basal_area_m2());
            }
            if c.age > 100. {
                old += 1;
            }
            height += f64::from(b.stand.height_m(sp));
            live += f64::from(b.stand.biomass_kg(sp));
        }
        salt += usize::from(b.brine > 0.15);
        dead += f64::from(b.stand.wood_kg + b.stand.chips_kg);
        humus += f64::from(b.humus);
        blocks += b.blocks_kg;
        fines += b.sand_kg;
    }
    let ha = CELLS as f64 * f64::from(AREA_M2) / 10_000.;
    let mass_error = state.land.mineral_difference(&t.map, &state.buildings);
    let norm = streets as f64;
    let mut row = vec![
        format!("{:?}", state.climate),
        state.seed.to_string(),
        state.trial.to_string(),
        year.to_string(),
        stats.standing.to_string(),
        stats.failures.to_string(),
        stats.trees.to_string(),
        old.to_string(),
        salt.to_string(),
    ];
    let water_cumulative = [
        a.rain,
        a.snow,
        a.marine,
        a.evaporation,
        a.export,
        a.backflow,
        a.residual,
        a.absolute,
        a.maximum,
        f64::from(a.max_salt),
        f64::from(a.peak_m),
        a.submerged_celli_hours / CELLS as f64,
    ];
    for value in [
        breakup / norm,
        wear / norm,
        glazed / norm,
        trees as f64 / ha,
        basal / ha,
        live / (1000. * ha),
        dead / (1000. * ha),
        height / stats.trees.max(1) as f64,
        humus / CELLS as f64,
        blocks,
        fines,
        state.land.retained_kg,
        state.land.exported_kg,
        mass_error,
    ]
    .into_iter()
    .chain(
        if balance {
            Some(water_cumulative)
        } else {
            None
        }
        .into_iter()
        .flatten(),
    ) {
        assert!(value.is_finite());
        row.push(format!("{value:.9}"));
    }
    row.resize(35, String::new());
    for value in state.land.meadow() {
        row.push(format!("{value:.9}"));
    }
    println!("{}", row.join(","));
    std::io::stdout().flush().unwrap();
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let scenario = match args.first().map(String::as_str).unwrap_or("Bellwater") {
        "Bellwater" => Climate::Bellwater,
        "Sheltered" => Climate::Sheltered,
        "Exposed" => Climate::Exposed,
        "Gauge" => Climate::Gauge,
        "Hourly" => Climate::Hourly,
        "Historical" => Climate::Historical,
        "Warm" => Climate::Warm,
        "HighWater" => Climate::HighWater,
        "Portland" => Climate::Portland,
        _ => panic!("Unknown climate"),
    };
    let seed = args.get(1).map_or(DEFAULT_SEED, |s| s.parse().unwrap());
    let trial = args.get(2).map_or(0, |s| s.parse().unwrap());
    let balance = args.iter().any(|s| s == "--balance");
    let mut run = Timeline::trial(seed, scenario, trial).unwrap();
    let mut record = Ledger {
        storage: storage(&run.now.cells),
        ..Ledger::default()
    };
    println!(
        "climate,seed,trial,year,floors,lost,trees,trees_over_100,saline_sites,road_breakup,steel_mm,glass,stems_ha_127mm,basal_m2_ha_127mm,live_Mg_ha,wood_Mg_ha,tree_height_m,humus_kg_m2,blocks_kg,sand_kg,on_decks_kg,exported_kg,error_kg,rain_mm,snow_mm,marine_mm,evap_mm,out_mm,backflow_mm,residual_mm,sum_abs_mm,worst_step_mm,salt_max,peak_sea_depth_m,flood_hours,tall_m2,short_m2,tidal_in_m3,tidal_out_m3,tidal_storage_m3"
    );
    let mut census = args.iter().find_map(|s| s.strip_prefix("--census=")).map(|path| {
        let mut f=std::io::BufWriter::new(std::fs::File::create_new(path).unwrap());
        writeln!(f,"climate,seed,trial,year,species,living,large,area_m2,survivors,sum_annual_increment_cm,biomass_kg,logs_kg").unwrap();
        f
    });
    let mut last = vec![(0, 0.); CELLS];
    let dates = [
        0, 1, 5, 10, 20, 35, 50, 70, 90, 100, 118, 150, 171, 200, 250, 300, 400, 500, 600, 700,
        800, 900, MAX_YEAR,
    ];
    for y in 0..=MAX_YEAR {
        let plot_due = census.is_some() && y.is_multiple_of(10);
        if !(plot_due || dates.contains(&y)) {
            continue;
        }
        let target = y * YEAR;
        if balance {
            while run.now.seconds < target {
                run.seek_part(target, 1);
                record.read(&run);
            }
        } else {
            run.seek(target);
        }
        if plot_due && let Some(f) = &mut census {
            plot(&run, &mut last, f);
        }
        if dates.contains(&y) {
            report(&run, &record, balance);
        }
    }
    if let Some(f) = &mut census {
        f.flush().unwrap();
    }
    let before = run.now.clone();
    run.seek(YEAR * 53 + MONTH + 1337);
    run.seek(LIMIT);
    assert!(before == run.now, "rewind changed output");
    if let Some(path) = args.iter().find_map(|s| s.strip_prefix("--save=")) {
        let f = std::fs::File::create_new(path).unwrap();
        let mut out = std::io::BufWriter::new(f);
        serde_json::to_writer(&mut out, &before).unwrap();
        out.flush().unwrap();
    }
}
