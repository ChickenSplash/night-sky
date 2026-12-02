//! Procedural planetary systems: one per star, generated as a whole so every
//! planet's mass, size and orbit is consistent with its neighbours.
//!
//! - Each star or close pair has a disc with a budget of solids. Planets are
//!   placed until it, the disc's extent or the stable room runs out, up to
//!   `MAX_PLANETS`, fewer where a companion's pull cuts the system short.
//! - Material inventories follow continuous formation-location priors.
//! - Retained mass and composition determine reference radii, then descriptions.
//! - Neighbours are spaced by mutual Hill radii and never cross orbits, the
//!   criterion that separates long-lived systems from ones that go unstable.
//! - Some pairs sit in mean-motion resonances, with phases that keep their
//!   conjunctions away from the outer planet's periapsis, as for Neptune and Pluto.

use crate::galaxy::Component;
use crate::period_seconds;
use crate::seed::Rng;
use crate::star::multiple::{Bodies, assemble};
use crate::star::{Formation, census, galactic};
use space_shared::{MAX_PLANETS, Orbit, PlanetPhysical, PlanetResult, Spin};
use std::f64::consts::{PI, TAU};

#[cfg(test)]
mod calibration;
mod materials;
pub(crate) use materials::Birth;
pub(crate) mod retention;
use super::composition::Budget;
#[cfg(test)]
use super::structure;
use crate::units::EARTH_MASS_KG;
pub use retention::RetentionSolve;

pub const EARTH_MASS_SOLAR: f64 = crate::units::EARTH_SOLAR;
pub const EARTH_RADIUS_KM: f64 = 6_371.0;
pub const JUPITER_MASS_EARTH: f64 = 317.83;

/// Adjacent planets closer than this many mutual Hill radii tend to destabilise
/// within the age of their star (Chambers et al. 1996; Pu & Wu 2015).
const MIN_HILL_SPACING: f64 = 10.0;
/// Heaviest planet as a share of its star. Keeps a pair's mutual Hill radius small
/// enough that the spacing above can always be met further out.
const MAX_MASS_RATIO: f64 = 0.004;
/// Generously beyond the known planets, but short of a loosely bound Oort-cloud
/// object. A full page should not become an interstellar-scale planetary system.
pub(crate) const MAX_SYSTEM_APOAPSIS_AU: f64 = 1_000.0;
/// Period ratios offered for resonant pairs, outer:inner.
const RESONANCES: [[u32; 2]; 6] = [[2, 1], [3, 2], [4, 3], [5, 4], [5, 3], [3, 1]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Rocky,
    MetalRich,
    WaterRich,
    SubNeptune,
    EnvelopeWorld,
    GasGiant,
}

impl Class {
    pub fn name(self) -> &'static str {
        match self {
            Class::Rocky => "Rocky planet",
            Class::MetalRich => "Metal-rich planet",
            Class::WaterRich => "Water-rich planet",
            Class::SubNeptune => "Sub-Neptune",
            Class::EnvelopeWorld => "Envelope world",
            Class::GasGiant => "Gas giant",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Body {
    pub orbit: Orbit,
    pub class: Class,
    pub mass_earth: f64,
    pub radius_km: f64,
    /// Period ratio with the next planet in, outer:inner.
    pub resonance: Option<[u32; 2]>,
    pub spin: Spin,
    /// The same reservoir split as `initial_result`.
    pub budget: Budget,
    /// Authority for mass, radius, inertia and the generated atmosphere.
    /// Before all-star retention it holds the provisional formation candidate.
    pub initial_result: PlanetResult,
    /// Proposed formation location, never redrawn after orbital spacing.
    pub formation_distance_au: f64,
    /// Conservative pre-escape spacing mass.
    pub formation_mass_earth: f64,
    pub retention_solve: RetentionSolve,
    /// Generation's surface decision, which the layered solve must keep.
    pub decision: super::structure::prototype::Decision,
    /// Stripped from an unbound column; already counted in the budget's escape.
    pub blowoff: super::composition::Inventory,
    /// Planets that collided with this one after the disc and merged into it.
    pub mergers: u8,
}

impl Body {
    pub fn physical(&self) -> &PlanetPhysical {
        &self.initial_result.record.physical
    }
}

/// Number of planets in a star's whole system, around every star and pair.
pub fn planet_count(star: &str) -> u32 {
    bodies(star).planets.len() as u32
}

/// Mutual Hill radius of two neighbours, in AU.
fn mutual_hill(inner: &Body, outer_au: f64, outer_mass: f64, star: f64) -> f64 {
    let a = inner.orbit.semi_major_au;
    ((inner.mass_earth + outer_mass) * EARTH_MASS_SOLAR / (3.0 * star)).cbrt()
        * (a + outer_au)
        * 0.5
}

/// Stable neighbours: enough Hill radii apart, and the outer periapsis stays
/// clear of the inner apoapsis by more than the two-planet Hill limit (2√3).
pub(crate) fn stable(
    inner: &Body,
    outer_au: f64,
    outer_e: f64,
    outer_mass: f64,
    star: f64,
) -> bool {
    let a = inner.orbit.semi_major_au;
    let hill = mutual_hill(inner, outer_au, outer_mass, star);
    outer_au - a >= MIN_HILL_SPACING * hill
        && outer_au * (1.0 - outer_e) - a * (1.0 + inner.orbit.eccentricity)
            >= 2.0 * 3f64.sqrt() * hill
}

/// Everything a star's key generates, for a galactic cell star or a legacy
/// page star.
pub fn bodies(key: &str) -> Bodies {
    crate::galaxy::cells::cell_bodies(key).unwrap_or_else(|| {
        let (formed, origin, mut rng) = census(key);
        assemble(key, formed, origin, &mut rng, None)
    })
}

/// The stars of a star's system, primary first, and its pairs, without its
/// planets.
pub fn system_stars(key: &str) -> (Vec<space_shared::Star>, Vec<space_shared::Barycentre>) {
    crate::galaxy::cells::parse_cell_star(key).map_or_else(
        || {
            let (formed, origin, mut rng) = census(key);
            crate::star::multiple::stars_only(key, formed, origin, &mut rng, None)
        },
        |(cell, component, _)| {
            crate::galaxy::population::tiered_stars(key, component, cell.level())
        },
    )
}

/// A star system's age in billions of years: its companions' age for a
/// multiple, otherwise drawn from its own `{key}:age` seed when its star was
/// drawn without one.
pub fn system_age_gyr(key: &str) -> f64 {
    let (formed, origin, mut draws) = match crate::galaxy::cells::parse_cell_star(key) {
        Some((cell, component, _)) => {
            let (formed, origin, draws, _) =
                crate::galaxy::population::tiered(key, component, cell.level());
            (formed, origin, draws)
        }
        None => census(key),
    };
    let primary = crate::star::multiple::Primary::of(&formed, origin);
    crate::star::multiple::system_age(&mut draws, &primary, &mut Rng::new(&format!("{key}:age")))
}

/// Every planet of one page star's system, by host and innermost first.
pub fn planetary_system(star: &str) -> Vec<Body> {
    bodies(star).planets.into_iter().map(|p| p.body).collect()
}

/// Everything a galactic star of this component generates.
pub fn galactic_bodies(star: &str, component: Component) -> Bodies {
    let (formed, origin, mut rng) = galactic(star, component);
    assemble(star, formed, origin, &mut rng, None)
}

/// Every planet of a galactic star's system, by host and innermost first.
pub fn galactic_planetary_system(star: &str, component: Component) -> Vec<Body> {
    galactic_bodies(star, component)
        .planets
        .into_iter()
        .map(|p| p.body)
        .collect()
}

/// Planets around a star or close pair, innermost first, none reaching past
/// `limit_au` from it. Planets are placed outward until the disc's solids, its
/// extent or the stable room runs out, so the count follows from the disc.
pub(crate) fn system_within(
    star: &str,
    formed: &Formation,
    limit_au: f64,
    birth: &materials::Birth,
) -> Vec<Body> {
    let mut rng = Rng::new(&format!("{star}:system"));
    let (mass_solar, snow) = (formed.star.mass_solar, formed.snow_au);
    let light = snow / 2.7;
    let disc = materials::Disc::draw(star, mass_solar, snow, birth);
    // Tightly packed systems are dynamically cold and often resonant chains,
    // like TRAPPIST-1 or Kepler-223.
    let tight = disc.spacing < 1.45;
    let chain = tight && rng.chance(0.5);
    let limit_au = limit_au.min(MAX_SYSTEM_APOAPSIS_AU);
    let provisional = |id: &str, budget: &Budget, semi_major: f64| {
        let forcing = super::forcing::Forcing::new(
            1361.0 * formed.star.luminosity_solar / semi_major.powi(2),
            0.0,
            0.3,
            5.0,
        )
        .expect("provisional forcing must be valid");
        super::physical::initial_result(
            budget,
            &forcing.environment(),
            forcing.revision(id, budget),
        )
        .unwrap_or_else(|error| panic!("{id}: formation fallback: {error}"))
    };
    // Inside and beyond the snow line, each its own budget.
    let mut remaining = [disc.inner_solids_earth, disc.solids_earth];
    let mut bodies: Vec<Body> = Vec::new();
    while bodies.len() < MAX_PLANETS as usize {
        let previous = bodies.last();
        let mut tentative = match previous {
            Some(p) => p.orbit.semi_major_au * disc.spacing * rng.log_range(0.85, 1.18),
            None => (rng.log_range(0.04, 0.4) * light.max(0.1))
                .max(formed.inner_au * rng.range(1.0, 1.4)),
        };
        if tentative > disc.edge_au && previous.is_some() {
            break;
        }
        let mut budget = materials::draw(
            &mut rng,
            tentative,
            snow,
            mass_solar,
            &disc,
            remaining[usize::from(tentative >= snow)],
        );
        if budget.is_none() && tentative < snow {
            // The inner disc is spent: a gap, like the asteroid belt, then
            // the outer disc's planets from just beyond the snow line.
            tentative = tentative.max(snow * rng.log_range(1.0, 1.6));
            budget = materials::draw(&mut rng, tentative, snow, mass_solar, &disc, remaining[1]);
        }
        let Some(budget) = budget else {
            break;
        };
        let mass = budget.retained().total_mass_kg() / EARTH_MASS_KG;
        let (e_sigma, i_sigma) = if tight {
            (0.015, 0.025)
        } else if mass < 0.02 {
            (0.12, 0.1)
        } else {
            (0.035, 0.025)
        };
        let eccentricity = rng.rayleigh(e_sigma).min(0.3);
        let inclination = rng.rayleigh(i_sigma).min(0.35);
        let node = rng.range(0.0, TAU);
        let mut phase = rng.range(0.0, TAU);
        let mut semi_major = tentative;
        let mut resonance = None;
        if let Some(inner) = previous {
            let a = inner.orbit.semi_major_au;
            // Solve both Hill inequalities directly. The host-mass cap keeps
            // their denominators positive; no unbounded outward-stepping loop.
            let h = ((inner.formation_mass_earth + mass) * EARTH_MASS_SOLAR / (3.0 * mass_solar))
                .cbrt()
                * 0.5;
            let circular = a * (1.0 + MIN_HILL_SPACING * h) / (1.0 - MIN_HILL_SPACING * h);
            let clearance = 2.0 * 3_f64.sqrt() * h;
            let eccentric =
                a * (1.0 + inner.orbit.eccentricity + clearance) / (1.0 - eccentricity - clearance);
            assert!(
                circular.is_finite() && circular > 0.0 && eccentric.is_finite() && eccentric > 0.0
            );
            semi_major = semi_major.max(circular.max(eccentric) * (1.0 + 1e-12));
            let minimum = semi_major / a;
            let wanted = tentative.max(semi_major) / a;
            if chain || rng.chance(0.2) {
                // The resonance closest to the spacing drawn, among those far
                // enough out to be stable.
                resonance = RESONANCES
                    .into_iter()
                    .map(|r| (r, (f64::from(r[0]) / f64::from(r[1])).powf(2.0 / 3.0)))
                    .filter(|(_, ratio)| *ratio >= minimum && *ratio <= wanted * 1.3)
                    .min_by(|x, y| (x.1 - wanted).abs().total_cmp(&(y.1 - wanted).abs()));
                if let Some((_, ratio)) = resonance {
                    semi_major = a * ratio;
                }
            }
            if let Some(([p, q], _)) = resonance {
                // Resonant angle p·λout − q·λin − (p−q)·ϖout held at 180°, so
                // conjunctions fall at the outer apoapsis. With periapsis on the
                // node line, λ = Ω + M and ϖ = Ω.
                let (p, q) = (f64::from(p), f64::from(q));
                let inner_longitude = inner.orbit.ascending_node_rad + inner.orbit.phase_rad;
                phase = ((std::f64::consts::PI + q * inner_longitude + (p - q) * node) / p - node)
                    .rem_euclid(TAU);
            }
        }
        // A companion's pull clears everything beyond its stable zone.
        if semi_major * (1.0 + eccentricity) > limit_au {
            break;
        }
        // Provisional formation structure. Reconciled using all-star heating only
        // after assembly; not used for orbital placement or inventory draws.
        let id = format!("{star}/{}", bodies.len());
        let initial_result = provisional(&id, &budget, semi_major);
        let orbit = Orbit {
            semi_major_au: semi_major,
            eccentricity,
            inclination_rad: inclination,
            ascending_node_rad: node,
            phase_rad: phase,
        };
        let light_kg = budget
            .source()
            .mass_kg(super::composition::Material::Hydrogen)
            + budget
                .source()
                .mass_kg(super::composition::Material::Helium);
        remaining[usize::from(tentative >= snow)] -=
            (budget.source().total_mass_kg() - light_kg) / EARTH_MASS_KG;
        bodies.push(Body {
            spin: Spin::default(),
            orbit,
            class: materials::classify(&initial_result.record.physical),
            mass_earth: mass,
            radius_km: initial_result.record.physical.reference_radius_m / 1000.0,
            resonance: resonance.map(|(r, _)| r),
            budget,
            initial_result,
            formation_mass_earth: mass,
            formation_distance_au: tentative,
            retention_solve: RetentionSolve::NoEnvelope,
            decision: super::structure::prototype::Decision::Undecided,
            blowoff: Default::default(),
            mergers: 0,
        });
    }
    let before: Vec<_> = bodies
        .iter()
        .map(|b| (b.orbit.semi_major_au, b.mergers))
        .collect();
    evolve(
        &mut bodies,
        &mut Rng::new(&format!("{star}:dynamics")),
        formed,
        limit_au,
    );
    // A body moved, merged or renumbered gets its provisional result again,
    // at its own orbit and index.
    for (index, body) in bodies.iter_mut().enumerate() {
        if before.get(index) != Some(&(body.orbit.semi_major_au, body.mergers)) {
            let id = format!("{star}/{index}");
            body.initial_result = provisional(&id, &body.budget, body.orbit.semi_major_au);
            body.class = materials::classify(&body.initial_result.record.physical);
            body.radius_km = body.initial_result.record.physical.reference_radius_m / 1000.0;
        }
    }
    bodies
}

/// A giant this far inside the snow line or closer, at most, as a share of
/// all giants formed beyond it: disc migration carries some to warm and hot
/// orbits (hot Jupiters orbit about 1% of Sun-like stars).
const MIGRATION_CHANCE: f64 = 0.1;
/// Where a migrating giant stops, as an orbital period in days.
const MIGRATION_PERIOD_DAYS: [f64; 2] = [2.5, 200.0];
/// Chance that two or more giants go unstable and scatter, ejecting one: the
/// cause of the wide spread in giants' eccentricities (Jurić and Tremaine 2008).
const SCATTER_CHANCE: f64 = 0.7;
/// Chance that a lone giant scattered away a neighbour, leaving it
/// eccentric: most known giants have no giant companion, yet their
/// eccentricities are as broad as those of pairs.
const LONE_SCATTER_CHANCE: f64 = 0.6;
/// Chance that a system of small planets went through a phase of mutual
/// instability after the gas left, ending with fewer, more eccentric planets:
/// the dynamically hot half of the "Kepler dichotomy" (Johansen et al. 2012).
const HOT_SYSTEM_CHANCE: f64 = 0.3;
/// Rayleigh scale of eccentricity in a dynamically hot system.
const HOT_SYSTEM_ECCENTRICITY: f64 = 0.25;
/// Rayleigh scale of a scattered giant's eccentricity.
const SCATTERED_ECCENTRICITY: f64 = 0.3;
/// Hot and warm giants from disc migration keep near-circular orbits.
const MIGRATED_ECCENTRICITY: f64 = 0.02;

fn gas_fraction(body: &Body) -> f64 {
    let source = body.budget.source();
    (source.mass_kg(super::composition::Material::Hydrogen)
        + source.mass_kg(super::composition::Material::Helium))
        / source.total_mass_kg()
}

/// Giants reshape a system once the disc has gone: some migrate inward
/// through it, sweeping up the planets in their path, and where two or more
/// form, they may scatter, ejecting one and leaving the rest eccentric. Any
/// neighbours left too close then lose the lighter planet. A migrated giant
/// keeps its `formation_distance_au`.
fn evolve(bodies: &mut Vec<Body>, rng: &mut Rng, formed: &Formation, limit_au: f64) {
    let (star, snow) = (formed.star.mass_solar, formed.snow_au);
    let giant = |b: &Body| gas_fraction(b) >= 0.5;
    let original: Vec<f64> = bodies.iter().map(|b| b.formation_distance_au).collect();
    // Migration, innermost giant first: one that moves stops the rest.
    if let Some(i) = bodies
        .iter()
        .position(|b| giant(b) && b.formation_distance_au >= snow)
        && rng.chance(MIGRATION_CHANCE)
    {
        let days = rng.log_range(MIGRATION_PERIOD_DAYS[0], MIGRATION_PERIOD_DAYS[1]);
        let to = (star * (days / 365.25).powi(2))
            .cbrt()
            .max(formed.inner_au * rng.range(1.1, 1.4));
        let from = bodies[i].orbit.semi_major_au;
        if to < from {
            bodies[i].orbit.semi_major_au = to;
            bodies[i].orbit.eccentricity = rng.rayleigh(MIGRATED_ECCENTRICITY).min(0.1);
            bodies[i].resonance = None;
            // Planets in its path are pushed in, scattered or swallowed.
            let mut k = 0;
            bodies.retain(|b| {
                k += 1;
                k - 1 == i || !(to * 0.7..from).contains(&b.orbit.semi_major_au)
            });
        }
    }
    // Scattering among giants: the lightest is ejected and the survivors
    // carry off its orbital energy into eccentric orbits.
    let giants: Vec<usize> = (0..bodies.len())
        // Not one that migrated, whose disc damped it as it moved.
        .filter(|&i| {
            giant(&bodies[i]) && bodies[i].orbit.semi_major_au >= bodies[i].formation_distance_au
        })
        .collect();
    let mut scattered = Vec::new();
    let lone = giants.len() == 1 && bodies.len() >= 2 && rng.chance(LONE_SCATTER_CHANCE);
    if (giants.len() >= 2 && rng.chance(SCATTER_CHANCE)) || lone {
        // The ejected planet: the lightest giant, or a lone giant's nearest
        // neighbour.
        let lightest = if lone {
            let g = giants[0];
            let a = bodies[g].orbit.semi_major_au;
            (0..bodies.len())
                .filter(|&i| i != g)
                .min_by(|&x, &y| {
                    let gap = |i: usize| (bodies[i].orbit.semi_major_au / a).ln().abs();
                    gap(x).total_cmp(&gap(y))
                })
                .unwrap()
        } else {
            *giants
                .iter()
                .min_by(|&&a, &&b| bodies[a].mass_earth.total_cmp(&bodies[b].mass_earth))
                .unwrap()
        };
        for &i in giants.iter().filter(|&&i| i != lightest) {
            let orbit = &mut bodies[i].orbit;
            orbit.semi_major_au = (orbit.semi_major_au * rng.range(0.7, 1.0))
                .max(orbit.semi_major_au.min(formed.inner_au * 1.05));
            // Keep periapsis outside the inner edge and apoapsis inside the
            // stable zone.
            let room = (1.0 - formed.inner_au / orbit.semi_major_au)
                .min(limit_au * (1.0 - 1e-9) / orbit.semi_major_au - 1.0)
                .clamp(0.0, 0.8);
            orbit.eccentricity = rng.rayleigh(SCATTERED_ECCENTRICITY).min(room);
            scattered.push(orbit.semi_major_au);
            bodies[i].resonance = None;
        }
        bodies.remove(lightest);
    }
    // Without giants, some systems of small planets went unstable after the
    // gas left; the stability pass below then thins them.
    if giants.is_empty() && bodies.len() >= 2 && rng.chance(HOT_SYSTEM_CHANCE) {
        for body in bodies.iter_mut() {
            let room = (1.0 - formed.inner_au / body.orbit.semi_major_au)
                .min(limit_au * (1.0 - 1e-9) / body.orbit.semi_major_au - 1.0)
                .clamp(0.0, 0.5);
            body.orbit.eccentricity = rng.rayleigh(HOT_SYSTEM_ECCENTRICITY).min(room);
            body.orbit.inclination_rad = rng.rayleigh(0.08).min(0.35);
        }
    }
    // Small planets near an eccentric giant are stirred up too.
    for body in bodies.iter_mut() {
        if !giant(body)
            && scattered
                .iter()
                .any(|&a| (a / 3.0..a * 3.0).contains(&body.orbit.semi_major_au))
        {
            let room = (1.0 - formed.inner_au / body.orbit.semi_major_au)
                .min(limit_au * (1.0 - 1e-9) / body.orbit.semi_major_au - 1.0)
                .clamp(0.0, 0.4);
            body.orbit.eccentricity = body.orbit.eccentricity.max(rng.rayleigh(0.1).min(room));
        }
    }
    bodies.sort_by(|a, b| a.orbit.semi_major_au.total_cmp(&b.orbit.semi_major_au));
    // Neighbours now too close or crossing: the lighter one is lost.
    while let Some(i) = (1..bodies.len()).find(|&i| {
        let (inner, outer) = (&bodies[i - 1], &bodies[i]);
        !stable(
            inner,
            outer.orbit.semi_major_au,
            outer.orbit.eccentricity,
            outer.formation_mass_earth,
            star,
        )
    }) {
        let (heavier, lighter) =
            if bodies[i - 1].formation_mass_earth < bodies[i].formation_mass_earth {
                (i, i - 1)
            } else {
                (i - 1, i)
            };
        let lost = bodies.remove(lighter);
        let into = &mut bodies[if heavier > lighter {
            heavier - 1
        } else {
            heavier
        }];
        let cap = MAX_MASS_RATIO * star / EARTH_MASS_SOLAR;
        if collides(into, star) && into.formation_mass_earth + lost.formation_mass_earth <= cap {
            merge(into, &lost);
            let a = into.orbit.semi_major_au;
            let room = (1.0 - formed.inner_au / a)
                .min(limit_au * (1.0 - 1e-9) / a - 1.0)
                .clamp(0.0, 0.8);
            into.orbit.eccentricity = into.orbit.eccentricity.min(room);
        }
    }
    // A resonance is with the next planet in; it holds only if that
    // neighbour is still the one it formed beside.
    for i in 0..bodies.len() {
        let inner_now = i.checked_sub(1).map(|j| bodies[j].formation_distance_au);
        let at = original
            .iter()
            .position(|&d| d == bodies[i].formation_distance_au);
        let inner_then = at.and_then(|k| k.checked_sub(1)).map(|k| original[k]);
        if inner_now != inner_then {
            bodies[i].resonance = None;
        }
    }
}

/// Whether a close encounter with this planet ends in a collision rather
/// than an ejection: true where its escape speed is under its orbital speed,
/// a Safronov number under one (Ford and Rasio 2008; Petrovich et al. 2014).
/// Close in, unstable planets merge; far out, they are thrown out.
fn collides(body: &Body, star: f64) -> bool {
    let escape = 2.0 * body.formation_mass_earth * EARTH_MASS_SOLAR
        / (body.radius_km * 1_000.0 / crate::units::AU_METRES);
    let orbital = star / body.orbit.semi_major_au;
    escape < 2.0 * orbital
}

/// Two planets that collide become one, with both budgets. The orbit is the
/// heavier planet's, with eccentricity averaged by mass.
fn merge(into: &mut Body, lost: &Body) {
    use super::composition::Reservoir;
    let add = |reservoir| {
        into.budget
            .reservoir(reservoir)
            .checked_add(lost.budget.reservoir(reservoir))
            .expect("merged inventories")
    };
    into.budget = Budget::new(
        into.budget
            .source()
            .checked_add(lost.budget.source())
            .expect("merged source"),
        add(Reservoir::Interior),
        add(Reservoir::CondensedVolatiles),
        add(Reservoir::Gas),
    )
    .expect("merged budget");
    let total = into.formation_mass_earth + lost.formation_mass_earth;
    into.orbit.eccentricity = (into.orbit.eccentricity * into.formation_mass_earth
        + lost.orbit.eccentricity * lost.formation_mass_earth)
        / total;
    into.mass_earth += lost.mass_earth;
    into.formation_mass_earth = total;
    into.resonance = None;
    into.mergers = into.mergers.saturating_add(1 + lost.mergers);
}

/// Rotation and axial tilt, after the Solar System and exoplanet tidal theory.
///
/// - Tides lock close-in planets within a few billion years. The locking distance
///   grows as the cube root of the star's mass (Gladman et al. 1996), which is why
///   planets in red dwarfs' habitable zones are locked and Earth is not.
/// - Just beyond it, tides still slow rotation: eccentric orbits settle into a 3:2
///   spin-orbit resonance like Mercury, circular ones spin slowly either way like Venus.
/// - Free planets keep their birth spin: about a day for rocky worlds, ten to twenty
///   hours for giants. Giant impacts leave some tilted far over, like Uranus.
/// - None turns so fast that it would be flatter than `shape::MAX_FLATTENING`.
fn planet_spin(rng: &mut Rng, body: &Body, star_mass: f64) -> Spin {
    let orbit = &body.orbit;
    let gas = body.physical().h_he_mass_fraction;
    let envelope = (gas / 0.5).clamp(0.0, 1.0);
    let small = ((0.02 - body.mass_earth) / 0.02).clamp(0.0, 1.0);
    let orbital_hours = period_seconds(orbit, star_mass) / 3_600.0;
    let a = orbit.semi_major_au;
    let reach = star_mass.cbrt();
    let lock = (0.3 - 0.2 * envelope) * (1.0 - small) * reach;
    let isotropic = |rng: &mut Rng| (1.0 - 2.0 * rng.unit()).acos();
    let (period_hours, tilt, locked) = if a < lock {
        (orbital_hours, rng.rayleigh(0.5_f64.to_radians()), true)
    } else if gas < 0.1 && a < 2.5 * lock {
        if orbit.eccentricity > 0.1 {
            (
                orbital_hours * 2.0 / 3.0,
                rng.rayleigh(0.5_f64.to_radians()),
                false,
            )
        } else {
            let tilt = rng.rayleigh(3_f64.to_radians());
            let tilt = if rng.chance(0.5) { PI - tilt } else { tilt };
            (rng.log_range(1_000.0, 6_000.0), tilt, false)
        }
    } else {
        let hours = rng.log_range(
            10.0 - envelope - 6.0 * small,
            60.0 - 45.0 * envelope + 340.0 * small,
        );
        let tilt = if rng.chance((0.75 + 0.1 * envelope) * (1.0 - small)) {
            rng.rayleigh((22.0 - 4.0 * envelope).to_radians())
        } else {
            isotropic(rng)
        };
        let fastest = crate::system::shape::fastest_planet_hours(
            body.physical().inertia_factor,
            body.mass_earth,
            body.radius_km,
        );
        (hours.max(fastest), tilt, false)
    };
    Spin {
        period_hours,
        tilt_rad: tilt.min(PI),
        azimuth_rad: rng.range(0.0, TAU),
        phase_rad: rng.range(0.0, TAU),
        locked,
    }
}

#[cfg(test)]
mod tests;
