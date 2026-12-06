//! Galactic stars sorted into brightness tiers, so a streamed sky can load bright
//! stars from far away and faint ones only nearby.
//!
//! - Tier `t` holds stars no brighter than `tier_limit(t)`, four times dimmer per
//!   tier, exactly: every star, white dwarfs included, falls in its band.
//! - Each tier's stars are drawn directly, not by drawing stars until one fits:
//!   birth mass, age and metallicity come from the same distributions as
//!   `galactic_star`, restricted to the tier. The mix over all tiers matches it.
//! - A star's light changes as it ages, sharply in short phases, so a tier is
//!   a region of a plane of birth mass and position along the star's track
//!   (`Plane`), with white-dwarf cooling ages after a track's end: cells
//!   weighted by the stars born in them whose light falls in the tier, then a
//!   point inside a cell, rejected if its light leaves the band. `rejections`
//!   counts how often that happens.

use crate::galaxy::cells::StarKey;
use crate::galaxy::{COMPONENTS, Component};
use crate::seed::Rng;
use crate::star::multiple::{self, Bodies};
use crate::star::{self, Formation, IMF_RANGE, Origin, imf_cumulative, imf_inverse, tracks};
use space_shared::{Barycentre, Star};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

pub const TIERS: usize = 20;
/// Tier 0 holds stars up to 4^12 (about 17 million) solar luminosities, above
/// the heaviest main-sequence stars.
const TOP: i32 = 12;

/// Brightest a star of this tier can be, in solar luminosities.
pub fn tier_limit(tier: usize) -> f64 {
    4f64.powi(TOP - tier as i32)
}

/// Faintest apparent magnitude of the streamed sky by default.
pub const VISIBLE_MAGNITUDE: f64 = 6.5;
const SUN_ABSOLUTE_MAGNITUDE: f64 = 4.83;

/// Brightness relative to magnitude 0 of one solar luminosity at one parsec.
/// A star's is `luminosity / distance_pc²` times this.
pub fn flux_per_luminosity() -> f64 {
    10f64.powf(-0.4 * (SUN_ABSOLUTE_MAGNITUDE - 5.0))
}

/// Squared parsecs per solar luminosity at which a star fades to `magnitude`.
/// A star is visible when `distance_pc² <= luminosity * this`: no logarithm
/// per star.
pub fn reach_sq_per_luminosity(magnitude: f64) -> f64 {
    flux_per_luminosity() * 10f64.powf(0.4 * magnitude)
}

/// Distance at which the brightest star of a tier fades to this apparent
/// magnitude. Each tier reaches half as far as the one above it.
pub fn reach_pc(tier: usize, magnitude: f64) -> f64 {
    (tier_limit(tier) * reach_sq_per_luminosity(magnitude)).sqrt()
}

/// Tier of a star this bright.
pub fn tier_of(luminosity: f64) -> usize {
    let tier = (f64::from(TOP) - luminosity.log(4.0)).floor();
    tier.clamp(0.0, (TIERS - 1) as f64) as usize
}

/// Share of a component's stars in each tier.
pub fn tier_shares(component: Component) -> [f64; TIERS] {
    let tiers = &census(component).tiers;
    std::array::from_fn(|t| tiers[t].weight)
}

/// Birth-mass bins of the plane, log-spaced over the IMF.
const PLANE_MASSES: usize = 320;
/// Masses per bin the lattice tests.
const PLANE_SUB: usize = 4;
/// Track points per plane column.
const POINTS_PER_COLUMN: usize = 3;
/// White-dwarf cooling columns: the first from 0 to the youngest age, the
/// rest log-spaced to the oldest component's 13 billion years.
const COOL_COLUMNS: usize = 48;
const COOL_YOUNGEST_GYR: f64 = 1e-6;
const COOL_OLDEST_GYR: f64 = 13.0;
/// Cooling sub-ages per column the lattice tests.
const COOL_SUB: usize = 3;
/// No tier: brighter than the top tier allows, or no star at all.
const OFF: u8 = u8::MAX;

/// The plane's columns and mass bins, shared by every component.
struct Grid {
    masses: Vec<f64>,
    /// Columns along a star's track; the cooling columns follow.
    track_columns: usize,
    points: usize,
    /// Cooling-age edges of the cooling columns, in billions of years.
    cooling: Vec<f64>,
}

impl Grid {
    fn columns(&self) -> usize {
        self.track_columns + COOL_COLUMNS
    }

    /// Track points (first, last) a track column spans.
    fn span(&self, column: usize) -> (usize, usize) {
        let first = column * POINTS_PER_COLUMN;
        (first, (first + POINTS_PER_COLUMN).min(self.points - 1))
    }
}

fn grid() -> &'static Grid {
    static GRID: OnceLock<Grid> = OnceLock::new();
    GRID.get_or_init(|| {
        let (low, high) = IMF_RANGE;
        let masses = (0..=PLANE_MASSES)
            .map(|i| low * (high / low).powf(i as f64 / PLANE_MASSES as f64))
            .collect();
        let points = tracks::points();
        let cooling = std::iter::once(0.0)
            .chain((0..COOL_COLUMNS).map(|i| {
                COOL_YOUNGEST_GYR
                    * (COOL_OLDEST_GYR / COOL_YOUNGEST_GYR)
                        .powf(i as f64 / (COOL_COLUMNS - 1) as f64)
            }))
            .collect();
        Grid {
            masses,
            track_columns: (points - 1).div_ceil(POINTS_PER_COLUMN),
            points,
            cooling,
        }
    })
}

/// The tier of a star this bright, or `None` above the top tier: the
/// heaviest stars, which the top tier does not stream far enough to show.
fn tier_of_light(point: &tracks::Point) -> Option<usize> {
    (point.luminosity <= tier_limit(0)).then(|| tier_of_log(point.log_luminosity))
}

/// `tier_of` from log10 of the luminosity.
fn tier_of_log(log_luminosity: f64) -> usize {
    let tier = (f64::from(TOP) - log_luminosity / 4f64.log10()).floor();
    tier.clamp(0.0, (TIERS - 1) as f64) as usize
}

/// One component's view of the plane: per cell (mass-major), samples of its
/// stars, each the share of the component's stars born in a span of ages at
/// one mass, and the tier of their light there, or `OFF`.
struct Lattice {
    cells: Vec<Vec<(f32, u8)>>,
}

impl Lattice {
    fn new(c: Component) -> Self {
        let grid = grid();
        // The tiers are measured at the component's typical metallicity; a
        // star's own scatter is left to rejection.
        let feh = crate::system::metallicity_from(c, 4.5, 0.0);
        let mut cells = Vec::with_capacity(PLANE_MASSES * grid.columns());
        for mi in 0..PLANE_MASSES {
            let (m0, m1) = (grid.masses[mi], grid.masses[mi + 1]);
            let masses: [f64; PLANE_SUB] =
                std::array::from_fn(|i| m0 * (m1 / m0).powf((i as f64 + 0.5) / PLANE_SUB as f64));
            for column in 0..grid.columns() {
                let mut samples = Vec::new();
                for &mass in &masses {
                    if column < grid.track_columns {
                        let (first, last) = grid.span(column);
                        for k in first..last {
                            let (Some((a0, _)), Some((a1, _))) = (
                                tracks::at_point(mass, feh, k as f64),
                                tracks::at_point(mass, feh, (k + 1) as f64),
                            ) else {
                                continue;
                            };
                            let (young, old) = (10f64.powf(a0), 10f64.powf(a1));
                            let share = c.age_cdf(old) - c.age_cdf(young);
                            if share <= 0.0 {
                                continue;
                            }
                            let tier = typical_tier(c, mass, feh, young, old);
                            samples.push(((share / PLANE_SUB as f64) as f32, tier));
                        }
                    } else if tracks::end(mass, feh) == tracks::End::WhiteDwarf {
                        let life = tracks::life_gyr(mass, feh);
                        let edge = column - grid.track_columns;
                        let (lo, hi) = (grid.cooling[edge], grid.cooling[edge + 1]);
                        for j in 0..COOL_SUB {
                            let (u0, u1) =
                                (j as f64 / COOL_SUB as f64, (j + 1) as f64 / COOL_SUB as f64);
                            let at = |u: f64| {
                                if lo > 0.0 {
                                    lo * (hi / lo).powf(u)
                                } else {
                                    hi * u
                                }
                            };
                            let (c0, c1) = (at(u0), at(u1));
                            let share = c.age_cdf(life + c1) - c.age_cdf(life + c0);
                            if share <= 0.0 {
                                continue;
                            }
                            let tier = typical_tier(c, mass, feh, life + c0, life + c1);
                            samples.push(((share / PLANE_SUB as f64) as f32, tier));
                        }
                    }
                }
                cells.push(samples);
            }
        }
        Self { cells }
    }
}

/// The tier of a component's stars of this mass born in an age window, at
/// their median age there: a burst may cover only part of the window, and
/// the median falls inside it. Judged by the same lookup a draw uses.
fn typical_tier(c: Component, mass: f64, feh: f64, young: f64, old: f64) -> u8 {
    let (c0, c1) = (c.age_cdf(young), c.age_cdf(old));
    let age = c.age_at(0.5 * (c0 + c1), young, old);
    match tracks::state(mass, feh, age) {
        tracks::State::Star(point) | tracks::State::WhiteDwarf { point, .. } => {
            tier_of_light(&point).map_or(OFF, |t| t as u8)
        }
        tracks::State::Remnant => OFF,
    }
}

/// Stars in one tier of one component: the plane's cells they can be in, with
/// the running total of stars up to each, in the units of `imf_cumulative`.
struct Plane {
    cells: Vec<u32>,
    cumulative: Vec<f64>,
}

/// A star drawn for a tier: birth mass, age, metallicity and what it is.
#[derive(Clone, Copy)]
struct Drawn {
    mass: f64,
    age: f64,
    metallicity: f64,
    state: tracks::State,
}

impl Drawn {
    fn point(&self) -> tracks::Point {
        match self.state {
            tracks::State::Star(point) | tracks::State::WhiteDwarf { point, .. } => point,
            tracks::State::Remnant => unreachable!("a tier holds stars"),
        }
    }

    fn origin(&self, component: Component) -> Origin {
        Origin {
            stage: star::stage_of(self.point().phase, self.mass),
            birth_mass: self.mass,
            age_gyr: self.age,
            metallicity: self.metallicity,
            component,
        }
    }
}

impl Plane {
    fn new(lattice: &Lattice, tier: usize) -> Option<Self> {
        let grid = grid();
        let (mut cells, mut cumulative, mut total) = (Vec::new(), Vec::new(), 0.0);
        for (index, samples) in lattice.cells.iter().enumerate() {
            let mi = index / grid.columns();
            let born = imf_cumulative(grid.masses[mi + 1]) - imf_cumulative(grid.masses[mi]);
            let weight: f64 = samples
                .iter()
                .filter(|&&(_, t)| usize::from(t) == tier)
                .map(|&(share, _)| f64::from(share))
                .sum::<f64>()
                * born;
            if weight > 0.0 {
                total += weight;
                cells.push(index as u32);
                cumulative.push(total);
            }
        }
        (total > 0.0).then_some(Self { cells, cumulative })
    }

    fn total(&self) -> f64 {
        self.cumulative.last().copied().unwrap_or(0.0)
    }

    /// The ages, in billions of years, at which a star of this mass and
    /// metallicity is in a column, if the component has stars then.
    fn window(
        &self,
        grid: &Grid,
        column: usize,
        mass: f64,
        metallicity: f64,
        c: Component,
    ) -> Option<(f64, f64)> {
        let (young, old) = if column < grid.track_columns {
            let (first, end) = grid.span(column);
            let (a0, _) = tracks::at_point(mass, metallicity, first as f64)?;
            let (a1, _) = tracks::at_point(mass, metallicity, end as f64)?;
            (10f64.powf(a0), 10f64.powf(a1))
        } else if tracks::end(mass, metallicity) == tracks::End::WhiteDwarf {
            let life = tracks::life_gyr(mass, metallicity);
            let edge = column - grid.track_columns;
            (life + grid.cooling[edge], life + grid.cooling[edge + 1])
        } else {
            return None;
        };
        (c.age_cdf(old) > c.age_cdf(young)).then_some((young, old))
    }

    /// A star in the tier: its birth mass, age and metallicity drawn together,
    /// so a metallicity no star of the tier can have is drawn again.
    fn sample(&self, rng: &mut Rng, c: Component, tier: usize) -> Drawn {
        let grid = grid();
        let mut rejected = 0;
        let mut last = None;
        // A cell the band only clips may hold few points in it: after a few
        // misses, draw another cell rather than leave the band.
        for _ in 0..64 {
            let target = rng.unit() * self.total();
            let index = self
                .cumulative
                .partition_point(|&w| w <= target)
                .min(self.cells.len() - 1);
            let cell = self.cells[index] as usize;
            let (mi, column) = (cell / grid.columns(), cell % grid.columns());
            let born = (
                imf_cumulative(grid.masses[mi]),
                imf_cumulative(grid.masses[mi + 1]),
            );
            for _ in 0..16 {
                let mass = imf_inverse(born.0 + rng.unit() * (born.1 - born.0));
                let deviate = rng.normal();
                rejected += 1;
                // Where the cell's ages lie for this star: first at its
                // metallicity for a typical age, then at the metallicity for
                // the age found there, and the age is drawn again inside that
                // window, so the star is where the cell says even in a phase
                // a few thousand years long.
                let guess = crate::system::metallicity_from(c, 4.5, deviate);
                let Some(first) = self.window(grid, column, mass, guess, c) else {
                    continue;
                };
                let metallicity = crate::system::metallicity_from(
                    c,
                    c.age_between(rng, first.0, first.1),
                    deviate,
                );
                let Some((young, old)) = self.window(grid, column, mass, metallicity, c) else {
                    continue;
                };
                let age = c.age_between(rng, young, old);
                let state = tracks::state(mass, metallicity, age);
                let drawn = Drawn {
                    mass,
                    age,
                    metallicity,
                    state,
                };
                if matches!(state, tracks::State::Remnant) {
                    continue;
                }
                if tier_of_light(&drawn.point()) == Some(tier) {
                    REJECTIONS.add(1, rejected - 1);
                    return drawn;
                }
                last = Some(drawn);
            }
        }
        REJECTIONS.add(1, rejected);
        last.unwrap_or_else(|| fallback(c))
    }
}

/// A red dwarf, for a tier no star of the component can be in.
fn fallback(c: Component) -> Drawn {
    let (mass, age) = (0.2, 5.0);
    let metallicity = crate::system::metallicity_from(c, age, 0.0);
    Drawn {
        mass,
        age,
        metallicity,
        state: tracks::state(mass, metallicity, age),
    }
}

/// Draws and rejections, striped across threads so streaming threads do not
/// contend for one counter.
struct Striped {
    slots: [Slot; 16],
}

#[repr(align(64))]
struct Slot {
    draws: AtomicU64,
    rejected: AtomicU64,
}

impl Striped {
    fn add(&self, draws: u64, rejected: u64) {
        thread_local! {
            static SLOT: usize = {
                static NEXT: AtomicU64 = AtomicU64::new(0);
                (NEXT.fetch_add(1, Ordering::Relaxed) % 16) as usize
            };
        }
        let slot = &self.slots[SLOT.with(|s| *s)];
        slot.draws.fetch_add(draws, Ordering::Relaxed);
        if rejected > 0 {
            slot.rejected.fetch_add(rejected, Ordering::Relaxed);
        }
    }
}

static REJECTIONS: Striped = Striped {
    slots: [const {
        Slot {
            draws: AtomicU64::new(0),
            rejected: AtomicU64::new(0),
        }
    }; 16],
};

/// Stars drawn since start-up, and points rejected on the way for leaving
/// their tier's band. Their ratio shows how well the plane's cells fit the
/// bands.
pub fn rejections() -> (u64, u64) {
    REJECTIONS.slots.iter().fold((0, 0), |(d, r), slot| {
        (
            d + slot.draws.load(Ordering::Relaxed),
            r + slot.rejected.load(Ordering::Relaxed),
        )
    })
}

struct Tier {
    /// Share of the component's stars in this tier.
    weight: f64,
    plane: Option<Plane>,
}

struct Census {
    tiers: [Tier; TIERS],
}

fn census(component: Component) -> &'static Census {
    static CENSUS: [OnceLock<Census>; COMPONENTS] = [const { OnceLock::new() }; COMPONENTS];
    CENSUS[component.index()].get_or_init(|| build(component))
}

fn build(c: Component) -> Census {
    let lattice = Lattice::new(c);
    let mut tiers: [Tier; TIERS] = std::array::from_fn(|t| {
        let plane = Plane::new(&lattice, t);
        Tier {
            weight: plane.as_ref().map_or(0.0, Plane::total),
            plane,
        }
    });
    // Neutron stars and black holes are not stars: share among the rest.
    let stars: f64 = tiers.iter().map(|t| t.weight).sum();
    for tier in &mut tiers {
        tier.weight /= stars;
    }
    Census { tiers }
}

/// A star of this component and tier, from its own ID.
pub(crate) fn tiered_formation(id: &str, component: Component, tier: usize) -> Formation {
    tiered(id, component, tier).0
}

/// A tiered star, its origin, and its two draw sequences so far: `{id}:tier`
/// for what sets its light, and `{id}:star` for the rest.
pub(crate) fn tiered(id: &str, component: Component, tier: usize) -> (Formation, Origin, Rng, Rng) {
    let mut draw = Rng::new(&format!("{id}:tier"));
    let mut rng = Rng::new(&format!("{id}:star"));
    let drawn = tiered_shape(&mut draw, component, tier);
    let formed = star::build(
        id,
        &mut rng,
        drawn.mass,
        drawn.metallicity,
        drawn.age,
        drawn.state,
    );
    (formed, drawn.origin(component), draw, rng)
}

/// A tiered star's whole system.
pub(crate) fn tiered_bodies(id: &str, component: Component, tier: usize) -> Bodies {
    let (formed, origin, mut draw, mut rng) = tiered(id, component, tier);
    multiple::assemble(id, formed, origin, &mut draw, Some(&mut rng))
}

/// The stars of a tiered system, primary first, and its pairs, without its
/// planets.
pub fn tiered_stars(id: &str, component: Component, tier: usize) -> (Vec<Star>, Vec<Barycentre>) {
    let (formed, origin, mut draw, mut rng) = tiered(id, component, tier);
    multiple::stars_only(id, formed, origin, &mut draw, Some(&mut rng))
}

/// What a streamed point needs of the system `tiered_bodies` makes for a key.
pub(crate) struct TieredLight {
    /// All its stars together, solar.
    pub luminosity: f64,
    /// The primary's temperature (K) and radius (solar).
    pub kelvin: f64,
    pub radius: f64,
    /// Widest any two of its stars get, in AU; zero for a single star.
    pub separation_au: f64,
}

/// A tiered system's light and size, without building the rest of it.
pub(crate) fn tiered_light(key: StarKey, component: Component, tier: usize) -> TieredLight {
    let mut draw = key.rng(":tier");
    let drawn = tiered_shape(&mut draw, component, tier);
    let point = drawn.point();
    let primary = multiple::Primary {
        origin: drawn.origin(component),
        mass_solar: point.mass,
        luminosity: point.luminosity,
        radius_solar: point.radius,
    };
    let (companions, separation_au) = multiple::companion_light(&mut draw, &primary);
    TieredLight {
        luminosity: point.luminosity + companions,
        kelvin: point.kelvin,
        radius: point.radius,
        separation_au,
    }
}

/// What `tiered_formation` draws from `{id}:tier`: the star's birth mass, age
/// and metallicity. The rest comes from `{id}:star`.
fn tiered_shape(draw: &mut Rng, component: Component, tier: usize) -> Drawn {
    let row = &census(component).tiers[tier.min(TIERS - 1)];
    match &row.plane {
        Some(plane) => plane.sample(draw, component, tier.min(TIERS - 1)),
        // Only reached for a tier without stars of this component.
        None => fallback(component),
    }
}

/// A star of this component and tier.
pub fn tiered_star(id: &str, component: Component, tier: usize) -> Star {
    tiered_formation(id, component, tier).star
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::galactic_star;

    #[test]
    fn tiers_are_bands_four_times_apart() {
        assert_eq!(tier_of(tier_limit(3)), 3);
        assert_eq!(tier_of(tier_limit(3) * 0.99), 3);
        assert_eq!(tier_of(tier_limit(3) * 1.01), 2);
        assert_eq!(tier_of(1.0), 12);
        assert_eq!(tier_of(1e-9), TIERS - 1);
        for component in Component::ALL {
            let shares = tier_shares(component);
            assert!((shares.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        }
        // Old populations have no bright tiers left; young arms do.
        let bright = |c| tier_shares(c)[..5].iter().sum::<f64>();
        assert_eq!(bright(Component::Halo), 0.0);
        assert!(bright(Component::Arms) > 1e-6);
    }

    #[test]
    fn reach_matches_the_distance_modulus() {
        // The Sun is at its absolute magnitude from ten parsecs.
        assert!((reach_sq_per_luminosity(SUN_ABSOLUTE_MAGNITUDE) - 100.0).abs() < 1e-9);
        for (luminosity, distance_pc) in [(1.0, 5.0), (40.0, 90.0), (1e-3, 0.7)] {
            let magnitude: f64 = SUN_ABSOLUTE_MAGNITUDE - 2.5 * f64::log10(luminosity)
                + 5.0 * f64::log10(distance_pc)
                - 5.0;
            let squared = distance_pc * distance_pc;
            assert!((luminosity * reach_sq_per_luminosity(magnitude) / squared - 1.0).abs() < 1e-9);
            let flux = flux_per_luminosity() * luminosity / squared;
            assert!((flux / 10f64.powf(-0.4 * magnitude) - 1.0).abs() < 1e-9);
        }
        assert!((reach_pc(tier_of(1.0), SUN_ABSOLUTE_MAGNITUDE) - 10.0).abs() < 1e-9);
    }

    #[test]
    fn tiered_stars_stay_in_their_band() {
        for component in Component::ALL {
            let shares = tier_shares(component);
            for tier in (0..TIERS).filter(|&t| shares[t] > 0.0) {
                for i in 0..200 {
                    let star = tiered_star(&format!("band:{i}"), component, tier);
                    let light = star.luminosity_solar;
                    assert!(
                        light <= tier_limit(tier) * 1.001,
                        "{component:?} tier {tier}: {star:?}"
                    );
                    // White dwarfs may be up to twice dimmer than their band.
                    let floor = if tier + 1 == TIERS {
                        0.0
                    } else if star.kind == "White dwarf" {
                        tier_limit(tier + 1) / 2.0
                    } else {
                        tier_limit(tier + 1) * 0.999
                    };
                    assert!(light > floor, "{component:?} tier {tier}: {star:?}");
                }
            }
        }
    }

    #[test]
    fn companions_add_at_most_a_tier_of_light() {
        let mut brighter = 0;
        for component in [Component::ThinDisc, Component::Halo, Component::Arms] {
            let shares = tier_shares(component);
            for tier in (0..TIERS).filter(|&t| shares[t] > 0.0) {
                for i in 0..200 {
                    let id = format!("band:{i}");
                    let bodies = tiered_bodies(&id, component, tier);
                    let light: f64 = bodies.stars.iter().map(|s| s.luminosity_solar).sum();
                    assert!(light < 4.0 * bodies.stars[0].luminosity_solar);
                    brighter += usize::from(light > tier_limit(tier));
                }
            }
        }
        assert!(brighter > 0);
    }

    type Test<'a> = (&'a str, &'a dyn Fn(&Star) -> bool);

    /// Shares of each kind among stars drawn tier by tier.
    fn tiered_census(component: Component, count: usize) -> Vec<Star> {
        let shares = tier_shares(component);
        let mut rng = Rng::new("census");
        (0..count)
            .map(|i| {
                let mut roll = rng.unit();
                let tier = (0..TIERS)
                    .find(|&t| {
                        roll -= shares[t];
                        roll < 0.0
                    })
                    .unwrap_or(TIERS - 1);
                tiered_star(&format!("mix:{i}"), component, tier)
            })
            .collect()
    }

    #[test]
    fn tiers_together_match_the_galactic_mix() {
        for component in [Component::ThinDisc, Component::Halo, Component::Arms] {
            let tiered = tiered_census(component, 40_000);
            let direct: Vec<Star> = (0..40_000)
                .map(|i| galactic_star(&format!("mix:{i}"), component))
                .collect();
            let share = |stars: &[Star], test: &dyn Fn(&Star) -> bool| {
                stars.iter().filter(|s| test(s)).count() as f64 / stars.len() as f64
            };
            let tests: [Test; 5] = [
                ("red dwarfs", &|s| s.kind == "Red dwarf"),
                ("orange dwarfs", &|s| s.kind == "Orange dwarf"),
                ("white dwarfs", &|s| s.kind == "White dwarf"),
                ("giants", &|s| s.kind.contains("giant")),
                ("sun-like", &|s| s.luminosity_solar > 0.5),
            ];
            for (name, test) in tests {
                let (a, b) = (share(&tiered, test), share(&direct, test));
                // Within about four standard errors.
                let error = 4.0 * (b.max(1e-4) / 40_000.0).sqrt() + 1e-4;
                assert!((a - b).abs() < error, "{component:?} {name}: {a} vs {b}");
            }
            let light = |stars: &[Star]| {
                stars.iter().map(|s| s.luminosity_solar.ln()).sum::<f64>() / stars.len() as f64
            };
            assert!(
                (light(&tiered) - light(&direct)).abs() < 0.05,
                "{component:?}"
            );
        }
    }
}
