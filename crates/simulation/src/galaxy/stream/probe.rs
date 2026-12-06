//! What star generation costs, measured headlessly on the loader itself, for
//! before-and-after comparisons of generation changes. Run with
//! `cargo test -p space-simulation --release stream_probe -- --ignored --nocapture`.
//!
//! - `PROBE_THREADS` sets the loader's threads for the multi-threaded loads
//!   (default 8). The shared background budget still caps them at three
//!   quarters of the threads the process may use.
//! - `PROBE_CORE=0` skips the core load, which takes minutes.
//! - `PROBE_SYSTEMS` sets how many home systems are built in full (default 2,000).
//!
//! The core load is the headless twin of the debug window's core load test:
//! 1 pc from the black hole, an empty `Sky`, every cell to magnitude 6.5.
//! Star counts are deterministic, so a changed count means generation changed.

use super::*;
use crate::galaxy::GalaxyModel;
use crate::galaxy::cells::cell_star_id;
use crate::galaxy::population::tiered_bodies;

const MAGNITUDE: f64 = 6.5;

fn env(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

/// Loads every wanted cell round `camera`: cells, stars and seconds.
fn load(camera: [f64; 3], threads: usize) -> (usize, u64, f64) {
    let start = Instant::now();
    let mut loader = Loader::new(Sky::default(), MAGNITUDE).with_threads(threads);
    loader.aim(camera);
    let (mut cells, mut stars) = (0, 0);
    while loader.pending() > 0 {
        for event in loader.step(&mut || true) {
            if let Event::Loaded(cell) = event {
                cells += 1;
                stars += cell.stars.len() as u64;
            }
        }
    }
    (cells, stars, start.elapsed().as_secs_f64())
}

fn row(case: &str, threads: usize, (cells, stars, seconds): (usize, u64, f64)) {
    println!(
        "| {case} | {threads} | {cells} | {stars} | {seconds:.2} | {:.2} | {:.0} |",
        stars as f64 / seconds / 1e6,
        seconds * 1e9 * threads as f64 / stars as f64,
    );
}

#[test]
#[ignore = "measurement, minutes in release"]
fn stream_probe() {
    let threads = env("PROBE_THREADS", 8) as usize;
    let model = GalaxyModel::milky_way();
    let home = model.home_pc;

    let start = Instant::now();
    let mut sky = Sky::new(model);
    let sky_s = start.elapsed().as_secs_f64();

    // Pure per-star cost: warm every need first, then time `try_point` alone.
    let cells = wanted(home, MAGNITUDE);
    let mut work = Vec::new();
    for &cell in &cells {
        while let Some((c, component)) = sky.counts_need(cell) {
            sky.integrate(c, component);
        }
        let counts = sky.counts(cell);
        for component in Component::ALL {
            for index in 0..counts[component.index()][cell.level()] {
                while let Err(need) = sky.try_point(cell, component, index) {
                    sky.supply(need);
                }
                work.push((cell, component, index));
            }
        }
    }
    let start = Instant::now();
    let mut check = 0.0f64;
    for &(cell, component, index) in &work {
        let point = sky.try_point(cell, component, index).expect("warmed");
        check += f64::from(point.luminosity_solar);
    }
    let point_ns = start.elapsed().as_secs_f64() * 1e9 / work.len() as f64;
    std::hint::black_box(check);

    // Full systems: stars, pairs and planets of the first home stars.
    let systems = env("PROBE_SYSTEMS", 2_000) as usize;
    let ids: Vec<(String, Component, usize)> = work
        .iter()
        .take(systems)
        .map(|&(cell, component, index)| {
            (
                cell_star_id(cell, component, index),
                component,
                cell.level(),
            )
        })
        .collect();
    let start = Instant::now();
    let mut planets = 0;
    for (id, component, tier) in &ids {
        planets += tiered_bodies(id, *component, *tier).planets.len();
    }
    let system_us = start.elapsed().as_secs_f64() * 1e6 / ids.len() as f64;

    // Census of home primaries, by kind, sampled evenly across every tier.
    let census_n = env("PROBE_CENSUS", 20_000) as usize;
    let mut kinds = std::collections::BTreeMap::<&str, usize>::new();
    let mut census_planets = 0;
    let mut counted = 0;
    let stride = (work.len() / census_n.max(1)).max(1);
    for &(cell, component, index) in work.iter().step_by(stride).take(census_n) {
        let bodies = tiered_bodies(
            &cell_star_id(cell, component, index),
            component,
            cell.level(),
        );
        let kind = bodies.stars[0].kind.as_str();
        let class = if kind == "White dwarf" {
            "white dwarf"
        } else if kind.contains("supergiant") {
            "supergiant"
        } else if kind.contains("giant") && !kind.contains("subgiant") {
            "giant"
        } else if kind.contains("red dwarf") || kind == "Red dwarf" {
            "red dwarf"
        } else {
            "other on track"
        };
        *kinds.entry(class).or_default() += 1;
        census_planets += bodies.planets.len();
        counted += 1;
    }

    println!("Sky::new: {:.3} s", sky_s);
    println!(
        "try_point, warm, one thread: {point_ns:.0} ns per star over {} home stars",
        work.len()
    );
    println!(
        "full system (stars, pairs, planets): {system_us:.1} µs each over {} systems, {planets} planets",
        ids.len()
    );
    println!("census of {counted} home primaries: {census_planets} planets");
    for (class, n) in &kinds {
        println!(
            "  {class}: {n} ({:.2}%)",
            100.0 * *n as f64 / counted as f64
        );
    }
    println!();
    println!("| load | threads | cells | stars | time s | M stars/s | thread-ns per star |");
    println!("|---|---|---|---|---|---|---|");
    row("home", 1, load(home, 1));
    row("home", threads, load(home, threads));
    if env("PROBE_CORE", 1) != 0 {
        row("core, 1 pc", threads, load([1.0, 0.0, 0.0], threads));
    }
    let (draws, rejected) = crate::galaxy::population::rejections();
    println!();
    println!(
        "tier rejections: {:.2}% ({rejected} of {} points drawn for stars on their track)",
        100.0 * rejected as f64 / (draws + rejected).max(1) as f64,
        draws + rejected
    );
}
