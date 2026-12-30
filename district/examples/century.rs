//! Headless benchmark using the same district, tick schedule and checkpoint ring
//! as interactive exploration. No rendering, sleeping or skipped simulation.
use district::*;
use std::time::Instant;
fn main() {
    let seed = std::env::args()
        .nth(1)
        .map(|v| v.parse::<u64>().expect("expected unsigned seed"))
        .unwrap_or(DEFAULT_SEED);
    let mut t = Timeline::new(seed);
    let start = Instant::now();
    println!("seed {seed}, {CELLS} cells, {} buildings", t.map.lots.len());
    println!("year | herbs scrub crown ivy wet damage | stands pools floors failures | elapsed");
    for y in [
        0, 1, 5, 10, 25, 50, 75, 100, 125, 150, 175, 200, 250, 300, 400, 500, 600, 700, 800, 900,
        MAX_YEAR,
    ] {
        t.seek(y * YEAR);
        let s = t.now.statistics();
        println!(
            "{y:4} | {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} | {:4} {:4} {:4} {:4} | {:.3} s",
            s.grass,
            s.scrub,
            s.canopy,
            s.ivy,
            s.wet,
            s.damage,
            s.trees,
            s.ponds,
            s.standing,
            s.failures,
            start.elapsed().as_secs_f64()
        );
        t.now.validate(&t.map).unwrap();
    }
    // Record the bakery event used by the native debris regression.
    if let Some(event) = t.now.failures.iter().find(|event| {
        let lot = &t.map.lots[event.lot];
        (lot.block, lot.corner) == (9, 3)
    }) {
        println!(
            "first bakery loss at day {} in bay {}",
            event.time / DAY,
            event.bay
        );
    }
    let before = t.now.clone();
    let start = Instant::now();
    t.seek(53 * YEAR + MONTH + 1337);
    let rewound = start.elapsed();
    t.seek(LIMIT);
    assert_eq!(t.now, before);
    println!(
        "{MAX_YEAR} -> 53 years + 1 month + 1337 s in {rewound:.3?}, {} checkpoints, exact restoration",
        t.checkpoints()
    );
    println!(
        "{} bytes for the final snapshot",
        serde_json::to_vec(&t.now).unwrap().len()
    );
}
