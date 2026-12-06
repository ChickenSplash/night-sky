use super::*;

fn empty_arrival(id: &str) -> Arrival {
    Arrival::new(
        Field::new(
            StarSystem {
                id: id.into(),
                name: id.into(),
                position_ly: [0.0; 3],
                planets: Vec::new(),
                stars: Vec::new(),
                barycentres: Vec::new(),
                page_stars: Vec::new(),
            },
            0,
        ),
        [0.0; 3],
    )
}

fn put_region(cache: &mut Cache, i: i64) {
    cache.accept(
        &Wait::Region(Region([i, 0, 0])),
        Reply::Region {
            candidates: Vec::new(),
        },
        &Galaxy::default(),
    );
}

#[test]
fn active_fleets_can_exceed_cache_targets_without_reload_churn() {
    let mut cache = Cache::default();
    let regions = REGIONS + 5;
    let arrivals = ARRIVALS + 5;
    for i in 0..regions {
        put_region(&mut cache, i as i64);
    }
    for i in 0..arrivals {
        cache.insert_arrival(i.to_string(), empty_arrival(&i.to_string()));
    }
    for round in 1..10 {
        cache.round(round);
        for i in 0..regions {
            assert!(cache.region(Region([i as i64, 0, 0])).is_some());
        }
        for i in 0..arrivals {
            assert!(cache.arrival(&i.to_string()).is_some());
        }
        assert_eq!(cache.counts(), (regions, arrivals));
    }
    // Once the fleet no longer uses them, even without new inserts, shrink.
    cache.round(10);
    cache.round(11);
    assert_eq!(cache.counts(), (REGIONS, ARRIVALS));
}

#[test]
fn idle_cache_is_bounded_and_reads_protect_recent_entries() {
    let mut cache = Cache::default();
    for i in 0..200 {
        cache.round(i);
        put_region(&mut cache, i);
        cache.insert_arrival(i.to_string(), empty_arrival(&i.to_string()));
        assert!(cache.counts().0 <= REGIONS);
        assert!(cache.counts().1 <= ARRIVALS);
    }
    // Touch the oldest remaining region, then add another two rounds later.
    assert!(cache.region(Region([192, 0, 0])).is_some());
    cache.round(201);
    put_region(&mut cache, 201);
    assert!(cache.region(Region([192, 0, 0])).is_some());
    assert!(cache.region(Region([193, 0, 0])).is_none());
}

#[test]
fn stars_are_located_from_seeds() {
    let mut library = Library::new(Galaxy::default());
    // A cell star is found from seeds, as regions list it.
    let star = crate::fixtures::single().id;
    library.supply(&Wait::Star(star.clone()));
    let located = library.locate(&star).unwrap().unwrap().clone();
    let region = Region::of(located.position_pc);
    library.supply(&Wait::Region(region));
    assert!(library.region(region).unwrap().contains(&located));
    // An ID no cell holds names no system.
    library.supply(&Wait::Star("nowhere".into()));
    assert_eq!(library.locate("nowhere"), Some(None));
}
