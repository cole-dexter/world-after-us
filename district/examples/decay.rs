//! Spatial summary of one reproducible exposure history. All depths in mm.
use district::*;
fn main() {
    let seed = std::env::args()
        .nth(1)
        .map_or(DEFAULT_SEED, |s| s.parse().expect("unsigned seed"));
    let mut t = Timeline::new(seed);
    println!("seed {seed}");
    println!(
        "year | road breakup % | cover mm | steel loss mm [min, mean, max] | floors | collapsed bays | disintegration % | burial mm"
    );
    for yr in [0, 25, 50, 100, 150, 200, 300, 500, 750, MAX_YEAR] {
        t.seek(yr * YEAR);
        t.now.validate(&t.map).unwrap();
        let roads: Vec<_> = t
            .map
            .sites
            .iter()
            .zip(&t.now.remains)
            .filter_map(|(s, r)| s.surface.road().then_some(r))
            .collect();
        let mean = |field: fn(&Remains) -> f32| {
            roads.iter().map(|r| field(r)).sum::<f32>() / roads.len() as f32
        };
        let min = roads.iter().map(|r| r.loss_mm).fold(f32::MAX, f32::min);
        let max = roads.iter().map(|r| r.loss_mm).fold(0., f32::max);
        let mut count = 0_usize;
        let mut wear = 0.;
        let mut burial = 0.;
        for (b, r) in t
            .now
            .buildings
            .iter()
            .flatten()
            .zip(t.now.ruins.iter().flatten())
        {
            if b.levels == 0 {
                wear += r.disintegration;
                burial += r.burial_mm;
                count += 1;
            }
        }
        let bays = count.max(1) as f32;
        println!(
            "{yr:4} | {:6.2} | {:6.1} | [{min:.2}, {:.2}, {max:.2}] | {:4} | {count:4} | {:6.2} | {:6.1}",
            mean(|r| r.breakup) * 100.,
            mean(|r| r.cover_mm),
            mean(|r| r.loss_mm),
            t.now.statistics().standing,
            wear * 100. / bays,
            burial / bays
        );
    }
}
