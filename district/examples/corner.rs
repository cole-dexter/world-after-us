//! Locate the first failure at the bakery without consulting the tour.
//! Print each governing member once, however many storeys came down.
use district::*;

fn main() {
    let mut t = Timeline::new(DEFAULT_SEED);
    let id = t
        .map
        .lots
        .iter()
        .position(|l| (l.block, l.corner) == (9, 3))
        .unwrap();
    println!(
        "day,lot,bay,from,through,member,demand,capacity,driver,deduction,settlement_mm,deflections"
    );
    let mut read = 0;
    for y in [50, 100, 150, 200, 250, 300, MAX_YEAR] {
        t.seek(y * YEAR);
        t.now.validate(&t.map).unwrap();
        for group in
            t.now.failures[read..].chunk_by(|a, b| (a.time, a.lot, a.bay) == (b.time, b.lot, b.bay))
        {
            let e = &group[0];
            if e.lot != id {
                continue;
            }
            let f = e.fracture;
            let walls = group
                .iter()
                .flat_map(|e| &e.fracture.impacts)
                .filter(|i| i.deflection > 0)
                .count();
            println!(
                "{},{},{},{},{},{:?},{:.6},{:.6},{:?},{:.6},{:.2},{}",
                e.time / DAY,
                id,
                e.bay,
                f.origin,
                e.level,
                f.member,
                f.demand,
                f.capacity,
                f.audit.driver,
                f.audit.deducted,
                f.settlement_m * 1000.,
                walls
            );
        }
        read = t.now.failures.len();
        if t.now.buildings[id].iter().all(|b| b.levels == 0) {
            break;
        }
    }
}
