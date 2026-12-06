//! Bounded final-orbit survival on fast fallback facts and immutable forcing,
//! then the one synchronous surface decision (`structure::fallback::decide`).
use super::*;
use crate::system::{
    composition::{Budget, Inventory, Material, Reservoir},
    forcing::Forcing,
    structure::{self, fallback::Fallback},
};
use crate::units::{ATOMIC_MASS_KG, BOLTZMANN_J_K, EARTH_MASS_KG, GRAVITATIONAL_CONSTANT};
use space_shared::PlanetEnvironment;

/// Log-spaced steps from disc dispersal to the system's age.
pub const STEPS: u8 = 24;
/// Before this age the gas disc shields the planet and nothing is lost.
pub const DISC_DISPERSAL_GYR: f64 = 0.003;
/// Share of absorbed XUV energy that lifts gas out of the gravity well.
pub const XUV_EFFICIENCY: f64 = 0.1;
/// A bare body whose hydrogen binding energy per molecule is under this many
/// kT at its equilibrium temperature holds no envelope once the disc is gone.
pub const BOIL_OFF_FLOOR: f64 = 20.0;
/// Bisection steps for a partial boil-off: the kept share to one part in 1e6.
pub const BOIL_OFF_STEPS: u8 = 20;
/// Tunable exposure/outgassing priors, not measured partition coefficients.
pub const ACCESSIBLE_WATER_FRACTION: f64 = 1e-5;
pub const ACCESSIBLE_SECONDARY_FRACTION: f64 = 0.1;
/// Water destroyed per kilogram of hydrogen lost: the oxygen stays behind.
pub const WATER_PER_HYDROGEN: f64 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetentionSolve {
    NoEnvelope,
    /// The bare body is too weakly bound to hold any H/He.
    BoiledOff,
    /// Steps taken; fewer than `STEPS` when the envelope ran out first.
    Integrated {
        steps: u8,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RetentionError {
    InvalidInventory(&'static str),
}

impl std::fmt::Display for RetentionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInventory(name) => write!(f, "invalid retention {name}"),
        }
    }
}

impl std::error::Error for RetentionError {}

/// H/He loss in two parts. Boil-off: a bare body under the binding floor
/// keeps nothing, and a puffy envelope is trimmed until it meets the floor at
/// disc dispersal. Then energy-limited XUV loss is stepped from disc
/// dispersal to the system's age, each step using the planet's own mass and
/// radius at that age, so a thinning envelope can run away to a bare core.
/// Trial structure is explicitly prescribed fallback, never a layered solve.
pub(super) fn reconcile(
    formation: &Budget,
    forcing: &Forcing,
) -> Result<(Budget, Fallback, RetentionSolve), RetentionError> {
    let (budget, physical, solve) = reconcile_in(formation, forcing, STEPS)?;
    let envelope =
        budget.retained().mass_kg(Material::Hydrogen) + budget.retained().mass_kg(Material::Helium);
    if envelope > 0.0 {
        return Ok((budget, physical, solve));
    }
    let lost_kg = photolysed_water_kg(&physical, forcing).min(
        budget
            .reservoir(Reservoir::CondensedVolatiles)
            .mass_kg(Material::Water),
    );
    if lost_kg <= 0.0 {
        return Ok((budget, physical, solve));
    }
    let condensed = budget.reservoir(Reservoir::CondensedVolatiles);
    let condensed = Inventory::new(&Material::ALL.map(|m| {
        let mass = condensed.mass_kg(m);
        (
            m,
            if m == Material::Water {
                mass - lost_kg
            } else {
                mass
            },
        )
    }))
    .map_err(|_| RetentionError::InvalidInventory("dried volatiles"))?;
    let budget = Budget::new(
        *budget.source(),
        *budget.reservoir(Reservoir::Interior),
        condensed,
        *budget.reservoir(Reservoir::Gas),
    )
    .map_err(|_| RetentionError::InvalidInventory("dried budget"))?;
    let physical = structure::fallback::initial(&budget, &forcing.environment());
    Ok((budget, physical, solve))
}

/// Water a bare planet in a runaway greenhouse has lost over its life.
/// When the surface decision leaves no ocean, ice or frost, all its water is
/// steam, lifted high where XUV splits it and the hydrogen escapes
/// energy-limited, as Venus dried out. The oxygen is assumed to oxidise the
/// crust; budgets permit no reactions, so it is not tracked. An H/He
/// envelope shields the water, so this applies once it has gone. The planet
/// is taken as steam for its whole life, which a host brightening on the
/// main sequence overstates for planets near the inner edge.
pub(crate) fn photolysed_water_kg(physical: &Fallback, forcing: &Forcing) -> f64 {
    if physical.retained.mass_kg(Material::Water) <= 0.0
        || !structure::fallback::decide::decide(physical, &forcing.environment())
            .is_ok_and(|decided| decided.fallback.surface() == "rock")
    {
        return 0.0;
    }
    WATER_PER_HYDROGEN
        * XUV_EFFICIENCY
        * std::f64::consts::PI
        * physical.radius_m.powi(3)
        * forcing.xuv_fluence_j_m2(DISC_DISPERSAL_GYR.min(forcing.age_gyr), forcing.age_gyr)
        / (GRAVITATIONAL_CONSTANT * physical.mass_kg())
}

fn reconcile_in(
    formation: &Budget,
    forcing: &Forcing,
    steps: u8,
) -> Result<(Budget, Fallback, RetentionSolve), RetentionError> {
    let formation = secondary_budget(formation, forcing)?;
    // Always solve against the immutable source, not the previously retained
    // envelope. Re-evaluation must not apply the loss history a second time.
    let gas = Inventory::new(&[
        (
            Material::Hydrogen,
            formation.source().mass_kg(Material::Hydrogen),
        ),
        (
            Material::Helium,
            formation.source().mass_kg(Material::Helium),
        ),
    ])
    .map_err(|_| RetentionError::InvalidInventory("source gas"))?;
    if gas.total_mass_kg() == 0.0 {
        return Ok((
            formation,
            structure::fallback::initial(&formation, &forcing.environment()),
            RetentionSolve::NoEnvelope,
        ));
    }
    let at = |survival: f64, age_gyr: f64| -> Result<(Budget, Fallback), RetentionError> {
        let gas = gas
            .scaled(survival)
            .map_err(|_| RetentionError::InvalidInventory("retained gas"))?;
        let budget = Budget::new(
            *formation.source(),
            *formation.reservoir(Reservoir::Interior),
            *formation.reservoir(Reservoir::CondensedVolatiles),
            gas,
        )
        .map_err(|_| RetentionError::InvalidInventory("retained budget"))?;
        let environment = PlanetEnvironment {
            age_gyr,
            ..forcing.environment()
        };
        let physical = structure::fallback::initial(&budget, &environment);
        Ok((budget, physical))
    };
    let age = forcing.age_gyr;
    let (bare_budget, bare) = at(0.0, age)?;
    if binding(&bare, forcing) < BOIL_OFF_FLOOR {
        return Ok((bare_budget, bare, RetentionSolve::BoiledOff));
    }
    let start = DISC_DISPERSAL_GYR.min(age);
    let edge = |step: u8| start * (age / start).powf(f64::from(step) / f64::from(steps));
    // An envelope too puffy for the floor sheds gas until it is bound. The
    // bare body is bound and the full envelope is not, so bisection brackets
    // a crossing without needing a monotone radius law.
    let mut survival = 1.0;
    if binding(&at(1.0, start)?.1, forcing) < BOIL_OFF_FLOOR {
        let mut bound = 0.0;
        for _ in 0..BOIL_OFF_STEPS {
            let trial = (bound + survival) * 0.5;
            if binding(&at(trial, start)?.1, forcing) < BOIL_OFF_FLOOR {
                survival = trial;
            } else {
                bound = trial;
            }
        }
        survival = bound;
    }
    for step in 0..steps {
        if age <= start {
            break;
        }
        let (from, to) = (edge(step), edge(step + 1));
        let (_, physical) = at(survival, (from * to).sqrt())?;
        // Energy-limited: absorbed XUV energy over the depth of the well.
        let lost_kg = XUV_EFFICIENCY
            * std::f64::consts::PI
            * physical.radius_m.powi(3)
            * forcing.xuv_fluence_j_m2(from, to)
            / (GRAVITATIONAL_CONSTANT * physical.mass_kg());
        survival -= lost_kg / gas.total_mass_kg();
        if survival <= 0.0 {
            return Ok((
                bare_budget,
                bare,
                RetentionSolve::Integrated { steps: step + 1 },
            ));
        }
    }
    let (budget, physical) = at(survival, age)?;
    Ok((budget, physical, RetentionSolve::Integrated { steps }))
}

/// Accessible volatile supply is a population prescription, not solved outgassing.
/// Protected material remains condensed; only accessible material can escape.
pub(crate) fn accessible_fraction(material: Material) -> f64 {
    match material {
        Material::Water => ACCESSIBLE_WATER_FRACTION,
        Material::Metal | Material::Silicate | Material::Hydrogen | Material::Helium => 0.0,
        _ => ACCESSIBLE_SECONDARY_FRACTION,
    }
}

fn secondary_budget(previous: &Budget, forcing: &Forcing) -> Result<Budget, RetentionError> {
    let source = previous.source();
    let interior = Inventory::new(&Material::ALL.map(|m| {
        (
            m,
            if m.properties().gas.is_none() {
                source.mass_kg(m)
            } else {
                0.0
            },
        )
    }))
    .map_err(|_| RetentionError::InvalidInventory("source interior"))?;
    let condensed = Inventory::new(&Material::ALL.map(|m| {
        (
            m,
            if accessible_fraction(m) > 0.0 {
                source.mass_kg(m)
            } else {
                0.0
            },
        )
    }))
    .map_err(|_| RetentionError::InvalidInventory("source volatiles"))?;
    let gas = Inventory::new(&[
        (Material::Hydrogen, source.mass_kg(Material::Hydrogen)),
        (Material::Helium, source.mass_kg(Material::Helium)),
    ])
    .map_err(|_| RetentionError::InvalidInventory("source envelope"))?;
    let initial = Budget::new(*source, interior, condensed, gas)
        .map_err(|_| RetentionError::InvalidInventory("source budget"))?;
    // Fixed pre-loss structure at the final irradiation/age. This deliberately
    // avoids claiming a coupled multi-species evolution/escape solution.
    let physical = structure::fallback::initial(&initial, &forcing.environment());
    let escape = (2.0 * GRAVITATIONAL_CONSTANT * physical.mass_kg() / physical.radius_m).sqrt();
    let survival = secondary_retention(escape, forcing.loss_flux_w_m2);
    let condensed = Inventory::new(&Material::ALL.map(|m| {
        (
            m,
            condensed.mass_kg(m) * (1.0 - accessible_fraction(m) * (1.0 - survival)),
        )
    }))
    .map_err(|_| RetentionError::InvalidInventory("retained volatiles"))?;
    Budget::new(*source, interior, condensed, gas)
        .map_err(|_| RetentionError::InvalidInventory("secondary escape budget"))
}

/// Molecular hydrogen's gravitational binding at the surface, in units of kT
/// at the equilibrium temperature (the restricted Jeans parameter).
fn binding(physical: &Fallback, forcing: &Forcing) -> f64 {
    let temperature = forcing.environment().equilibrium_temperature_k.max(20.0);
    GRAVITATIONAL_CONSTANT * physical.mass_kg() / physical.radius_m
        * super::super::atmosphere::Gas::Hydrogen.molecular_mass_u()
        * ATOMIC_MASS_KG
        / (BOLTZMANN_J_K * temperature)
}

/// Empirical shoreline-inspired trend, not a universal survival boundary.
/// At Earth's escape speed, the nominal transition is ten present solar fluxes.
pub(crate) fn secondary_retention(escape_m_s: f64, loss_flux: f64) -> f64 {
    let threshold = 10.0 * (escape_m_s / 11_200.0).powi(4);
    1.0 / (1.0 + (loss_flux / 1361.0 / threshold).powf(1.5))
}

/// Called once after the complete hierarchy and final orbits exist. The caller
/// caches stellar phase samples. Mass, radius, inertia, reservoirs, atmosphere
/// and spin all come from one partitioned result and are installed together.
pub(crate) fn finalise(
    body: &mut Body,
    id: &str,
    host_mass: f64,
    forcing: &Forcing,
) -> PlanetEnvironment {
    let (budget, fallback, solve) = reconcile(&body.budget, forcing)
        .expect("generated inventory must have supported convergent retained structure");
    let prepared = crate::system::physical::initial_with_atmosphere(
        &fallback,
        &forcing.environment(),
        forcing.revision(id, &budget),
    )
    .unwrap_or_else(|error| panic!("{id}: retained fallback: {error}"));
    let environment = prepared.live_environment();
    let facts = &prepared.result.record.physical;
    body.mass_earth = facts.retained_mass_kg / EARTH_MASS_KG;
    body.radius_km = facts.reference_radius_m / 1000.0;
    body.class = materials::classify(facts);
    body.budget = prepared.budget;
    body.initial_result = prepared.result;
    body.retention_solve = solve;
    body.decision = prepared.decision;
    body.blowoff = prepared.blowoff;
    let surface_bar = environment
        .atmosphere
        .as_ref()
        .filter(|air| air.reference_level == space_shared::AtmosphereReference::Surface)
        .map_or(0.0, |air| air.pressure_pa / 1e5);
    body.spin = planet_spin(
        &mut Rng::new(&format!("{id}:spin:v3")),
        body,
        host_mass,
        forcing.age_gyr,
        surface_bar,
    );
    environment
}

#[cfg(test)]
mod tests {
    use super::*;

    fn formation() -> Budget {
        let interior = Inventory::new(&[(Material::Silicate, 5.0 * EARTH_MASS_KG)]).unwrap();
        let gas = Inventory::new(&[
            (Material::Hydrogen, 0.75 * EARTH_MASS_KG),
            (Material::Helium, 0.25 * EARTH_MASS_KG),
        ])
        .unwrap();
        Budget::new(
            interior.checked_add(&gas).unwrap(),
            interior,
            Inventory::default(),
            gas,
        )
        .unwrap()
    }

    fn sunlike(flux: f64, age_gyr: f64) -> Forcing {
        Forcing::new(flux, flux, 0.3, age_gyr)
            .unwrap()
            .with_xuv(flux * 3.16e-4, 0.1)
            .unwrap()
    }

    fn survival(budget: &Budget) -> f64 {
        let light = |i: &Inventory| i.mass_kg(Material::Hydrogen) + i.mass_kg(Material::Helium);
        light(budget.retained()) / light(budget.source())
    }

    #[test]
    fn runaway_steam_dries_out_and_temperate_oceans_keep_their_water() {
        let interior = Inventory::new(&[
            (Material::Metal, 0.32 * EARTH_MASS_KG),
            (Material::Silicate, 0.68 * EARTH_MASS_KG),
        ])
        .unwrap();
        let condensed = Inventory::new(&[
            (Material::Water, 5e-4 * EARTH_MASS_KG),
            (Material::Nitrogen, 1e-6 * EARTH_MASS_KG),
            (Material::CarbonDioxide, 1e-8 * EARTH_MASS_KG),
        ])
        .unwrap();
        let earthlike = Budget::new(
            interior.checked_add(&condensed).unwrap(),
            interior,
            condensed,
            Inventory::default(),
        )
        .unwrap();
        let water = |flux: f64| {
            let (budget, _, _) = reconcile(&earthlike, &sunlike(flux, 4.5)).unwrap();
            budget.retained().mass_kg(Material::Water) / earthlike.source().mass_kg(Material::Water)
        };
        let earth = water(1361.0);
        assert!(earth > 0.99, "an Earth keeps its ocean: {earth}");
        assert!(water(4.0 * 1361.0) < 0.01, "a hot Earth dries out");
        // The same planet young and with weaker XUV keeps some of it.
        let (young, _, _) = reconcile(
            &earthlike,
            &Forcing::new(5444.0, 5444.0, 0.3, 0.05)
                .unwrap()
                .with_xuv(5444.0 * 3e-5, 0.1)
                .unwrap(),
        )
        .unwrap();
        let kept =
            young.retained().mass_kg(Material::Water) / earthlike.source().mass_kg(Material::Water);
        assert!(kept > 0.1 && kept < 1.0, "kept {kept}");
    }

    #[test]
    fn stepped_loss_conserves_species_and_strips_completely_when_hot() {
        let initial = formation();
        let mut previous = 1.0;
        for flux in [0.0, 13.61, 1361.0, 1e5, 1e8] {
            let forcing = sunlike(flux, 4.5);
            let (budget, structure, status) = reconcile(&initial, &forcing).unwrap();
            assert_eq!(structure.reason, None);
            crate::system::physical::validate_record(&crate::system::physical::fallback(
                &structure,
            ))
            .unwrap();
            assert_ne!(status, RetentionSolve::NoEnvelope);
            let survival = survival(&budget);
            assert!(survival <= previous);
            previous = survival;
            match flux {
                0.0 => assert_eq!(survival, 1.0),
                1e8 => assert_eq!(survival, 0.0),
                _ => {}
            }
            for m in Material::ALL {
                let source = budget.source().mass_kg(m);
                let accounted = budget.retained().mass_kg(m) + budget.escaped().mass_kg(m);
                assert!((source - accounted).abs() <= source * 1e-14);
            }
            let repeated = reconcile(&budget, &forcing).unwrap();
            assert_eq!((budget, structure, status), repeated);
        }
    }

    fn with_gas(core_earth: f64, gas_earth: f64) -> Budget {
        let interior = Inventory::new(&[(Material::Silicate, core_earth * EARTH_MASS_KG)]).unwrap();
        let gas = Inventory::new(&[
            (Material::Hydrogen, 0.75 * gas_earth * EARTH_MASS_KG),
            (Material::Helium, 0.25 * gas_earth * EARTH_MASS_KG),
        ])
        .unwrap();
        Budget::new(
            interior.checked_add(&gas).unwrap(),
            interior,
            Inventory::default(),
            gas,
        )
        .unwrap()
    }

    #[test]
    fn thin_envelopes_strip_close_in_and_giants_and_distant_envelopes_survive() {
        let kept = |budget: &Budget, flux: f64| {
            survival(&reconcile(budget, &sunlike(flux, 4.5)).unwrap().0)
        };
        // A few percent of H/He on a super-Earth: bare at 0.03 au, kept at 1 au.
        let thin = with_gas(5.0, 0.1);
        assert_eq!(kept(&thin, 1_361_000.0), 0.0);
        assert!(kept(&thin, 1361.0) > 0.9);
        // A hot Jupiter keeps almost everything under the same light.
        assert!(kept(&with_gas(15.0, 300.0), 136_100.0) > 0.95);
        // Loss grows with time, and a system younger than its disc loses none.
        let young = |age| survival(&reconcile(&thin, &sunlike(13_610.0, age)).unwrap().0);
        assert_eq!(young(0.002), 1.0);
        assert!(young(0.05) > young(0.5) && young(0.5) > young(10.0));
    }

    #[test]
    fn a_weakly_bound_bare_body_boils_off_whatever_the_xuv() {
        // A Mars-mass body in warm light: under 20 kT per hydrogen molecule.
        let small = with_gas(0.1, 1e-4);
        let forcing = Forcing::new(1361.0, 0.0, 0.3, 4.5).unwrap();
        let (budget, structure, status) = reconcile(&small, &forcing).unwrap();
        assert_eq!(status, RetentionSolve::BoiledOff);
        assert_eq!(survival(&budget), 0.0);
        assert!(binding(&structure, &forcing) < BOIL_OFF_FLOOR);
        // The same body in the cold outer system is bound and unlit: it keeps it.
        let cold = Forcing::new(1.0, 0.0, 0.3, 4.5).unwrap();
        let (budget, _, status) = reconcile(&small, &cold).unwrap();
        assert_eq!(status, RetentionSolve::Integrated { steps: STEPS });
        assert_eq!(survival(&budget), 1.0);
    }

    #[test]
    fn a_puffy_envelope_is_trimmed_to_the_binding_floor() {
        // Mostly gas on a small core in strong light, with no XUV at all.
        let puffy = with_gas(3.0, 7.0);
        let forcing = Forcing::new(68_000.0, 0.0, 0.3, 0.08).unwrap();
        let (budget, _, status) = reconcile(&puffy, &forcing).unwrap();
        assert_eq!(status, RetentionSolve::Integrated { steps: STEPS });
        let kept = survival(&budget);
        assert!(kept > 0.0 && kept < 1.0, "{kept}");
        let young = Forcing::new(68_000.0, 0.0, 0.3, DISC_DISPERSAL_GYR).unwrap();
        let (_, at_dispersal, _) = reconcile(&puffy, &young).unwrap();
        let floor = binding(&at_dispersal, &young) / BOIL_OFF_FLOOR;
        assert!((1.0..1.001).contains(&floor), "{floor}");
    }

    #[test]
    fn finer_steps_change_surviving_envelopes_little() {
        for (budget, flux) in [
            (with_gas(5.0, 0.5), 13_610.0),
            (with_gas(8.0, 1.0), 136_100.0),
            (with_gas(15.0, 300.0), 1_361_000.0),
        ] {
            let forcing = sunlike(flux, 4.5);
            let coarse = survival(&reconcile_in(&budget, &forcing, STEPS).unwrap().0);
            let fine = survival(&reconcile_in(&budget, &forcing, 8 * STEPS).unwrap().0);
            assert!(
                coarse > 0.0 && (coarse - fine).abs() < 0.02,
                "{coarse} {fine}"
            );
        }
    }

    #[test]
    fn fallback_trial_grid_converges_without_compounded_escape() {
        let (mut solved, mut absent, mut boiled) = (0, 0, 0);
        for host in [0.08, 0.2, 1.0, 3.0, 20.0] {
            for location in [0.01, 0.1, 1.0, 10.0, 100.0] {
                for seed in 0..8 {
                    let Some(formation) = materials::draw(
                        &mut Rng::new(&format!("retention-grid:{seed}")),
                        location * 2.7,
                        2.7,
                        host,
                        &materials::Disc {
                            core_earth: [0.01, 0.3, 3.0, 20.0][seed % 4],
                            ..materials::Disc::reference()
                        },
                        f64::INFINITY,
                    ) else {
                        continue;
                    };
                    for (flux, loss, age) in [
                        (0.0, 0.0, 0.001),
                        (1.0, 10.0, 0.1),
                        (1361.0, 13610.0, 4.5),
                        (1e8, 1e10, 13.0),
                    ] {
                        let forcing = Forcing::new(flux, loss, 0.3, age)
                            .unwrap()
                            .with_xuv(flux * 3.16e-4, 0.1)
                            .unwrap();
                        let (budget, physical, status) = reconcile(&formation, &forcing).unwrap();
                        crate::system::physical::validate_record(
                            &crate::system::physical::fallback(&physical),
                        )
                        .unwrap();
                        assert_eq!(
                            reconcile(&budget, &forcing).unwrap(),
                            (budget, physical.clone(), status)
                        );
                        // The surface decision is total on every retained budget,
                        // and what it strips is still accounted as escape.
                        let prepared = crate::system::physical::initial_with_atmosphere(
                            &physical,
                            &forcing.environment(),
                            forcing.revision("grid", &budget),
                        )
                        .unwrap();
                        crate::system::physical::validate_result(&prepared.result).unwrap();
                        for m in Material::ALL {
                            let decided = &prepared.budget;
                            assert_eq!(decided.source().mass_kg(m), budget.source().mass_kg(m));
                            assert!(decided.retained().mass_kg(m) <= budget.retained().mass_kg(m));
                            assert!(
                                decided.escaped().mass_kg(m)
                                    >= budget.escaped().mass_kg(m) + prepared.blowoff.mass_kg(m)
                                        - 1e-9 * budget.source().mass_kg(m)
                            );
                        }
                        match status {
                            RetentionSolve::NoEnvelope => absent += 1,
                            RetentionSolve::BoiledOff => {
                                boiled += 1;
                                assert_eq!(survival(&budget), 0.0);
                            }
                            RetentionSolve::Integrated { steps } => {
                                solved += 1;
                                assert!(steps <= STEPS);
                                if steps < STEPS {
                                    assert!(survival(&budget) == 0.0 || age <= DISC_DISPERSAL_GYR);
                                }
                            }
                        }
                        for m in Material::ALL {
                            let source = budget.source().mass_kg(m);
                            let accounted =
                                budget.retained().mass_kg(m) + budget.escaped().mass_kg(m);
                            assert!((source - accounted).abs() <= source * 1e-14);
                        }
                    }
                }
            }
        }
        assert!(solved > 0 && absent > 0 && boiled > 0);
    }

    #[test]
    fn retention_needs_neither_legacy_domain_nor_preexisting_atmosphere_partition() {
        // Below the legacy total-mass domain, with no meaningful previous split.
        let inventory = Inventory::new(&[
            (Material::Silicate, 1e-6 * EARTH_MASS_KG),
            (Material::Water, 1e-8 * EARTH_MASS_KG),
            (Material::Nitrogen, 1e-10 * EARTH_MASS_KG),
        ])
        .unwrap();
        let formation = Budget::new(
            inventory,
            inventory,
            Inventory::default(),
            Inventory::default(),
        )
        .unwrap();
        let forcing = Forcing::new(1361.0, 1e6, 0.4, 4.5).unwrap();
        let (retained, fallback, status) = reconcile(&formation, &forcing).unwrap();
        assert_eq!(status, RetentionSolve::NoEnvelope);
        assert_eq!(retained.source(), &inventory);
        assert!(retained.escaped().mass_kg(Material::Nitrogen) > 0.0);
        crate::system::physical::validate_record(&crate::system::physical::fallback(&fallback))
            .unwrap();
        let repartitioned = Budget::new(
            *retained.source(),
            *retained.retained(),
            Inventory::default(),
            Inventory::default(),
        )
        .unwrap();
        assert_eq!(
            reconcile(&repartitioned, &forcing).unwrap(),
            (retained, fallback, status)
        );
    }
}
