use district::*;

#[test]
fn spatial_partition_and_downspouts() {
    for seed in [0, 1, DEFAULT_SEED, u64::MAX] {
        let map = District::new(seed);
        let mut count = vec![0; CELLS];
        for (chunk, ids) in map.chunks.iter().enumerate() {
            for &i in ids {
                let [x, z] = center(i);
                assert_eq!(index(x, z), i);
                assert_eq!(block_at(x, z), chunk);
                count[i] += 1;
            }
        }
        assert!(count.into_iter().all(|n| n == 1));
        for (i, s) in map.sites.iter().enumerate() {
            assert!(
                s.neighbors
                    .iter()
                    .all(|n| map.sites[*n].neighbors.contains(&i))
            );
            if s.surface == Surface::Roof {
                assert_ne!(map.sites[s.outlet].surface, Surface::Roof);
            } else if i != s.outlet {
                assert!(map.sites[s.outlet].grade < s.grade);
            }
        }
    }
}

#[test]
fn water_balances_even_when_flooded() {
    let mut t = Timeline::new(DEFAULT_SEED);
    let c = &mut t.now.cells;
    let mut buf = vec![0.; CELLS];
    for rain in [0., 0.5, 5., 30., 180., 0., 0.] {
        let f = Forcing {
            rain,
            et: 12.,
            ..Default::default()
        };
        let start = storage(c);
        let b = water_step(&t.map, c, f, &mut buf);
        let residual =
            (start + b.rain - b.evaporated - b.exported - storage(c)).abs() / CELLS as f64;
        assert!(residual < 0.00002, "unaccounted water {residual} mm");
        assert!(c.iter().all(Cell::valid));
    }
}

#[test]
fn blocked_drain_and_freeze_damage_have_causes() {
    let mut t = Timeline::new(2);
    let i = t.map.sites.iter().position(|s| s.drain).unwrap();
    let mut blocked = t.now.cells.clone();
    blocked[i].clog = 1.;
    let f = Forcing {
        rain: 35.,
        et: 0.,
        frost: 1.,
        ..Default::default()
    };
    let mut incoming = vec![0.; CELLS];
    water_step(&t.map, &mut t.now.cells, f, &mut incoming);
    water_step(&t.map, &mut blocked, f, &mut incoming);
    assert!(storage(&blocked) > storage(&t.now.cells));
    let mut dry = Cell::default();
    let mut wet = Cell { wet: 1., ..dry };
    let mut rooted = Cell { roots: 0.9, ..wet };
    for c in [&mut dry, &mut wet, &mut rooted] {
        weathering(&t.map.sites[i], c, f);
    }
    assert!(rooted.damage > wet.damage && wet.damage > dry.damage);
}

#[test]
fn tied_neighbor_prevents_local_failure() {
    let mut t = Timeline::new(704);
    t.now.buildings[0][0].crack = 1.;
    t.now.buildings[0][0].corrosion = 0.7;
    let mut cut = t.now.clone();
    cut.buildings[0][1].levels = 0;
    cut.buildings[0][2].levels = 0;
    for world in [&mut t.now, &mut cut] {
        buildings_step(
            &t.map,
            &mut world.cells,
            &mut world.buildings,
            &mut world.failures,
            Forcing::default(),
            MONTH,
        );
    }
    assert!(t.now.failures.is_empty());
    assert_eq!(cut.failures.len(), 1);
    assert_eq!((cut.failures[0].lot, cut.failures[0].bay), (0, 0));
    assert!(cut.failures[0].rubble.iter().all(|f| f.p[1] >= 0.));
}

#[test]
fn seeds_and_growth_are_spatial() {
    let map = District::new(44);
    let mut a = vec![
        Cell {
            wet: 0.9,
            damage: 0.9,
            ..Cell::default()
        };
        CELLS
    ];
    let mut b = a.clone();
    let i = index(0., 0.);
    a[i + 1].tree = 1.;
    for c in [&mut a, &mut b] {
        succession(
            &map.sites,
            c,
            &mut Vec::new(),
            Forcing {
                growing: 1.,
                ..Default::default()
            },
            1,
        );
    }
    assert!(a[i].seeds > b[i].seeds && a[i].grass > b[i].grass);
    assert_eq!(a[i - 4], b[i - 4]);
}

#[test]
fn schedules_load_and_rewind_agree() {
    let target = YEAR * 14 + 17 * DAY + 157;
    let mut direct = Timeline::new(1);
    let mut stepped = Timeline::new(1);
    assert_ne!(direct.now.cells, Timeline::new(2).now.cells);
    direct.seek(target);
    for n in 0..213 {
        stepped.seek(n * MONTH / 2 + 107);
    }
    let bytes = serde_json::to_vec(&stepped.now).unwrap();
    let mut loaded = Timeline::load(serde_json::from_slice(&bytes).unwrap()).unwrap();
    stepped.seek(target);
    while !loaded.seek_part(target, 17) {}
    assert!(stepped.now == direct.now && loaded.now == direct.now);
    let original = direct.now.clone();
    direct.seek(YEAR * 10 + 1);
    direct.seek(target);
    assert!(direct.now == original);
    loaded.seek(0);
    assert!(loaded.now == Snapshot::fresh(&loaded.map));
}

#[test]
fn malformed_save_is_rejected() {
    let mut t = Timeline::new(3);
    t.now.version = SNAPSHOT_VERSION + 1;
    assert!(t.now.validate(&t.map).is_err());
    t.now.version = SNAPSHOT_VERSION;
    t.now.cells[4].wet = f32::NAN;
    assert!(t.now.validate(&t.map).is_err());
    t.now.cells[4].wet = 0.;
    t.now.buildings[0][1].levels -= 1;
    assert!(t.now.validate(&t.map).is_err());
}

#[test]
fn five_centuries_remain_bounded() {
    let mut t = Timeline::new(DEFAULT_SEED);
    for year in (5..=500).step_by(5) {
        t.seek(year * YEAR);
        t.now.validate(&t.map).unwrap();
    }
    t.seek(LIMIT + YEAR);
    assert_eq!(t.now.seconds, LIMIT);
    assert!(t.now.failures.len() > 50);
    assert!(t.now.statistics().trees > 200);
    assert_eq!(t.checkpoints(), 51);
    let mut bounced = false;
    for event in &t.now.failures {
        for (j, fragment) in event.rubble.iter().enumerate() {
            let path = event.trajectory(&t.map, j);
            assert!(path.len() <= MAX_FALL_STEPS + 1);
            assert_eq!(path.last(), Some(&fragment.p));
            assert!(
                path.iter()
                    .all(|p| p[1] >= 0. && p.iter().all(|v| v.is_finite()))
            );
            bounced |= path
                .windows(3)
                .any(|p| p[0][1] > p[1][1] && p[2][1] > p[1][1]);
        }
    }
    assert!(bounced);
}

#[test]
fn time_of_day_and_seasons_vary_before_the_next_tick() {
    let mut t = Timeline::new(DEFAULT_SEED);
    let a = t.now.weather();
    let cells = t.now.cells.clone();
    t.seek(DAY / 3);
    assert!(a.daylight > t.now.weather().daylight);
    assert!(cells == t.now.cells);
    assert!(a.temp_c > weather(DEFAULT_SEED, YEAR / 2).temp_c);
}
