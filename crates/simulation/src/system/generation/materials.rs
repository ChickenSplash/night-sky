//! Tunable formation priors, not hidden planet-class templates or disc evolution.
use super::*;
use crate::system::composition::{Budget, Inventory, Material};
use crate::units::EARTH_MASS_KG;

/// Gas-to-core mass ratio of a 5 Earth-mass core after 1 Myr in the disc.
pub const GAS_RATIO_REFERENCE: f64 = 0.06;
/// How steeply a heavier core gathers more gas while it still cools slowly.
pub const GAS_RATIO_CORE_EXPONENT: f64 = 1.7;
/// Slow cooling-limited growth with time in the disc.
pub const GAS_RATIO_TIME_EXPONENT: f64 = 0.4;
/// Below this core mass the cooling law overstates the envelope.
pub const LIGHT_CORE_EARTH: f64 = 2.0;
/// An envelope about half the core's mass contracts under its own weight and
/// accretion runs away. The core mass that reaches this is the critical mass.
pub const RUNAWAY_GAS_RATIO: f64 = 0.5;
/// Gas discs last a few million years. One lifetime is drawn per host.
pub const DISC_LIFETIME_MYR: [f64; 2] = [1.0, 10.0];

/// The gas disc's lifetime around one host, shared by all its planets.
pub(super) fn disc_lifetime_myr(host: &str) -> f64 {
    Rng::new(&format!("{host}:disc")).log_range(DISC_LIFETIME_MYR[0], DISC_LIFETIME_MYR[1])
}

/// Gas-to-heavy mass ratio from cooling-limited accretion: more for a heavier
/// core, a longer-lived disc and colder, more distant gas. `scatter` stands for
/// everything unmodelled (opacity, when the core formed), centred on one.
/// At or above `RUNAWAY_GAS_RATIO` the planet runs away to a giant.
pub(crate) fn gas_ratio(heavy_earth: f64, snow_distances: f64, disc_myr: f64, scatter: f64) -> f64 {
    // A light core's pull barely reaches past its own surface, so it holds
    // only a thin layer: a steeper fall below the cooling law's range.
    let light = (heavy_earth / LIGHT_CORE_EARTH).min(1.0).powi(2);
    GAS_RATIO_REFERENCE
        * light
        * (heavy_earth / 5.0).powf(GAS_RATIO_CORE_EXPONENT)
        * disc_myr.powf(GAS_RATIO_TIME_EXPONENT)
        * snow_distances.powf(0.4).clamp(0.3, 3.0)
        * scatter
}

/// Draw heavy material first, then the gas its core could gather from the disc.
/// Compact retries reduce feeding mass, not swap in named planet templates.
pub(super) fn draw(
    rng: &mut Rng,
    distance_au: f64,
    snow_au: f64,
    host_mass: f64,
    disc_myr: f64,
    compact: bool,
) -> Budget {
    let x = distance_au / snow_au;
    let ice = x.powi(4) / (1.0 + x.powi(4));
    let feeding = (1.0 + 2.0 * ice) / (1.0 + (x / 5.0).powi(2));
    let heavy =
        (rng.log_range(0.0022, 12.0) * feeding * if compact { 0.01 } else { 1.0 }).max(0.0022);
    let water = ice * rng.range(0.05, 0.6);
    let metal = rng.range(0.15, 0.7);
    let secondary = rng.log_range(1e-7, 0.003);
    let co2_share = rng.range(0.05, 0.9);
    let nitrogen_share = 1.0 - co2_share;
    let rock = 1.0 - water - secondary;
    let interior = Inventory::new(&[
        (Material::Metal, heavy * rock * metal * EARTH_MASS_KG),
        (
            Material::Silicate,
            heavy * rock * (1.0 - metal) * EARTH_MASS_KG,
        ),
    ])
    .unwrap();
    let condensate = Inventory::new(&[
        (Material::Water, heavy * water * EARTH_MASS_KG),
        (
            Material::CarbonDioxide,
            heavy * secondary * co2_share * 0.98 * EARTH_MASS_KG,
        ),
        (
            Material::Nitrogen,
            heavy * secondary * nitrogen_share * 0.98 * EARTH_MASS_KG,
        ),
        (Material::Methane, heavy * secondary * 0.01 * EARTH_MASS_KG),
        (Material::Argon, heavy * secondary * 0.01 * EARTH_MASS_KG),
    ])
    .unwrap();
    // Below 0.1 Earth masses the envelope structure model is unsupported.
    // Use the protected heavy mass so later secondary escape cannot take a
    // trace-envelope body below that domain. This is a continuous formation
    // prior, not a post-solve mass clamp or suppression of physical escape.
    let protected_heavy = heavy
        * (1.0
            - water * retention::accessible_fraction(Material::Water)
            - secondary * retention::accessible_fraction(Material::Nitrogen));
    let onset = ((protected_heavy - 0.1) / 0.1).clamp(0.0, 1.0);
    let cooling = gas_ratio(heavy, x, disc_myr, rng.log_range(1.0 / 3.0, 3.0));
    // Past the critical mass the disc, not the core, sets the limit: anything
    // from a Neptune caught as the gas left to a giant several times Jupiter.
    // Lighter hosts have lighter discs.
    let runaway =
        (rng.log_range(1.0, 100.0) * host_mass.min(1.0) * disc_myr / 3.0).max(RUNAWAY_GAS_RATIO);
    let gas_ratio = onset
        * if cooling < RUNAWAY_GAS_RATIO {
            cooling
        } else {
            runaway
        };
    let gas_mass = (heavy * gas_ratio).min(3_900.0 - heavy);
    let gas = Inventory::new(&[
        (Material::Hydrogen, gas_mass * 0.75 * EARTH_MASS_KG),
        (Material::Helium, gas_mass * 0.25 * EARTH_MASS_KG),
    ])
    .unwrap();
    let source = interior
        .checked_add(&condensate)
        .unwrap()
        .checked_add(&gas)
        .unwrap();
    let cap = MAX_MASS_RATIO * host_mass / EARTH_MASS_SOLAR * EARTH_MASS_KG;
    let scale = (cap / source.total_mass_kg()).min(1.0);
    let interior = interior.scaled(scale).unwrap();
    let condensate = condensate.scaled(scale).unwrap();
    let gas = gas.scaled(scale).unwrap();
    // Sum in the same order as Budget, preserving exact source/allocation agreement.
    let source = interior
        .checked_add(&condensate)
        .unwrap()
        .checked_add(&gas)
        .unwrap();
    Budget::new(source, interior, condensate, gas).expect("bounded formation allocations")
}

/// Ordered display rules only, never inputs to any physical prescription.
pub(super) fn classify(physical: &space_shared::PlanetPhysical) -> Class {
    use crate::system::structure::parameters::classification;
    let fraction = physical.h_he_mass_fraction;
    let share = |material: Material| {
        physical
            .materials
            .iter()
            .find(|m| m.material == material.id())
            .map_or(0.0, |m| m.retained_kg / physical.retained_mass_kg)
    };
    if fraction >= classification::H_HE_DOMINATED_MASS_FRACTION {
        Class::GasGiant
    } else if fraction >= classification::ENVELOPE_WORLD_MASS_FRACTION {
        Class::EnvelopeWorld
    } else if fraction >= classification::SIGNIFICANT_H_HE_MASS_FRACTION
        || (physical.radius_reference == space_shared::RadiusReference::OneBar
            && fraction * physical.retained_mass_kg.powi(2) * crate::units::GRAVITATIONAL_CONSTANT
                >= 4.0
                    * std::f64::consts::PI
                    * crate::system::atmosphere::ONE_BAR_PA
                    * physical.condensed_radius_m.powi(4))
    {
        // H/He that alone holds a one-bar level above the ground is an
        // envelope, however little of the mass it is: never labelled as bare
        // rock or water. A thick secondary atmosphere keeps its bulk class.
        Class::SubNeptune
    } else if share(Material::Water) >= classification::WATER_RICH_MASS_FRACTION {
        Class::WaterRich
    } else if share(Material::Metal) >= classification::METAL_RICH_MASS_FRACTION {
        Class::MetalRich
    } else {
        Class::Rocky
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::composition::Reservoir;

    #[test]
    fn ordered_descriptions_do_not_assert_phase_or_dynamical_clearing() {
        let mass = 100.0 * EARTH_MASS_KG;
        let sample = |water: f64, metal: f64, light: f64| {
            let interior = Inventory::new(&[
                (Material::Metal, mass * metal),
                (Material::Silicate, mass * (1.0 - metal - water - light)),
            ])
            .unwrap();
            let condensed = Inventory::new(&[(Material::Water, mass * water)]).unwrap();
            let gas = Inventory::new(&[
                (Material::Hydrogen, mass * light * 0.75),
                (Material::Helium, mass * light * 0.25),
            ])
            .unwrap();
            let source = interior
                .checked_add(&condensed)
                .unwrap()
                .checked_add(&gas)
                .unwrap();
            let b = Budget::new(source, interior, condensed, gas).unwrap();
            let s = crate::system::physical::fallback(&structure::fallback::initial(
                &b,
                &crate::system::forcing::Forcing::new(1361.0, 1361.0, 0.3, 4.5)
                    .unwrap()
                    .environment(),
            ));
            (b, s)
        };
        for (water, metal, light, expected) in [
            (0.0, 0.3, 0.0, Class::Rocky),
            (0.0, 0.5, 0.0, Class::MetalRich),
            (0.25, 0.5, 0.0, Class::WaterRich),
            (0.25, 0.5, 0.01, Class::SubNeptune),
            (0.25, 0.3, 0.2, Class::EnvelopeWorld),
            (0.0, 0.1, 0.6, Class::GasGiant),
        ] {
            let (_, s) = sample(water, metal, light);
            assert_eq!(classify(&s.physical), expected);
        }
        // H/He that alone holds one bar is an envelope below the mass-fraction
        // threshold too; without a one-bar level the bulk class stands.
        let (_, trace) = sample(0.0, 0.3, 1e-5);
        assert_eq!(classify(&trace.physical), Class::SubNeptune);
        let mut ground = trace.physical.clone();
        ground.radius_reference = space_shared::RadiusReference::SolidSurface;
        assert_eq!(classify(&ground), Class::Rocky);
        // Both sides of label boundaries keep the continuous physical solution.
        for (water, metal, light) in [
            (0.25, 0.3, 0.0),
            (0.0, 0.5, 0.0),
            (0.0, 0.3, 0.1),
            (0.0, 0.3, 0.5),
        ] {
            let (_, sa) = sample(
                water * (1.0 - 1e-8),
                metal * (1.0 - 1e-8),
                light * (1.0 - 1e-8),
            );
            let (_, sb) = sample(
                water * (1.0 + 1e-8),
                metal * (1.0 + 1e-8),
                light * (1.0 + 1e-8),
            );
            assert_ne!(classify(&sa.physical), classify(&sb.physical));
            assert!(
                (sa.physical.reference_radius_m / sb.physical.reference_radius_m - 1.0).abs()
                    < 1e-6
            );
        }
    }

    #[test]
    fn continuous_feeding_and_host_mass_priors_not_class_lottery() {
        for seed in 0..100 {
            let sample = |x, mass, compact| {
                draw(
                    &mut Rng::new(&format!("formation:{seed}")),
                    x,
                    1.0,
                    mass,
                    3.0,
                    compact,
                )
            };
            let warm = sample(0.1, 1.0, false);
            let cold = sample(2.0, 1.0, false);
            assert!(
                cold.source().mass_kg(Material::Water) > warm.source().mass_kg(Material::Water)
            );
            let compact = sample(2.0, 1.0, true);
            assert!(compact.source().total_mass_kg() <= cold.source().total_mass_kg());
            let light = sample(2.0, 0.08, false);
            assert!(
                light.reservoir(Reservoir::Gas).total_mass_kg()
                    <= cold.reservoir(Reservoir::Gas).total_mass_kg()
            );
            let left = sample(1.0 - 1e-8, 1.0, false);
            let right = sample(1.0 + 1e-8, 1.0, false);
            assert!(
                (left.source().total_mass_kg() / right.source().total_mass_kg() - 1.0).abs() < 1e-6
            );
        }
    }

    /// The core mass whose cooling-limited envelope reaches the runaway ratio.
    fn critical_mass(snow_distances: f64, disc_myr: f64) -> f64 {
        let (mut low, mut high) = (0.1, 1000.0_f64);
        for _ in 0..60 {
            let mid = (low * high).sqrt();
            if gas_ratio(mid, snow_distances, disc_myr, 1.0) < RUNAWAY_GAS_RATIO {
                low = mid;
            } else {
                high = mid;
            }
        }
        low
    }

    #[test]
    fn critical_core_mass_falls_with_distance_and_disc_lifetime() {
        // Around ten Earth masses near the snow line, as core accretion expects.
        assert!((8.0..16.0).contains(&critical_mass(1.0, 3.0)));
        assert!(critical_mass(0.05, 3.0) > 1.5 * critical_mass(1.0, 3.0));
        assert!(critical_mass(10.0, 3.0) < 0.7 * critical_mass(1.0, 3.0));
        assert!(critical_mass(1.0, 10.0) < critical_mass(1.0, 1.0));
        // A close-in super-Earth gathers a few percent, not a giant's share.
        assert!((0.01..0.1).contains(&gas_ratio(5.0, 0.05, 3.0, 1.0)));
    }

    #[test]
    fn cores_under_the_critical_mass_keep_modest_envelopes_and_heavier_ones_run_away() {
        let (mut modest, mut giants) = (0, 0);
        for seed in 0..2000 {
            let budget = draw(
                &mut Rng::new(&format!("accretion:{seed}")),
                1.5,
                1.0,
                1.0,
                3.0,
                false,
            );
            let gas = budget.reservoir(Reservoir::Gas).total_mass_kg();
            let heavy = budget.source().total_mass_kg() - gas;
            if gas == 0.0 {
                continue;
            }
            // Nothing lands between a contracting envelope and a runaway.
            if gas / heavy < RUNAWAY_GAS_RATIO * (1.0 - 1e-12) {
                modest += 1;
                assert!(heavy / EARTH_MASS_KG < critical_mass(1.5, 3.0) * 3.0_f64.powf(1.0 / 1.7));
            } else {
                giants += 1;
                assert!(heavy / EARTH_MASS_KG > critical_mass(1.5, 3.0) / 3.0_f64.powf(1.0 / 1.7));
            }
        }
        assert!(modest > 3 * giants && giants > 20, "{modest} {giants}");
    }
}
