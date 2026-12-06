//! Tunable formation priors, not hidden planet-class templates or disc evolution.
use super::*;
use crate::galaxy::Component;
use crate::system::composition::{Budget, Inventory, Material};
use crate::units::EARTH_MASS_KG;

/// Gas-to-core mass ratio of a 5 Earth-mass core after 1 Myr in the disc.
pub const GAS_RATIO_REFERENCE: f64 = 0.06;
/// How steeply a heavier core gathers more gas while it still cools slowly.
pub const GAS_RATIO_CORE_EXPONENT: f64 = 1.7;
/// Slow cooling-limited growth with time in the disc.
pub const GAS_RATIO_TIME_EXPONENT: f64 = 0.4;
/// Under 5 Earth masses the envelope left once the disc has gone depends
/// only weakly on core mass: a few percent, not the cooling law's steep fall.
pub const GAS_RATIO_LIGHT_EXPONENT: f64 = 0.6;
/// Below this core mass a core's pull barely reaches past its own surface
/// and it holds next to no gas.
pub const LIGHT_CORE_EARTH: f64 = 1.5;
/// An envelope about half the core's mass contracts under its own weight and
/// accretion runs away. The core mass that reaches this is the critical mass.
pub const RUNAWAY_GAS_RATIO: f64 = 0.5;
/// Core mass, in Earth masses, at which half of all cores finish growing
/// while the gas disc of `LATE_ASSEMBLY_DISC_MYR` is still there, inside
/// the snow line and far beyond it. The rest finish by giant impacts after
/// the gas has gone and hold no primordial envelope, as Earth, Venus and
/// Mars did. Cores grow faster from pebbles beyond the snow line.
pub const LATE_ASSEMBLY_CORE_EARTH: [f64; 2] = [1.5, 1.0];
/// Disc lifetime the half-way core masses above refer to.
pub const LATE_ASSEMBLY_DISC_MYR: f64 = 3.0;
/// How sharply the chance of finishing late falls with core mass.
pub const LATE_ASSEMBLY_STEEPNESS: f64 = 4.0;
/// Gas discs last a few million years.
pub const DISC_LIFETIME_MYR: [f64; 2] = [1.0, 10.0];
/// Solids that end up in planets around a Sun-like star of solar metallicity,
/// in Earth masses: the Solar System's own share, to within a factor of two.
pub const SOLIDS_EARTH: f64 = 30.0;
/// Heavier stars clear their discs sooner, so the budget stops growing here.
pub const SOLIDS_HOST_CAP_SOLAR: f64 = 2.0;
/// Scatter in that budget between discs of the same star and metallicity, in dex.
pub const SOLIDS_SCATTER_DEX: f64 = 0.3;
/// Share of the solids that drift inside the snow line before an outer core
/// grows heavy enough to dam them, uniform as the time it does so is: a few
/// Earth masses of rock as in the Solar System, or most of the budget and a
/// chain of super-Earths.
pub const INNER_SHARE: [f64; 2] = [0.02, 0.7];
/// How the inner budget follows metallicity, against one for the outer: small
/// planets are found round metal-poor stars, giants seldom are.
pub const INNER_METALLICITY_EXPONENT: f64 = 0.5;
/// How the inner budget follows host mass, against one for the outer: the
/// heavy mass in close-in planets is nearly the same round M dwarfs as round
/// Sun-like stars (Mulders, Pascucci and Apai 2015).
pub const INNER_HOST_EXPONENT: f64 = 0.3;
/// The typical core's share of the budget: many small planets or a few large.
pub const CORE_SHARE: [f64; 2] = [0.05, 0.25];
/// How far one planet's heavy mass may sit above or below its disc's typical core.
pub const CORE_SCATTER: f64 = 4.0;
/// Typical period-like spacing ratio of neighbours: tight chains to sparse systems.
pub const SPACING: [f64; 2] = [1.25, 2.8];
/// Where the planet-forming disc ends, in snow-line distances.
pub const DISC_EDGE_SNOW: [f64; 2] = [4.0, 60.0];
/// Metal share of rock (core mass fraction) for a star of solar abundances:
/// Earth's is 0.32, Venus's and Mars's a little less.
pub const METAL_SHARE: f64 = 0.31;
/// Spread of that share between stars, from their spread in iron against
/// magnesium and silicon, and between planets of one star.
pub const METAL_SHARE_SPREAD: [f64; 2] = [0.04, 0.03];
/// Alpha-enhanced stars of the thick disc and halo have less iron against
/// magnesium and silicon, so their planets have smaller cores.
pub const ALPHA_ENHANCED_METAL_SHIFT: f64 = -0.06;
/// Chance that a planet lost much of its mantle in a giant impact, like
/// Mercury: higher close in, where impacts are fastest.
pub const STRIPPED_MANTLE_CHANCE: [f64; 2] = [0.02, 0.1];
/// Chance that a planet formed iron-poor, like the Moon from a mantle.
pub const IRON_POOR_CHANCE: f64 = 0.02;
/// Where CO₂, CH₄ and N₂ (with CO and argon) freeze in the disc, in
/// snow-line distances: at about 70, 30 and 22 K against water's 170
/// (rounded from Öberg, Murray-Clay and Bergin 2011).
pub const ICE_LINES_SNOW: [f64; 3] = [3.0, 10.0, 15.0];
/// Secondary volatiles' share of heavy mass from rock alone, log-uniform:
/// up to about thirty Venus atmospheres' worth.
pub const ROCK_VOLATILES: [f64; 2] = [1e-7, 3e-3];
/// How far ices beyond their lines raise that share.
pub const ICE_VOLATILE_GAIN: f64 = 10.0;
/// Secondary volatiles stay within the structure model's passive trace
/// allowance, 0.3% of heavy mass.
pub const MAX_SECONDARY: f64 = 0.003;
/// The smallest body counted as a planet, in Earth masses (about Pluto).
pub const LIGHTEST_PLANET_EARTH: f64 = 0.0022;

/// Where a system was born, and its heavy elements.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Birth {
    pub component: Component,
    /// [Fe/H] in dex, the system's, from `system_metallicity`.
    pub metallicity: f64,
}

/// One host's planet-forming disc: what all its planets share.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Disc {
    pub lifetime_myr: f64,
    /// Solids available beyond the snow line, in Earth masses.
    pub solids_earth: f64,
    /// Typical core mass beyond the snow line, in Earth masses.
    pub core_earth: f64,
    /// Solids available inside the snow line, in Earth masses.
    pub inner_solids_earth: f64,
    /// Typical core mass inside the snow line, in Earth masses.
    pub inner_core_earth: f64,
    /// Typical metal share of rock, from the host's abundances.
    pub metal_share: f64,
    /// Typical ratio between neighbouring orbits.
    pub spacing: f64,
    pub edge_au: f64,
}

/// Mean and spread of heavy elements relative to the Sun, as a logarithm
/// ([Fe/H]), where and when a star formed. Rounded trends
/// from Galactic surveys, not a chemical-evolution model.
fn metallicity(component: Component, age_gyr: f64) -> (f64, f64) {
    let (mean, spread) = match component {
        Component::Nucleus | Component::NuclearDisc => (0.15, 0.3),
        Component::Bulge => (0.0, 0.4),
        Component::Arms => (0.05, 0.15),
        Component::ThinDisc => (0.0, 0.2),
        Component::ThickDisc => (-0.6, 0.3),
        Component::Halo => (-1.5, 0.5),
    };
    // Within a component, older stars formed from less enriched gas.
    (mean - 0.03 * (age_gyr - 4.5).clamp(-4.5, 8.0), spread)
}

/// A galactic system's [Fe/H], in dex: drawn once from its
/// `{key}:metallicity` seed, where and when it formed, and shared by all its
/// stars and discs. Tiered systems draw theirs with their primary.
pub(crate) fn system_metallicity(key: &str, component: Component, age_gyr: f64) -> f64 {
    metallicity_from(
        component,
        age_gyr,
        Rng::new(&format!("{key}:metallicity")).normal(),
    )
}

/// [Fe/H] for a standard normal deviate, where and when a star formed.
pub(crate) fn metallicity_from(component: Component, age_gyr: f64, deviate: f64) -> f64 {
    let (mean, spread) = metallicity(component, age_gyr);
    (mean + spread * deviate).clamp(-2.5, 0.5)
}

impl Disc {
    /// A middling disc around a Sun-like star, for tests.
    #[cfg(test)]
    pub fn reference() -> Self {
        Self {
            lifetime_myr: 3.0,
            solids_earth: 30.0,
            core_earth: 3.0,
            inner_solids_earth: 10.0,
            inner_core_earth: 1.0,
            metal_share: METAL_SHARE,
            spacing: 1.6,
            edge_au: 100.0,
        }
    }

    pub fn draw(host: &str, host_mass: f64, snow_au: f64, birth: &Birth) -> Self {
        let mut rng = Rng::new(&format!("{host}:disc"));
        // Heavier stars' discs disperse sooner.
        let lifetime_myr =
            rng.log_range(DISC_LIFETIME_MYR[0], DISC_LIFETIME_MYR[1]) / host_mass.max(1.0);
        let metallicity_dex = birth.metallicity;
        let host = host_mass.min(SOLIDS_HOST_CAP_SOLAR);
        let base = SOLIDS_EARTH * 10f64.powf(SOLIDS_SCATTER_DEX * rng.normal());
        let inner_share = rng.range(INNER_SHARE[0], INNER_SHARE[1]);
        let solids_earth = base * host * (1.0 - inner_share) * 10f64.powf(metallicity_dex);
        let inner_solids_earth = base
            * host.powf(INNER_HOST_EXPONENT)
            * inner_share
            * 10f64.powf(INNER_METALLICITY_EXPONENT * metallicity_dex);
        Self {
            lifetime_myr,
            solids_earth,
            core_earth: solids_earth * rng.log_range(CORE_SHARE[0], CORE_SHARE[1]),
            inner_solids_earth,
            inner_core_earth: inner_solids_earth * rng.log_range(CORE_SHARE[0], CORE_SHARE[1]),
            metal_share: METAL_SHARE
                + METAL_SHARE_SPREAD[0] * rng.normal()
                + if matches!(birth.component, Component::ThickDisc | Component::Halo) {
                    ALPHA_ENHANCED_METAL_SHIFT
                } else {
                    0.0
                },
            spacing: rng.log_range(SPACING[0], SPACING[1]),
            edge_au: snow_au * rng.log_range(DISC_EDGE_SNOW[0], DISC_EDGE_SNOW[1]),
        }
    }

    /// Typical core at `x` snow-line distances: the inner disc's inside, the
    /// outer disc's beyond, blended across the snow line as ice condenses.
    /// Beyond it the mass a core can reach before it stops drawing in solids
    /// grows as distance to the 3/4, until the disc thins past a few
    /// snow-line distances.
    pub fn typical_core(&self, x: f64) -> f64 {
        let ice = x.powi(4) / (1.0 + x.powi(4));
        self.inner_core_earth.powf(1.0 - ice) * self.core_earth.powf(ice) * x.max(1.0).powf(0.75)
            / (1.0 + (x / 5.0).powi(2))
    }
}

/// Gas-to-heavy mass ratio from cooling-limited accretion: more for a heavier
/// core, a longer-lived disc and colder, more distant gas. `scatter` stands for
/// everything unmodelled (opacity, when the core formed), centred on one.
/// At or above `RUNAWAY_GAS_RATIO` the planet runs away to a giant.
pub(crate) fn gas_ratio(heavy_earth: f64, snow_distances: f64, disc_myr: f64, scatter: f64) -> f64 {
    let light = (heavy_earth / LIGHT_CORE_EARTH).min(1.0).powi(4);
    let core = heavy_earth / 5.0;
    GAS_RATIO_REFERENCE
        * light
        * core.powf(if core < 1.0 {
            GAS_RATIO_LIGHT_EXPONENT
        } else {
            GAS_RATIO_CORE_EXPONENT
        })
        * disc_myr.powf(GAS_RATIO_TIME_EXPONENT)
        * snow_distances.powf(0.4).clamp(0.3, 3.0)
        * scatter
}

/// Chance that a core of `heavy_earth` finished growing only after the gas
/// disc dispersed, so gathered no primordial H/He. Small cores mostly
/// assemble by giant impacts over tens of millions of years; a longer-lived
/// disc and faster pebble growth past the snow line (`ice`, 0 to 1) let more
/// of them finish inside the gas.
pub(crate) fn late_assembly_chance(heavy_earth: f64, ice: f64, disc_myr: f64) -> f64 {
    let [inner, outer] = LATE_ASSEMBLY_CORE_EARTH;
    let half = (inner + (outer - inner) * ice) * (LATE_ASSEMBLY_DISC_MYR / disc_myr).sqrt();
    1.0 / (1.0 + (heavy_earth / half).powf(LATE_ASSEMBLY_STEEPNESS))
}

/// Draw heavy material from what the disc has left, then the gas its core
/// could gather. `None` when too little is left to make a planet.
pub(super) fn draw(
    rng: &mut Rng,
    distance_au: f64,
    snow_au: f64,
    host_mass: f64,
    disc: &Disc,
    remaining_earth: f64,
) -> Option<Budget> {
    let disc_myr = disc.lifetime_myr;
    let x = distance_au / snow_au;
    let ice = x.powi(4) / (1.0 + x.powi(4));
    // Neighbours grow from the same disc, so they resemble each other.
    let heavy = (disc.typical_core(x) * rng.log_range(1.0 / CORE_SCATTER, CORE_SCATTER))
        .min(remaining_earth);
    if heavy < LIGHTEST_PLANET_EARTH {
        return None;
    }
    let water = ice * rng.range(0.05, 0.6);
    // Close to the host's own share, with rare outliers from giant impacts.
    let stripped = STRIPPED_MANTLE_CHANCE[0]
        + (STRIPPED_MANTLE_CHANCE[1] - STRIPPED_MANTLE_CHANCE[0]) / (1.0 + (x / 0.2).powi(2));
    let outlier = rng.unit();
    let metal = if outlier < stripped {
        rng.range(0.5, 0.8)
    } else if outlier < stripped + IRON_POOR_CHANCE {
        rng.range(0.02, 0.15)
    } else {
        (disc.metal_share + METAL_SHARE_SPREAD[1] * rng.normal()).clamp(0.1, 0.5)
    };
    // Each ice condenses past its own line, as water does past the snow line.
    let [co2_ice, methane_ice, nitrogen_ice] = ICE_LINES_SNOW.map(|line| {
        let s = (x / line).powi(4);
        s / (1.0 + s)
    });
    let ices = (co2_ice + methane_ice + nitrogen_ice) / 3.0;
    let secondary = (rng.log_range(ROCK_VOLATILES[0], ROCK_VOLATILES[1])
        * (1.0 + ICE_VOLATILE_GAIN * ices))
        .min(MAX_SECONDARY);
    // Outgassed from rock: CO₂ and N₂ in a varied ratio. Carried as ice:
    // CO₂ first, then CH₄, then N₂ with argon.
    let rock_co2 = rng.range(0.05, 0.9);
    let weights = [
        rock_co2 + 2.0 * co2_ice,
        1.0 - rock_co2 + 2.0 * nitrogen_ice,
        0.01 + methane_ice,
        // Argon freezes with N2 and keeps about its share of the mix.
        0.01 * (1.0 + 2.0 * co2_ice + 2.0 * nitrogen_ice + methane_ice),
    ];
    let total: f64 = weights.iter().sum();
    let [co2_share, nitrogen_share, methane_share, argon_share] = weights.map(|w| w / total);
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
            heavy * secondary * co2_share * EARTH_MASS_KG,
        ),
        (
            Material::Nitrogen,
            heavy * secondary * nitrogen_share * EARTH_MASS_KG,
        ),
        (
            Material::Methane,
            heavy * secondary * methane_share * EARTH_MASS_KG,
        ),
        (
            Material::Argon,
            heavy * secondary * argon_share * EARTH_MASS_KG,
        ),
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
    let in_gas = !rng.chance(late_assembly_chance(heavy, ice, disc_myr));
    let gas_ratio = onset
        * f64::from(u8::from(in_gas))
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
    if heavy * scale < LIGHTEST_PLANET_EARTH {
        return None;
    }
    let interior = interior.scaled(scale).unwrap();
    let condensate = condensate.scaled(scale).unwrap();
    let gas = gas.scaled(scale).unwrap();
    // Sum in the same order as Budget, preserving exact source/allocation agreement.
    let source = interior
        .checked_add(&condensate)
        .unwrap()
        .checked_add(&gas)
        .unwrap();
    Some(Budget::new(source, interior, condensate, gas).expect("bounded formation allocations"))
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
    fn small_cores_mostly_finish_after_the_gas_has_gone() {
        let chance = late_assembly_chance;
        // Earth-mass cores inside the snow line mostly miss the gas;
        // sub-Neptune cores mostly do not.
        assert!(chance(0.5, 0.0, 3.0) > 0.95);
        assert!(chance(1.0, 0.0, 3.0) > 0.8);
        assert!(chance(4.0, 0.0, 3.0) < 0.05);
        // Half way at the stated core mass for the reference disc.
        assert!(
            (chance(LATE_ASSEMBLY_CORE_EARTH[0], 0.0, LATE_ASSEMBLY_DISC_MYR) - 0.5).abs() < 1e-12
        );
        // Faster growth past the snow line and longer-lived discs both let
        // more cores finish inside the gas.
        assert!(chance(1.0, 1.0, 3.0) < chance(1.0, 0.0, 3.0));
        assert!(chance(1.0, 0.0, 10.0) < chance(1.0, 0.0, 1.0));
    }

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
            let sample = |x, mass, solids: f64| {
                draw(
                    &mut Rng::new(&format!("formation:{seed}")),
                    x,
                    1.0,
                    mass,
                    &Disc::reference(),
                    solids,
                )
                .unwrap()
            };
            let warm = sample(0.1, 1.0, 40.0);
            let cold = sample(2.0, 1.0, 40.0);
            assert!(
                cold.source().mass_kg(Material::Water) > warm.source().mass_kg(Material::Water)
            );
            // A nearly spent disc makes a smaller planet, never more than is left.
            let last = sample(2.0, 1.0, 0.01);
            let heavy = |b: &Budget| {
                b.source().total_mass_kg() - b.reservoir(Reservoir::Gas).total_mass_kg()
            };
            assert!(heavy(&last) <= 0.01 * EARTH_MASS_KG * (1.0 + 1e-12));
            assert!(heavy(&last) <= heavy(&cold));
            let light = sample(2.0, 0.08, 40.0);
            assert!(
                light.reservoir(Reservoir::Gas).total_mass_kg()
                    <= cold.reservoir(Reservoir::Gas).total_mass_kg()
            );
            let left = sample(1.0 - 1e-8, 1.0, 40.0);
            let right = sample(1.0 + 1e-8, 1.0, 40.0);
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
        for seed in 0..500 {
            let budget = draw(
                &mut Rng::new(&format!("accretion:{seed}")),
                1.5,
                1.0,
                1.0,
                &Disc {
                    // Cores from Mars to past the critical mass.
                    core_earth: 0.1 * 1.012_f64.powi(seed),
                    ..Disc::reference()
                },
                f64::INFINITY,
            )
            .unwrap();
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
        assert!(modest > giants && giants > 20, "{modest} {giants}");
    }

    #[test]
    fn discs_scale_with_host_mass_and_metallicity_and_nothing_forms_from_scraps() {
        // Median solids beyond and inside the snow line.
        let median = |host_mass: f64, component: Component| {
            let discs: Vec<_> = (0..400)
                .map(|n| {
                    let key = format!("disc:{n}");
                    let birth = Birth {
                        component,
                        metallicity: system_metallicity(&key, component, 4.5),
                    };
                    Disc::draw(&key, host_mass, 2.7, &birth)
                })
                .collect();
            let middle = |mut v: Vec<f64>| {
                v.sort_by(f64::total_cmp);
                v[200]
            };
            (
                middle(discs.iter().map(|d| d.solids_earth).collect()),
                middle(discs.iter().map(|d| d.inner_solids_earth).collect()),
            )
        };
        let (outer, inner) = median(1.0, Component::ThinDisc);
        assert!((25.0..50.0).contains(&(outer + inner)), "{outer} {inner}");
        assert!(inner < outer);
        // Giants' material follows host mass and metallicity; close-in
        // planets' material much less so.
        let (dwarf_outer, dwarf_inner) = median(0.2, Component::ThinDisc);
        assert!(dwarf_outer < 0.3 * outer);
        assert!(dwarf_inner > 0.5 * inner);
        let (halo_outer, halo_inner) = median(1.0, Component::Halo);
        assert!(halo_outer < 0.1 * outer);
        assert!(halo_inner > 0.1 * inner && halo_inner < 0.5 * inner);
        assert!(median(1.0, Component::Nucleus).0 > outer);
        let scraps = draw(
            &mut Rng::new("scraps"),
            1.0,
            1.0,
            1.0,
            &Disc::reference(),
            0.001,
        );
        assert!(scraps.is_none());
    }

    #[test]
    fn metal_shares_follow_the_host_with_rare_outliers() {
        let birth = |component| Birth {
            component,
            metallicity: metallicity(component, 4.5).0,
        };
        // Metal share of rock for many planets at one distance round one disc.
        let shares = |disc: &Disc, x: f64| -> Vec<f64> {
            (0..2000)
                .filter_map(|n| {
                    draw(
                        &mut Rng::new(&format!("metal:{n}")),
                        x,
                        1.0,
                        1.0,
                        disc,
                        f64::INFINITY,
                    )
                })
                .map(|b| {
                    let metal = b.source().mass_kg(Material::Metal);
                    metal / (metal + b.source().mass_kg(Material::Silicate))
                })
                .collect()
        };
        let disc = Disc::draw("metal-host", 1.0, 1.0, &birth(Component::ThinDisc));
        let warm = shares(&disc, 0.5);
        let close = shares(&disc, 0.02);
        let share = |v: &[f64], test: &dyn Fn(f64) -> bool| {
            v.iter().filter(|&&m| test(m)).count() as f64 / v.len() as f64
        };
        // Most planets sit near the host's share; Mercury-like and
        // Moon-like ones are a few percent, more of the former close in.
        let near = |m: f64| (m - disc.metal_share).abs() < 0.1;
        assert!(share(&warm, &near) > 0.9);
        assert!((0.01..0.06).contains(&share(&warm, &|m| m >= 0.5)));
        assert!(share(&close, &|m| m >= 0.5) > 2.0 * share(&warm, &|m| m >= 0.5));
        assert!((0.005..0.04).contains(&share(&warm, &|m| m < 0.15)));
        // Alpha-enhanced thick-disc stars make smaller cores on average.
        let mean = |component| {
            (0..400)
                .map(|n| Disc::draw(&format!("metal:{n}"), 1.0, 1.0, &birth(component)).metal_share)
                .sum::<f64>()
                / 400.0
        };
        assert!(mean(Component::ThickDisc) < mean(Component::ThinDisc) - 0.04);
    }

    #[test]
    fn volatiles_rise_outward_and_change_with_the_ice_lines() {
        // Median secondary share of heavy mass and mean share of each gas in
        // it, at `x` snow-line distances.
        let sample = |x: f64| {
            let budgets: Vec<_> = (0..1000)
                .filter_map(|n| {
                    draw(
                        &mut Rng::new(&format!("volatile:{n}")),
                        x,
                        1.0,
                        1.0,
                        &Disc::reference(),
                        f64::INFINITY,
                    )
                })
                .collect();
            let gases = [
                Material::CarbonDioxide,
                Material::Nitrogen,
                Material::Methane,
                Material::Argon,
            ];
            let secondary = |b: &Budget| gases.map(|m| b.source().mass_kg(m)).iter().sum::<f64>();
            let mut shares: Vec<_> = budgets
                .iter()
                .map(|b| {
                    let gas = b.reservoir(Reservoir::Gas).total_mass_kg();
                    secondary(b) / (b.source().total_mass_kg() - gas)
                })
                .collect();
            shares.sort_by(f64::total_cmp);
            let mix = gases.map(|m| {
                budgets
                    .iter()
                    .map(|b| b.source().mass_kg(m) / secondary(b))
                    .sum::<f64>()
                    / budgets.len() as f64
            });
            (shares[shares.len() / 2], mix, shares[shares.len() - 1])
        };
        let (warm, warm_mix, warm_max) = sample(0.3);
        let (co2, co2_mix, _) = sample(5.0);
        let (cold, cold_mix, cold_max) = sample(40.0);
        assert!(co2 > 3.0 * warm && cold > co2);
        assert!(warm_max.max(cold_max) <= MAX_SECONDARY * (1.0 + 1e-9));
        // Past the CO2 line CO2 leads; past the CH4 and N2 lines they rise.
        assert!(co2_mix[0] > warm_mix[0]);
        assert!(cold_mix[1] > co2_mix[1] && cold_mix[2] > 10.0 * warm_mix[2]);
        assert!((0.5..2.0).contains(&(cold_mix[3] / warm_mix[3])));
    }
}
