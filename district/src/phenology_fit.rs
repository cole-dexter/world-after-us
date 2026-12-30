//! Refit the growing-season thresholds from CC0 Harvard Forest data.
//! No Harvard Forest records are needed by the desktop build.
use super::*;
use crate::climate::archive::observation;

const FISHER: &[u8; 8 * 22 * 360] = include_bytes!("../data/fisher.bin");
const RECORDS: &str = include_str!("../data/phenology.csv");
const TRAIN: usize = 12; // 2002–2013. Withhold 2014–2023.

fn model_day(year: usize, mut doy: usize) -> usize {
    for (m, n) in [
        31,
        28 + usize::from(year.is_multiple_of(4)),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ]
    .into_iter()
    .enumerate()
    {
        if doy <= n {
            return m * 30 + (2 * doy - 1) * 30 / (2 * n);
        }
        doy -= n;
    }
    panic!("invalid recorded day")
}

fn scores(rows: &[(Vec<[f32; 3]>, [usize; 3])], threshold: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| {
        rows.iter()
            .map(|(curve, observed)| {
                let date = curve.iter().position(|v| v[k] >= threshold[k]).unwrap();
                date.abs_diff(observed[k]) as f32
            })
            .sum::<f32>()
            / rows.len() as f32
    })
}

#[test]
fn paired_field_observations() {
    for (kind, tag, old) in [
        (0, "QURU", [212., 10.5, 38.]),
        (1, "ACRU", [149., 10.5, 34.]),
        (3, "BEAL", [127., 10.5, 32.]),
    ] {
        let mut rows = Vec::new();
        for line in RECORDS.lines().skip(1) {
            let f: Vec<_> = line.split(',').collect();
            if f[1] != tag {
                continue;
            }
            let year = f[0].parse::<usize>().unwrap();
            assert_eq!(year, 2002 + rows.len());
            let dates = [2, 4, 5].map(|idx| model_day(year, f[idx].parse().unwrap()));
            let mut curve = vec![[0.; 3]; 360];
            let mut season = Season::default();
            let day = |i| observation(FISHER, 0, (year as u64 - 2002) * 360 + i);
            for (i, v) in curve.iter_mut().enumerate().skip(40) {
                let i = i as u64;
                season.add(day(i - 1), day(i), i, (i + 1) * DAY, 40 * DAY);
                *v = [
                    season.heat,
                    season.autumn[kind].age,
                    season.autumn[kind].loss,
                ];
            }
            rows.push((curve, dates));
        }
        assert_eq!(rows.len(), 22);
        let (fit, test) = rows.split_at(TRAIN);
        let medians: [f32; 3] = std::array::from_fn(|k| {
            let mut x: Vec<_> = fit
                .iter()
                .map(|(curve, dates)| curve[dates[k]][k])
                .collect();
            x.sort_by(f32::total_cmp);
            ((x[TRAIN / 2 - 1] + x[TRAIN / 2]) * 0.5).round()
        });
        assert_eq!(medians, MIDPOINTS[kind]);
        println!(
            "{tag} medians {medians:?}, withheld MAE before {:?}, after {:?}",
            scores(test, old),
            scores(test, medians)
        );
    }
}
