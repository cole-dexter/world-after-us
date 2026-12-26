//! Paired sensitivity check. Keep one full timeline resident at a time.
use district::*;

const CLIMATES: [Climate; 3] = [Climate::Bellwater, Climate::Portland, Climate::Warm];
const SEEDS: [u64; 5] = [DEFAULT_SEED, 1, 44, 704, u64::MAX];
const END: u64 = 100 * YEAR;
const HEADINGS: [&str; 6] = [
    "Pooled mm",
    "Breakup %",
    "Steel mm",
    "Floors left %",
    "Tree sites",
    "Canopy %",
];
type Measures = [f64; HEADINGS.len()];

fn run(seed: u64, climate: Climate) -> Measures {
    let mut t = Timeline::scenario(seed, climate);
    let original = t.now.statistics().standing;
    let roads: Vec<usize> = (0..CELLS)
        .filter(|&i| t.map.sites[i].surface.road())
        .collect();
    assert!(!roads.is_empty() && original > 0);

    // Each regular five-day boundary gets one vote. An instantaneous
    // anniversary water depth would be dominated by the last storm.
    let mut water = 0.;
    for tick in 1..=END / STEP {
        t.seek(tick * STEP);
        water += roads
            .iter()
            .map(|&i| f64::from(t.now.cells[i].pool))
            .sum::<f64>();
        if t.now.seconds.is_multiple_of(CHECKPOINT) {
            t.now.validate(&t.map).unwrap();
            assert_eq!(t.now.climate, climate);
            assert_eq!(t.now.statistics().standing + t.now.failures.len(), original);
            for (lot, bays) in t.map.lots.iter().zip(&t.now.buildings) {
                for b in bays {
                    let expected = f32::from(lot.floors - b.levels) * mineral_kg(lot);
                    let w = b.weathering;
                    assert!((expected - w.rubble_kg - w.fines_kg).abs() < 0.1);
                }
            }
        }
    }
    let n = roads.len() as f64;
    let average = |f: fn(&Remains) -> f32| {
        roads
            .iter()
            .map(|&i| f64::from(f(&t.now.remains[i])))
            .sum::<f64>()
            / n
    };
    let stats = t.now.statistics();
    let canopy = t.now.cells.iter().map(|c| f64::from(c.tree)).sum::<f64>();
    let values = [
        water / (n * (END / STEP) as f64),
        100. * average(|r| r.breakup),
        average(|r| r.loss_mm),
        100. * stats.standing as f64 / original as f64,
        stats.trees as f64,
        100. * canopy / CELLS as f64,
    ];
    assert!(values.iter().all(|x| x.is_finite()));
    values
}

fn summarize(label: &str, values: &[Measures]) {
    for (i, name) in HEADINGS.iter().enumerate() {
        let column = values.iter().map(|v| v[i]);
        let min = column.clone().fold(f64::INFINITY, f64::min);
        let max = column.clone().fold(f64::NEG_INFINITY, f64::max);
        let mean = column.sum::<f64>() / values.len() as f64;
        println!("| {label} | {name} | {mean:.3} | {min:.3} | {max:.3} |");
    }
}

fn main() {
    print!("| Seed | Climate |");
    for label in HEADINGS {
        print!(" {label} |");
    }
    println!("\n| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |");
    let rows = SEEDS.map(|seed| {
        CLIMATES.map(|climate| {
            let values = run(seed, climate);
            print!("| {seed} | {climate:?} |");
            for v in values {
                print!(" {v:.3} |");
            }
            println!();
            values
        })
    });
    println!("\n| Scenario or difference | Metric | Mean | Min | Max |");
    println!("| --- | --- | ---: | ---: | ---: |");
    for (j, climate) in CLIMATES.iter().enumerate() {
        summarize(&format!("{climate:?}"), &rows.map(|seed| seed[j]));
    }
    // Always subtract within a seed before reducing across seeds.
    for (j, k) in [(1, 0), (2, 1), (2, 0)] {
        let label = format!("{:?} minus {:?}", CLIMATES[j], CLIMATES[k]);
        let pairs = rows.map(|seed| std::array::from_fn(|i| seed[j][i] - seed[k][i]));
        summarize(&label, &pairs);
    }
}
