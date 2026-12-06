use super::*;
use crate::star::SUN_TEMPERATURE_K;

fn close(actual: f64, expected: f64, tolerance: f64) -> bool {
    (actual / expected - 1.0).abs() < tolerance
}

fn star(mass: f64, feh: f64, age: f64) -> Point {
    match state(mass, feh, age) {
        State::Star(point) => point,
        other => panic!("{mass} {feh} {age}: {other:?}"),
    }
}

#[test]
fn the_embedded_table_loads_and_rejects_corruption() {
    let table = table();
    assert_eq!(table.mist.log_masses.len(), 196);
    assert_eq!(table.mist.fehs.len(), 7);
    let mut corrupt = BYTES.to_vec();
    corrupt[1000] ^= 1;
    assert!(parse(&corrupt).is_err());
    assert!(parse(&BYTES[..100]).is_err());
}

/// MIST's own 1 solar mass track at [Fe/H] 0 (rotating, v/vcrit 0.4), read
/// from the source at 4.5818 Gyr: L 1.1080, R 1.0251, 5,849 K.
#[test]
fn the_table_reproduces_its_source_near_the_sun() {
    let sun = star(1.0, 0.0, 4.581_815);
    assert_eq!(sun.phase, Phase::Main);
    assert!(close(sun.luminosity, 1.108_02, 0.005), "{sun:?}");
    assert!(close(sun.radius, 1.025_11, 0.005), "{sun:?}");
    assert!(close(sun.kelvin, 5_848.5, 0.002), "{sun:?}");
    assert!(close(sun.kelvin, SUN_TEMPERATURE_K, 0.02), "{sun:?}");
    let life = life_gyr(1.0, 0.0);
    assert!((10.0..13.0).contains(&life), "{life}");
}

#[test]
fn stars_live_their_whole_lives_on_the_tracks() {
    let life = life_gyr(2.0, 0.0);
    // Young, on the main sequence, a giant, burning helium, then a white dwarf.
    assert_eq!(star(2.0, 0.0, 0.0005).phase, Phase::PreMain);
    assert_eq!(star(2.0, 0.0, 0.5).phase, Phase::Main);
    let phases: Vec<Phase> = (1..400)
        .map(|i| life * (0.8 + 0.2 * f64::from(i) / 400.0))
        .filter_map(|age| match state(2.0, 0.0, age) {
            State::Star(p) => Some(p.phase),
            _ => None,
        })
        .collect();
    for phase in [Phase::GiantBranch, Phase::HeliumBurning, Phase::Asymptotic] {
        assert!(phases.contains(&phase), "{phase:?}: {phases:?}");
    }
    let State::WhiteDwarf { cooling_gyr, point } = state(2.0, 0.0, life + 1.0) else {
        panic!("a white dwarf");
    };
    assert!((cooling_gyr - 1.0).abs() < 1e-9);
    assert!((0.55..0.7).contains(&point.mass), "{point:?}");
    assert!(point.radius < 0.02 && point.kelvin > 5_000.0, "{point:?}");
    assert!(close(white_dwarf_mass(2.0, 0.0), point.mass, 1e-6));
    // Giants swell, and swallow what was inside them.
    assert!(widest_radius(2.0, 0.0, life) > 50.0);
    // Heavy stars collapse.
    assert_eq!(end(20.0, 0.0), End::Collapse);
    assert_eq!(state(20.0, 0.0, 0.1), State::Remnant);
    // Red dwarfs outlive the table.
    assert!(life_gyr(0.3, 0.0).is_infinite());
    assert_eq!(end(0.3, 0.0), End::Time);
}

#[test]
fn metal_poor_stars_are_hotter_and_brighter_and_die_sooner() {
    let (poor, rich) = (star(1.0, -1.0, 4.0), star(1.0, 0.5, 4.0));
    assert!(poor.kelvin > rich.kelvin + 300.0, "{poor:?} {rich:?}");
    assert!(poor.luminosity > rich.luminosity);
    assert!(life_gyr(1.0, -1.0) < life_gyr(1.0, 0.5));
    assert!(zams_luminosity(1.0, -1.0) > zams_luminosity(1.0, 0.5));
}

#[test]
fn substellar_stars_come_from_bobcat_and_bridge_to_mist() {
    // Sonora Bobcat, 0.05 solar masses at 1 Gyr: log L -4.404, R 0.0932, 1,498 K.
    let brown = star(0.05, 0.0, 1.0);
    assert_eq!(brown.phase, Phase::Substellar);
    assert!(
        close(brown.luminosity, 10f64.powf(-4.404), 0.03),
        "{brown:?}"
    );
    assert!(close(brown.radius, 0.0932, 0.01), "{brown:?}");
    assert!(close(brown.kelvin, 1498.0, 0.02), "{brown:?}");
    let masses: Vec<f64> = (0..=20).map(|i| 0.075 + 0.0015 * f64::from(i)).collect();
    for age in [0.5, 5.0, 10.0] {
        let lights: Vec<f64> = masses
            .iter()
            .map(|&m| star(m, 0.0, age).luminosity)
            .collect();
        assert!(lights.windows(2).all(|w| w[1] > w[0]), "{age}: {lights:?}");
    }
}

#[test]
fn heavier_stars_are_brighter_on_the_main_sequence_and_live_shorter() {
    let masses = [0.15, 0.3, 0.6, 0.9, 1.1, 1.5, 2.0, 5.0, 20.0, 80.0];
    for pair in masses.windows(2) {
        assert!(
            zams_luminosity(pair[1], 0.0) > zams_luminosity(pair[0], 0.0),
            "{pair:?}"
        );
        assert!(life_gyr(pair[1], 0.0) <= life_gyr(pair[0], 0.0), "{pair:?}");
    }
}
