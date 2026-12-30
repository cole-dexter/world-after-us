//! Compare live canopy cohorts and the conserved inventory of failed floors.
use district::*;

fn main() {
    let seed = std::env::args()
        .nth(1)
        .map_or(DEFAULT_SEED, |s| s.parse().expect("unsigned seed"));
    let mut t = Timeline::new(seed);
    println!("seed {seed}");
    println!(
        "year | oak | maple | pine | birch | willow | sites with wood > 0.1 | floors | coarse t | fine t"
    );
    for year in [0, 10, 25, 50, 100, 150, 200, 300, 500, 750, 1000] {
        t.seek(year * YEAR);
        t.now.validate(&t.map).unwrap();
        let mut trees = [0; 5];
        let mut dead = 0;
        for (cell, site) in t.now.cells.iter().zip(&t.map.sites) {
            if cell.tree > 0. {
                trees[cell.species(site) as usize] += 1;
            }
            dead += usize::from(cell.cohort.deadwood > 0.1);
        }
        let [oak, maple, pine, birch, willow] = trees;
        let mut coarse = 0.;
        let mut fines = 0.;
        for (lot, bays) in t.map.lots.iter().zip(&t.now.buildings) {
            for b in bays {
                let initial = mineral_kg(lot) * f32::from(lot.floors - b.levels);
                let w = b.weathering;
                assert!((initial - w.rubble_kg - w.fines_kg).abs() < 0.1);
                coarse += f64::from(w.rubble_kg);
                fines += f64::from(w.fines_kg);
            }
        }
        println!(
            "{year} | {oak} | {maple} | {pine} | {birch} | {willow} | {dead} | {} | {:.1} | {:.1}",
            t.now.statistics().standing,
            coarse / 1000.,
            fines / 1000.
        );
    }
}
