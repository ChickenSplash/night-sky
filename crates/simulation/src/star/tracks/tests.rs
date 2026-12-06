use super::*;

fn close(actual: f64, expected: f64, tolerance: f64) -> bool {
    (actual / expected - 1.0).abs() < tolerance
}

#[test]
fn the_embedded_table_loads_and_rejects_corruption() {
    let table = table();
    assert_eq!((table.masses, table.ages), (341, 210));
    let mut corrupt = BYTES.to_vec();
    corrupt[HEADER_BYTES + 100] ^= 1;
    assert!(parse(&corrupt).is_err());
    assert!(parse(&BYTES[..100]).is_err());
}

/// Rows read from the source files at their own grid points.
#[test]
fn the_table_reproduces_its_sources() {
    // Spada et al., 1.00 solar masses at 4.562 Gyr: log L 0.03256, log R 0.006317.
    let sun = point(1.0, 4.56202);
    assert!(
        close(sun.luminosity, 10f64.powf(0.032_560_4), 0.01),
        "{sun:?}"
    );
    assert!(close(sun.radius, 10f64.powf(0.006_317_04), 0.01), "{sun:?}");
    assert!(close(sun.kelvin, SUN_TEMPERATURE_K, 0.02), "{sun:?}");
    assert_eq!(sun.phase, Phase::Main);
    // Spada et al., 0.50 solar masses at 4.57 Gyr: log L -1.42244, log R -0.32322.
    let half = point(0.5, 4.57);
    assert!(
        close(half.luminosity, 10f64.powf(-1.422_44), 0.02),
        "{half:?}"
    );
    assert!(close(half.radius, 10f64.powf(-0.323_221), 0.02), "{half:?}");
    // Sonora Bobcat, 0.05 solar masses at 1 Gyr: log L -4.404, R 0.0932, 1,498 K.
    let brown = point(0.05, 1.0);
    assert!(
        close(brown.luminosity, 10f64.powf(-4.404), 0.03),
        "{brown:?}"
    );
    assert!(close(brown.radius, 0.0932, 0.01), "{brown:?}");
    assert!(close(brown.kelvin, 1498.0, 0.02), "{brown:?}");
    assert_eq!(brown.phase, Phase::Substellar);
    // Sonora Bobcat, 0.01 solar masses at 0.1 Gyr: log L -4.999, R 0.1215.
    let light = point(0.01, 0.1);
    assert!(
        close(light.luminosity, 10f64.powf(-4.999), 0.03),
        "{light:?}"
    );
    assert!(close(light.radius, 0.1215, 0.01), "{light:?}");
}

use crate::star::SUN_TEMPERATURE_K;

#[test]
fn young_stars_contract_onto_the_main_sequence_and_old_ones_leave_it() {
    let young = point(1.0, 0.003);
    assert_eq!(young.phase, Phase::PreMain);
    assert!(young.radius > 1.5);
    let life = life_gyr(1.0);
    assert!((10.0..13.0).contains(&life), "{life}");
    assert_eq!(point(1.0, 0.98 * life).phase, Phase::PostMain);
    // Red dwarfs outlast the table.
    assert!(life_gyr(0.5).is_infinite());
    assert!(life_gyr(0.08).is_infinite());
}

#[test]
fn the_continuation_meets_the_table_at_its_edge_at_every_age() {
    let below = TABLE_MAX_MASS * (1.0 - 1e-9);
    let above = TABLE_MAX_MASS * (1.0 + 1e-9);
    assert!(close(life_gyr(above), life_gyr(below), 1e-6));
    for share in [0.001, 0.1, 0.5, 0.9, 0.99] {
        let age = share * life_gyr(TABLE_MAX_MASS);
        let (a, b) = (point(below, age), point(above, age));
        assert!(
            close(a.luminosity, b.luminosity, 1e-6),
            "{share}: {a:?} {b:?}"
        );
        assert!(close(a.radius, b.radius, 1e-6), "{share}: {a:?} {b:?}");
    }
    assert!(close(zams_luminosity(above), zams_luminosity(below), 1e-6));
    // Heavier stars are brighter and live shorter lives, on both sides.
    let masses = [0.3, 0.6, 0.9, 1.1, 1.25, 2.0, 5.0, 20.0];
    for pair in masses.windows(2) {
        assert!(
            zams_luminosity(pair[1]) > zams_luminosity(pair[0]),
            "{pair:?}"
        );
        assert!(life_gyr(pair[1]) <= life_gyr(pair[0]), "{pair:?}");
    }
}

#[test]
fn the_bridge_between_the_sources_is_monotonic() {
    let masses: Vec<f64> = (0..=20).map(|i| 0.075 + 0.0015 * f64::from(i)).collect();
    for age in [0.5, 5.0, 10.0] {
        let lights: Vec<f64> = masses.iter().map(|&m| point(m, age).luminosity).collect();
        assert!(lights.windows(2).all(|w| w[1] > w[0]), "{age}: {lights:?}");
    }
}
