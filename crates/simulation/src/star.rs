//! Stars (`galactic_star`) draw a birth mass from the Kroupa (2001) initial
//! mass function, an age from their galactic component and a metallicity from
//! both, then read what they are today from published evolutionary tracks
//! (`tracks`): a young star still contracting, on the main sequence, a
//! subgiant, a giant or supergiant, or a white dwarf. Old components have no
//! hot stars left and many white dwarfs; young spiral arms have O and B stars.
//!
//! - Luminosity, radius and present mass come from the tracks; temperature
//!   follows, and the spectral type, the plain name and the spin are read off
//!   the temperature and stage. Nothing is drawn from a label.
//! - An evolved star's planets formed around it when it was young: discs follow
//!   its light on reaching the main sequence, mass loss widened the orbits that
//!   survived, and it swallowed what came within a few of its widest radii.
//! - Rotation follows each kind's observed range, including the fast rotation of
//!   stars hotter than the Kraft break (about 6,250 K).

pub mod multiple;
pub(crate) mod tracks;

use crate::galaxy::Component;
use crate::seed::Rng;
use space_shared::{Spin, Star, StarStage};
use std::f64::consts::{PI, TAU};

pub(crate) const SUN_TEMPERATURE_K: f64 = 5772.0;

/// Main-sequence temperature range of each spectral class, in kelvin.
const CLASSES: [(char, f64, f64); 7] = [
    ('M', 2_600.0, 3_700.0),
    ('K', 3_700.0, 5_200.0),
    ('G', 5_200.0, 6_000.0),
    ('F', 6_000.0, 7_500.0),
    ('A', 7_500.0, 10_000.0),
    ('B', 10_000.0, 30_000.0),
    ('O', 30_000.0, 60_000.0),
];

/// Kroupa (2001) initial mass function: dN/dM ∝ M^-1.3 from the hydrogen-burning
/// limit to 0.5 M☉, and M^-2.3 above. Brown dwarfs are not counted as stars.
const IMF_LOW: f64 = 0.08;
const IMF_BREAK: f64 = 0.5;
const IMF_HIGH: f64 = 100.0;
/// Heaviest birth mass a companion born heavier than its primary is drawn up
/// to, as a white dwarf: above it stars collapse.
pub(crate) const WHITE_DWARF_LIMIT: f64 = 8.0;
/// Birth mass from which an evolved star is a supergiant.
const SUPERGIANT_MASS: f64 = 8.0;

/// How the star shaped its planets, in addition to the star itself.
#[derive(Clone)]
pub(crate) struct Formation {
    pub star: Star,
    /// Distance where water froze in the disc, as the orbits are now.
    pub snow_au: f64,
    /// Innermost orbit that survived, or where the disc began.
    pub inner_au: f64,
}

/// Luminosity on reaching the main sequence, in solar units: the light a
/// star's disc formed in.
pub fn zams_luminosity(mass_solar: f64, metallicity: f64) -> f64 {
    tracks::zams_luminosity(mass_solar, metallicity)
}

#[cfg(test)]
pub(crate) fn temperature(luminosity: f64, radius: f64) -> f64 {
    SUN_TEMPERATURE_K * (luminosity / radius.powi(2)).powf(0.25)
}

/// Display colour by temperature, from deep red M dwarfs through orange, yellow
/// and white to blue B stars. True blackbody colours are nearly all pale orange
/// below 5,000 K, which would make most stars look alike, so the red-to-yellow
/// range is stretched while keeping the order of the spectral sequence.
const SPECTRAL_SCALE: [(f64, [f64; 3]); 11] = [
    (2_400.0, [255.0, 60.0, 45.0]),
    (3_200.0, [255.0, 95.0, 55.0]),
    (3_700.0, [255.0, 130.0, 60.0]),
    (4_500.0, [255.0, 165.0, 70.0]),
    (5_200.0, [255.0, 200.0, 90.0]),
    (5_800.0, [255.0, 232.0, 140.0]),
    (6_500.0, [255.0, 246.0, 215.0]),
    (7_500.0, [238.0, 240.0, 255.0]),
    (10_000.0, [190.0, 210.0, 255.0]),
    (20_000.0, [145.0, 175.0, 255.0]),
    (30_000.0, [120.0, 150.0, 255.0]),
];

pub fn spectral_colour(kelvin: f64) -> [u8; 3] {
    let t = kelvin.clamp(SPECTRAL_SCALE[0].0, SPECTRAL_SCALE[10].0);
    let i = SPECTRAL_SCALE
        .windows(2)
        .position(|w| t <= w[1].0)
        .unwrap_or(9);
    let ((t0, c0), (t1, c1)) = (SPECTRAL_SCALE[i], SPECTRAL_SCALE[i + 1]);
    let f = (t / t0).ln() / (t1 / t0).ln();
    std::array::from_fn(|k| (c0[k] + (c1[k] - c0[k]) * f).round() as u8)
}

/// Spectral letter for a temperature.
fn letter(kelvin: f64) -> (char, f64, f64) {
    CLASSES
        .into_iter()
        .filter(|c| kelvin >= c.1)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or(CLASSES[0])
}

/// Type such as "K4", with subclass 0 at the hot end of the class.
fn subclass(kelvin: f64) -> String {
    let (name, cool, hot) = letter(kelvin);
    let digit = ((hot - kelvin) / (hot - cool) * 10.0).clamp(0.0, 9.0) as u32;
    format!("{name}{digit}")
}

fn isotropic_tilt(rng: &mut Rng) -> f64 {
    (1.0 - 2.0 * rng.unit()).acos()
}

/// Hot stars in multi-planet systems are mostly aligned. Strong misalignment is
/// common only where a migrating giant has disturbed the system, as for many
/// hot-Jupiter hosts.
fn hot_tilt(rng: &mut Rng) -> f64 {
    if rng.chance(0.1) {
        isotropic_tilt(rng)
    } else {
        rng.rayleigh(0.2)
    }
}

/// What a star's companions need to know about it: when, where and of what it
/// was born, and what it is now.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Origin {
    pub stage: StarStage,
    /// Mass at birth: the progenitor's, for a white dwarf.
    pub birth_mass: f64,
    /// The system's age, in billions of years.
    pub age_gyr: f64,
    /// The system's [Fe/H], in dex.
    pub metallicity: f64,
    pub component: Component,
}

impl Origin {
    pub(crate) fn of(formed: &Formation, birth_mass: f64, component: Component) -> Self {
        Self {
            stage: formed.star.stage,
            birth_mass,
            age_gyr: formed.star.age_gyr,
            metallicity: formed.star.metallicity,
            component,
        }
    }
}

/// Birth mass for a uniform draw, by inverting the initial mass function.
fn initial_mass(u: f64) -> f64 {
    imf_inverse(u * imf_cumulative(IMF_HIGH))
}

/// Powers of the IMF's limits, worked out once: every star's mass draw uses
/// them.
struct ImfPowers {
    low: f64,
    break_high: f64,
    /// Stars born below the break.
    below_break: f64,
}

fn imf_powers() -> &'static ImfPowers {
    static POWERS: std::sync::LazyLock<ImfPowers> = std::sync::LazyLock::new(|| ImfPowers {
        low: IMF_LOW.powf(-0.3),
        break_high: IMF_BREAK.powf(-1.3),
        below_break: (IMF_LOW.powf(-0.3) - IMF_BREAK.powf(-0.3)) / 0.3,
    });
    &POWERS
}

/// Stars born below this mass, unnormalised: dN/dM is M^-1.3 below the
/// break and 0.5 M^-2.3 above, continuously.
pub(crate) fn imf_cumulative(mass: f64) -> f64 {
    let mass = mass.clamp(IMF_LOW, IMF_HIGH);
    let powers = imf_powers();
    if mass < IMF_BREAK {
        (powers.low - mass.powf(-0.3)) / 0.3
    } else {
        powers.below_break + IMF_BREAK * (powers.break_high - mass.powf(-1.3)) / 1.3
    }
}

pub(crate) fn imf_inverse(x: f64) -> f64 {
    let powers = imf_powers();
    if x < powers.below_break {
        (powers.low - 0.3 * x).powf(-1.0 / 0.3)
    } else {
        (powers.break_high - 1.3 * (x - powers.below_break) / IMF_BREAK).powf(-1.0 / 1.3)
    }
}

/// Birth masses of stars, lightest to heaviest.
pub(crate) const IMF_RANGE: (f64, f64) = (IMF_LOW, IMF_HIGH);

/// How long a star of this birth mass and [Fe/H] stays a star, in billions of
/// years: to white-dwarf cooling or core collapse. About 12 for the Sun, a few
/// million for the heaviest, and infinite for red dwarfs, which outlive the
/// tracks.
pub fn lifetime_gyr(mass_solar: f64, metallicity: f64) -> f64 {
    tracks::life_gyr(mass_solar, metallicity)
}

/// A star of a galactic component.
#[cfg(test)]
pub(crate) fn galactic_formation(id: &str, component: Component) -> Formation {
    galactic(id, component).0
}

/// A galactic star, its origin, and its draws so far.
pub(crate) fn galactic(id: &str, component: Component) -> (Formation, Origin, Rng) {
    let mut rng = Rng::new(&format!("{id}:star"));
    // Neutron stars and black holes are drawn again, so the count is of stars.
    for _ in 0..32 {
        let mass = initial_mass(rng.unit());
        let age = component.age_gyr(&mut rng);
        let metallicity = crate::system::system_metallicity(id, component, age);
        if let Some(formed) = evolve(id, &mut rng, mass, metallicity, age) {
            let origin = Origin::of(&formed, mass, component);
            return (formed, origin, rng);
        }
    }
    // A red dwarf, which outlasts every component.
    let (mass, age) = (0.2, component.age_gyr(&mut rng));
    let metallicity = crate::system::system_metallicity(id, component, age);
    let formed = evolve(id, &mut rng, mass, metallicity, age).expect("red dwarfs never collapse");
    let origin = Origin::of(&formed, mass, component);
    (formed, origin, rng)
}

fn days(rng: &mut Rng, low: f64, high: f64) -> f64 {
    rng.log_range(low, high)
}

/// What a star of this birth mass, [Fe/H] and age is today, or `None` once it
/// has collapsed into a neutron star or black hole.
pub(crate) fn evolve(
    id: &str,
    rng: &mut Rng,
    birth_mass: f64,
    metallicity: f64,
    age_gyr: f64,
) -> Option<Formation> {
    match tracks::state(birth_mass, metallicity, age_gyr) {
        tracks::State::Remnant => None,
        state => Some(build(id, rng, birth_mass, metallicity, age_gyr, state)),
    }
}

/// Where a star of this birth mass is in its life, from its track's phase.
pub(crate) fn stage_of(phase: tracks::Phase, birth_mass: f64) -> StarStage {
    use tracks::Phase;
    match phase {
        Phase::Substellar | Phase::Main => StarStage::MainSequence,
        Phase::PreMain => StarStage::PreMainSequence,
        Phase::PostAsymptotic | Phase::WhiteDwarf => StarStage::WhiteDwarf,
        _ if birth_mass >= SUPERGIANT_MASS => StarStage::Supergiant,
        Phase::Subgiant => StarStage::Subgiant,
        Phase::GiantBranch | Phase::HeliumBurning | Phase::Asymptotic => StarStage::Giant,
    }
}

/// The star a track's state makes, and how it shaped its planets.
pub(crate) fn build(
    id: &str,
    rng: &mut Rng,
    birth_mass: f64,
    metallicity: f64,
    age_gyr: f64,
    state: tracks::State,
) -> Formation {
    let point = match state {
        tracks::State::Star(point) | tracks::State::WhiteDwarf { point, .. } => point,
        tracks::State::Remnant => unreachable!("a remnant is not a star"),
    };
    let stage = stage_of(point.phase, birth_mass);
    let (kelvin, radius, mass) = (point.kelvin, point.radius, point.mass);
    let (spectral, kind) = labels(stage, point.phase, kelvin);
    let (period_days, tilt) = spin(rng, stage, kelvin);
    let star = Star {
        id: id.into(),
        spectral,
        kind: kind.into(),
        mass_solar: mass,
        radius_solar: radius,
        luminosity_solar: point.luminosity,
        temperature_k: kelvin,
        colour: spectral_colour(kelvin),
        spin: crate::system::shape::star_spin(
            Spin {
                period_hours: period_days * 24.0,
                tilt_rad: tilt.min(PI),
                azimuth_rad: rng.range(0.0, TAU),
                phase_rad: rng.range(0.0, TAU),
                locked: false,
                resonance: None,
            },
            mass,
            radius,
        ),
        component: String::new(),
        age_gyr,
        stage,
        metallicity,
    };
    // The disc formed in the young star's light. Mass lost since widened the
    // orbits that survived, and an evolved star swallowed what came within a
    // few of its widest radii.
    let disc = zams_luminosity(birth_mass, metallicity);
    let widening = birth_mass / mass;
    let swallowed = if matches!(
        stage,
        StarStage::Giant | StarStage::Supergiant | StarStage::WhiteDwarf
    ) {
        3.0 * tracks::widest_radius(birth_mass, metallicity, age_gyr) * crate::SUN_RADIUS_METRES
            / crate::AU_METRES
    } else {
        0.0
    };
    Formation {
        star,
        snow_au: 2.7 * disc.sqrt() * widening,
        inner_au: (0.04 * disc.sqrt()).max(swallowed) * widening,
    }
}

/// Spectral type and plain name, from stage and temperature.
fn labels(stage: StarStage, phase: tracks::Phase, kelvin: f64) -> (String, &'static str) {
    let class = letter(kelvin).0;
    let name = match (stage, class) {
        (StarStage::WhiteDwarf, _) if phase == tracks::Phase::PostAsymptotic => {
            return ("PG1159".into(), "Pre-white dwarf");
        }
        (StarStage::WhiteDwarf, _) => {
            let index = (50_400.0 / kelvin).round().clamp(1.0, 9.0);
            return (format!("DA{index}"), "White dwarf");
        }
        (StarStage::Supergiant, 'M' | 'K') => "Red supergiant",
        (StarStage::Supergiant, 'G' | 'F') => "Yellow supergiant",
        (StarStage::Supergiant, _) => "Blue supergiant",
        (StarStage::Giant, 'M') => "Red giant",
        (StarStage::Giant, 'K') => "Orange giant",
        (StarStage::Giant, 'G') => "Yellow giant",
        (StarStage::Giant, 'F') => "Yellow-white giant",
        (StarStage::Giant, 'A') => "White giant",
        (StarStage::Giant, _) => "Blue giant",
        (StarStage::Subgiant, 'M' | 'K') => "Orange subgiant",
        (StarStage::Subgiant, 'G') => "Yellow subgiant",
        (StarStage::Subgiant, 'F') => "Yellow-white subgiant",
        (StarStage::Subgiant, 'A') => "White subgiant",
        (StarStage::Subgiant, _) => "Blue subgiant",
        (StarStage::PreMainSequence, 'M') => "Young red dwarf",
        (StarStage::PreMainSequence, 'K') => "Young orange dwarf",
        (StarStage::PreMainSequence, 'G') => "Young yellow dwarf",
        (StarStage::PreMainSequence, 'F') => "Young yellow-white star",
        (StarStage::PreMainSequence, _) => "Young hot star",
        (_, 'M') => "Red dwarf",
        (_, 'K') => "Orange dwarf",
        (_, 'G') => "Yellow dwarf",
        (_, 'F') => "Yellow-white dwarf",
        (_, 'A') => "White main-sequence star",
        (_, 'O') => "Blue main-sequence star",
        _ => "Blue-white main-sequence star",
    };
    let luminosity_class = match stage {
        StarStage::Supergiant => "I",
        StarStage::Giant => "III",
        StarStage::Subgiant => "IV",
        _ => "V",
    };
    (format!("{} {luminosity_class}", subclass(kelvin)), name)
}

/// Rotation period in days and spin tilt, from stage and temperature. Cool
/// stars brake magnetically; stars hotter than the Kraft break (about 6,250 K)
/// keep spinning fast and are more often misaligned with their planets'
/// orbits; giants are slow, white dwarfs fast.
fn spin(rng: &mut Rng, stage: StarStage, kelvin: f64) -> (f64, f64) {
    match stage {
        StarStage::WhiteDwarf => (days(rng, 0.05, 3.0), rng.rayleigh(0.1)),
        StarStage::Giant => (days(rng, 100.0, 1_000.0), rng.rayleigh(0.15)),
        StarStage::Supergiant if kelvin < 5_000.0 => {
            (days(rng, 1_000.0, 10_000.0), rng.rayleigh(0.15))
        }
        StarStage::Supergiant => (days(rng, 5.0, 50.0), rng.rayleigh(0.15)),
        // Young or fully convective M dwarfs spin fast; most have slowed.
        _ => match kelvin {
            k if k < 3_700.0 && rng.chance(0.3) => (days(rng, 0.2, 10.0), rng.rayleigh(0.1)),
            k if k < 3_700.0 => (days(rng, 40.0, 150.0), rng.rayleigh(0.1)),
            k if k < 5_200.0 => (days(rng, 15.0, 50.0), rng.rayleigh(0.1)),
            k if k < 6_000.0 => (days(rng, 15.0, 35.0), rng.rayleigh(0.1)),
            k if k < 6_250.0 => (days(rng, 5.0, 15.0), rng.rayleigh(0.15)),
            k if k < 7_500.0 => (days(rng, 1.5, 6.0), hot_tilt(rng)),
            _ => (days(rng, 0.5, 2.5), hot_tilt(rng)),
        },
    }
}

/// A star of this galactic component.
pub fn galactic_star(id: &str, component: Component) -> Star {
    galactic(id, component).0.star
}

/// Rotation angle about the spin axis at a simulation time.
pub fn spin_angle(spin: &Spin, seconds: f64) -> f64 {
    if spin.period_hours <= 0.0 {
        return 0.0;
    }
    (spin.phase_rad + TAU * (seconds / (spin.period_hours * 3_600.0)).fract()).rem_euclid(TAU)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Thin-disc stars, the population most stars near home belong to.
    fn stars() -> Vec<Star> {
        (0..20_000)
            .map(|i| galactic_star(&format!("ThinDisc:{i}"), Component::ThinDisc))
            .collect()
    }

    #[test]
    fn main_sequence_properties_agree() {
        for star in stars().iter().filter(|s| s.spectral.ends_with(" V")) {
            let first = star.spectral.chars().next().unwrap();
            assert_eq!(first, letter(star.temperature_k).0, "{star:?}");
            let kelvin = temperature(star.luminosity_solar, star.radius_solar);
            assert!(
                (kelvin / star.temperature_k - 1.0).abs() < 1e-6,
                "{kelvin} {star:?}"
            );
        }
        // The Sun: a G2 V star of one solar mass at 4.6 billion years.
        let sun = evolve("sun", &mut Rng::new("sun"), 1.0, 0.0, 4.57)
            .unwrap()
            .star;
        assert!(
            sun.spectral.starts_with('G') && sun.spectral.ends_with(" V"),
            "{sun:?}"
        );
        assert_eq!(sun.stage, StarStage::MainSequence);
        assert_eq!(subclass(SUN_TEMPERATURE_K), "G2");
    }

    #[test]
    fn rotation_is_realistic_per_class() {
        for star in stars() {
            let days = star.spin.period_hours / 24.0;
            match (star.stage, star.kind.as_str()) {
                (_, "Yellow dwarf") => assert!((15.0..=35.0).contains(&days)),
                (StarStage::WhiteDwarf, _) => assert!(days <= 3.0),
                (StarStage::Giant, _) => assert!(days >= 100.0),
                (StarStage::Supergiant, _) => assert!((5.0..=10_000.0).contains(&days)),
                _ => assert!((0.2..=150.0).contains(&days), "{star:?}"),
            }
        }
    }

    #[test]
    fn spins_keep_stars_round_enough() {
        use crate::system::shape::{MAX_FLATTENING, fastest_star_hours, star_flattening};
        let stars = stars();
        let mut slowed = std::collections::BTreeMap::<&str, usize>::new();
        for star in &stars {
            let f = star_flattening(star.mass_solar, star.radius_solar, star.spin.period_hours);
            assert!(f <= MAX_FLATTENING, "{star:?}");
            if star.spin.period_hours == fastest_star_hours(star.mass_solar, star.radius_solar) {
                *slowed.entry(star.kind.as_str()).or_default() += 1;
            }
        }
        eprintln!("{} stars, slowed to the limit: {slowed:?}", stars.len());
    }

    #[test]
    fn stars_are_mostly_aligned_with_their_planets() {
        let stars = stars();
        let tilted = stars
            .iter()
            .filter(|s| s.spin.tilt_rad > 30_f64.to_radians())
            .count();
        assert!(tilted < stars.len() / 100, "{tilted} tilted past 30°");
        for star in stars.iter().filter(|s| {
            ["Red dwarf", "Orange dwarf", "Yellow dwarf", "White dwarf"].contains(&s.kind.as_str())
        }) {
            assert!(star.spin.tilt_rad < 40_f64.to_radians(), "{star:?}");
        }
    }

    #[test]
    fn colours_run_from_red_to_blue() {
        let [red, sun, blue] = [3_000.0, 5_772.0, 20_000.0].map(spectral_colour);
        assert!(red[0] == 255 && red[1] < 100 && red[2] < 60);
        assert!(sun[0] == 255 && sun[1] > 220 && sun[2] < 160);
        assert!(blue[2] == 255 && blue[0] < 150);
        // Hotter is never redder.
        let greens: Vec<_> = (26..60)
            .map(|t| spectral_colour(t as f64 * 100.0)[1])
            .collect();
        assert!(greens.windows(2).all(|g| g[1] >= g[0]));
    }
}
