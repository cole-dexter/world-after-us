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
fn tree_age_allows_a_millennium_of_monthly_growth() {
    let mut tree = Cell {
        age: 21.,
        ..Default::default()
    };
    for _ in 0..12 * MAX_YEAR {
        tree.age += 1. / 12.;
    }
    assert!(tree.valid());
    tree.age = MAX_YEAR as f32 + 100.;
    assert!(!tree.valid());
}

#[test]
fn millennium_remains_bounded() {
    assert_eq!(MAX_YEAR, 1_000);
    let mut t = Timeline::new(DEFAULT_SEED);
    let mut resumed = None;
    for year in (5..=MAX_YEAR).step_by(5) {
        t.seek(year * YEAR);
        t.now.validate(&t.map).unwrap();
        if year == 500 {
            // Continue a saved world across the former endpoint with a different work budget.
            let bytes = serde_json::to_vec(&t.now).unwrap();
            let mut old = Timeline::load(serde_json::from_slice(&bytes).unwrap()).unwrap();
            while !old.seek_part(505 * YEAR, 7) {}
            resumed = Some(old.now);
        }
        if year == 505 {
            assert!(resumed.take().unwrap() == t.now);
        }
    }
    t.seek(LIMIT + YEAR);
    assert_eq!(t.now.seconds, LIMIT);
    assert!(t.now.failures.len() > 50);
    assert!(t.now.statistics().trees > 200);
    assert_eq!(t.checkpoints(), 101);
    let mut endpoint = Timeline::load(t.now.clone()).unwrap();
    assert!(endpoint.now == t.now);
    endpoint.now.seconds += 1;
    assert!(Timeline::load(endpoint.now).is_err());
    let mut bounced = false;
    for event in &t.now.failures {
        for (j, fragment) in event.rubble.iter().enumerate() {
            let path = event.trajectory(&t.map, j);
            assert!(path.len() <= MAX_FALL_STEPS + 1);
            assert_eq!(path.last(), Some(&fragment.p));
            // The quay datum is no longer an infinite collision plane.
            // Even an open cellar at full scour has a finite floor.
            let floor = if event.fracture.origin > 0 {
                let contact = event.fracture.impacts[j];
                let mut touched = false;
                for (step, elevation) in contact.hits {
                    if step > 0 {
                        assert_eq!(path[step as usize][1], elevation);
                        assert!(elevation >= -1.68 - 1.36 + 0.63 * fragment.radius);
                        touched = true;
                    }
                }
                assert!(contact.trapped || touched);
                -1.68 - 1.36
            } else {
                0.
            };
            assert!(
                path.iter()
                    .all(|p| p[1] >= floor && p.iter().all(|v| v.is_finite()))
            );
            bounced |= path
                .windows(3)
                .any(|p| p[0][1] > p[1][1] && p[2][1] > p[1][1]);
        }
    }
    assert!(bounced);

    // Start one second before the last decade. A fresh load has no cached
    // future, so the end state must be reconstructed across both boundaries.
    let final_bytes = serde_json::to_vec(&t.now).unwrap();
    t.seek(LIMIT - CHECKPOINT - 1);
    let bytes = serde_json::to_vec(&t.now).unwrap();
    let mut cold = Timeline::load(serde_json::from_slice(&bytes).unwrap()).unwrap();
    assert_eq!(cold.checkpoints(), 1);
    assert!(!cold.seek_part(u64::MAX, 1));
    assert_eq!(cold.now.seconds, LIMIT - CHECKPOINT);
    assert_eq!(cold.checkpoints(), 2);
    while !cold.seek_part(u64::MAX, 13) {}
    assert_eq!(cold.checkpoints(), 3);
    assert!(serde_json::to_vec(&cold.now).unwrap() == final_bytes);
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

#[test]
fn damp_footings_and_leaks_accelerate_material_loss() {
    let map = District::new(DEFAULT_SEED);
    let mut dry = Snapshot::fresh(&map);
    // Start with comparable hairline damage in both copies. Wet only one
    // corner. The remote building should see exactly the same forcing.
    let lot = &map.lots[0];
    dry.buildings[0][0].crack = 0.42;
    dry.buildings[0][0].corrosion = 0.2;
    let mut wet = dry.clone();
    let foot = &mut wet.cells[lot.feet[0]];
    foot.wet = 1.;
    foot.scrub = 0.9;
    foot.roots = 0.8;
    let roof = &mut wet.cells[lot.roof[0]];
    roof.wet = 1.;
    roof.damage = 0.9;
    roof.pool = 32.;
    for s in [&mut dry, &mut wet] {
        buildings_step(
            &map,
            &mut s.cells,
            &mut s.buildings,
            &mut s.failures,
            Forcing {
                growing: 0.9,
                warmth: 0.8,
                frost: 0.2,
                ..Default::default()
            },
            MONTH,
        );
    }
    let a = dry.buildings[0][0];
    let b = wet.buildings[0][0];
    assert!(b.damp > a.damp && b.ivy > a.ivy);
    assert!(b.crack > a.crack && b.corrosion > a.corrosion && b.rot > a.rot);
    assert!(b.spall > a.spall && b.capacity < a.capacity && b.demand > a.demand);
    assert_eq!(dry.buildings.last(), wet.buildings.last());
}

#[test]
fn aging_trees_leave_litter_under_the_same_seed_rain() {
    let map = District::new(99);
    let mut young = Snapshot::fresh(&map).cells;
    for (cell, site) in young.iter_mut().zip(&map.sites) {
        if site.surface.soil() {
            cell.tree = 0.5;
            cell.age = 12.;
        }
    }
    let mut old = young.clone();
    for c in &mut old {
        if c.tree > 0. {
            c.age = 186.;
        }
    }
    let mut extra_losses = 0;
    for month in 1..=8 {
        let mut a = young.clone();
        let mut b = old.clone();
        for c in [&mut a, &mut b] {
            succession(&map.sites, c, &mut Vec::new(), Forcing::default(), month);
        }
        for (younger, older) in a.iter().zip(&b) {
            if younger.tree > 0. && older.tree == 0. {
                assert!(older.litter > younger.litter);
                assert_eq!(older.age, 0.);
                extra_losses += 1;
            }
            assert!(older.tree <= younger.tree);
        }
    }
    assert!(extra_losses > 0);
}

#[test]
fn post_failure_save_replays_across_a_missing_checkpoint() {
    let mut continuous = Timeline::new(u64::MAX);
    let at = YEAR * 92 + 3 * DAY + 493;
    continuous.seek(at);
    assert!(!continuous.now.failures.is_empty());
    let bytes = serde_json::to_vec(&continuous.now).unwrap();
    assert!(bytes.len() < 8 * 1024 * 1024);
    let mut restored = Timeline::load(serde_json::from_slice(&bytes).unwrap()).unwrap();
    assert_eq!(restored.checkpoints(), 1);
    // The in-memory history and the loaded save take different rewind paths.
    let before = 71 * YEAR + 423;
    continuous.seek(before);
    while !restored.seek_part(before, 13) {}
    assert!(restored.now == continuous.now);
    restored.seek(at);
    assert_eq!(serde_json::to_vec(&restored.now).unwrap(), bytes);
    restored.now.failures[0].rubble[0].p[1] = f32::INFINITY;
    assert!(restored.now.validate(&restored.map).is_err());
}

#[test]
fn outdoor_metal_weathers_even_above_unbroken_soil() {
    let map = District::new(DEFAULT_SEED);
    let mut site = *map.sites.iter().find(|s| s.surface.soil()).unwrap();
    let mut dry = Cell::default();
    let mut wet = Cell {
        wet: 0.91,
        pool: 18.,
        ..dry
    };
    let mut salt = wet;
    for _ in 0..72 {
        site.salt = 0.7;
        weathering(&site, &mut dry, Forcing::default());
        weathering(
            &site,
            &mut wet,
            Forcing {
                rain: 12.,
                ..Default::default()
            },
        );
        site.salt = 1.3;
        weathering(
            &site,
            &mut salt,
            Forcing {
                rain: 12.,
                ..Default::default()
            },
        );
    }
    assert!(0. < dry.metal && dry.metal < wet.metal && wet.metal < salt.metal);
    assert!(salt.valid() && salt.damage == 0.);
}

#[test]
fn version_one_history_migrates_without_refreshing_the_street() {
    let mut initial = Timeline::new(0).now;
    initial.version = 2;
    let mut history = Timeline::load(initial).unwrap();
    history.seek(YEAR + DAY + 64);
    let mut json = serde_json::to_value(&history.now).unwrap();
    for entry in json["cells"].as_array_mut().unwrap() {
        entry.as_object_mut().unwrap().remove("metal");
        entry.as_object_mut().unwrap().remove("snow");
    }
    let no_fabricated_defaults = serde_json::from_value(json.clone()).unwrap();
    assert!(Timeline::load(no_fabricated_defaults).is_err());
    json["version"] = 1.into();
    let mut restored = Timeline::load(serde_json::from_value(json.clone()).unwrap()).unwrap();
    assert!(restored.now == history.now);
    restored.seek(0);
    restored.seek(history.now.seconds);
    assert!(restored.now == history.now);
    json["cells"][42]["wet"] = 0.999.into();
    assert!(Timeline::load(serde_json::from_value(json).unwrap()).is_err());
}

#[test]
fn pre_decay_saves_reconstruct_their_local_exposure_once() {
    for version in [2, 3] {
        let mut origin = Snapshot::fresh(&District::new(DEFAULT_SEED));
        origin.version = version;
        let mut old = Timeline::load(origin).unwrap();
        old.seek(93 * YEAR + DAY + 42);
        let mut archive = serde_json::to_value(&old.now).unwrap();
        for field in ["remains", "ruins"] {
            archive.as_object_mut().unwrap().remove(field);
        }
        let mut reconstructed = Timeline::load(serde_json::from_value(archive).unwrap()).unwrap();
        assert!(reconstructed.now == old.now);
        assert!(old.now.ruins.iter().flatten().any(|r| r.burial_mm > 0.));
        old.seek(95 * YEAR);
        reconstructed.seek(0);
        reconstructed.seek(95 * YEAR);
        assert!(old.now == reconstructed.now);
    }
}

#[test]
fn exposure_history_must_be_complete_and_physically_bounded() {
    let fresh = Snapshot::fresh(&District::new(DEFAULT_SEED));
    let reject = |edit: fn(&mut Snapshot)| {
        let mut bad = fresh.clone();
        edit(&mut bad);
        assert!(Timeline::load(bad).is_err());
    };
    reject(|s| s.remains.clear());
    reject(|s| s.ruins.clear());
    reject(|s| s.remains[0].cover_mm = -1.);
    reject(|s| s.remains[1].breakup = 1.1);
    reject(|s| s.remains[1].loss_mm = f32::NAN);
    reject(|s| s.ruins[0][2].disintegration = 0.2); // Standing bay
    reject(|s| s.ruins[0][1].burial_mm = f32::INFINITY);
}
