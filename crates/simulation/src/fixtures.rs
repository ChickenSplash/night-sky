//! Real generated systems near home for tests, here and in the client.
//!
//! Each fixture is chosen by property, with a pinned ID as a cache: the pin is
//! used while it still has the property, so tests stay fast and stable. When
//! generation changes and a pin no longer fits, the fixture searches the stars
//! round home for the first that does and says which, so the pin can be
//! updated (`cargo test -p space-simulation fixtures -- --nocapture`).

use crate::galaxy::GalaxyModel;
use crate::galaxy::cells::{Cell, Sky};
use crate::system::generated_system;
use space_shared::StarSystem;
use std::sync::OnceLock;

struct Fixture {
    name: &'static str,
    pinned: &'static str,
    wants: fn(&StarSystem) -> bool,
}

/// A single star with several planets.
const SINGLE: Fixture = Fixture {
    name: "single",
    pinned: "g3c020000008a.2.4",
    wants: |s| s.stars.len() == 1 && s.planets.len() >= 4,
};

/// A multiple system whose planets orbit more than one host.
const MULTIPLE: Fixture = Fixture {
    name: "multiple",
    pinned: "g78040000011.2.7",
    wants: |s| {
        let mut hosts: Vec<&str> = s.planets.iter().map(|p| p.host.as_str()).collect();
        hosts.dedup();
        s.stars.len() >= 2 && hosts.len() >= 2 && s.planets.len() >= 3
    },
};

/// A single star with planets with air, and an airless planet with room
/// round it for a ship's orbit.
const AIRLESS: Fixture = Fixture {
    name: "airless",
    pinned: "g1e01000000.2.212",
    wants: |s| {
        let air = |p: &space_shared::Planet| p.environment.as_ref().map(|e| e.atmosphere.is_some());
        s.stars.len() == 1
            && airless_planet(s).is_some()
            && s.planets.iter().any(|p| air(p) == Some(true))
    },
};

/// The first airless planet of `system` whose Hill sphere is at least 50
/// times its radius, so a low orbit round it is undisturbed by its star.
pub fn airless_planet(system: &StarSystem) -> Option<&space_shared::Planet> {
    system.planets.iter().find(|p| {
        p.environment
            .as_ref()
            .is_some_and(|e| e.atmosphere.is_none())
            && crate::craft::planet_reach_m(system, p) > 50.0 * p.radius_km * 1000.0
    })
}

/// A generated system by its star's ID, placed relative to home.
pub fn system(id: &str) -> Option<StarSystem> {
    let home = GalaxyModel::milky_way().home_pc;
    let star = Sky::default().star(id)?;
    let position_ly = std::array::from_fn(|axis| {
        (star.position_pc[axis] - home[axis]) * crate::galaxy::PC_METRES / crate::LY_METRES
    });
    generated_system(id, position_ly)
}

/// Stars in the home cells of the brighter tiers, nearest home first.
fn candidates() -> impl Iterator<Item = String> {
    let home = GalaxyModel::milky_way().home_pc;
    let mut sky = Sky::default();
    let mut stars = Vec::new();
    for level in 10..=16 {
        let cell = Cell::containing(level, home).expect("galactic home");
        let count = sky.tier_counts(cell)[level];
        for ordinal in 0..count.min(2_000) {
            if let Some(star) = sky.cell_star_at(cell, ordinal) {
                let gap: f64 = (0..3)
                    .map(|a| (star.position_pc[a] - home[a]).powi(2))
                    .sum();
                stars.push((gap, star.id));
            }
        }
    }
    stars.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    stars.into_iter().map(|(_, id)| id)
}

fn find(fixture: &Fixture) -> StarSystem {
    if let Some(system) = system(fixture.pinned).filter(fixture.wants) {
        return system;
    }
    let system = candidates()
        .filter_map(|id| system(&id))
        .find(fixture.wants)
        .unwrap_or_else(|| panic!("no {} fixture near home", fixture.name));
    eprintln!(
        "fixture {}: pin {:?} no longer fits; using {:?}",
        fixture.name, fixture.pinned, system.id
    );
    system
}

fn cached(cell: &'static OnceLock<StarSystem>, fixture: &Fixture) -> StarSystem {
    cell.get_or_init(|| find(fixture)).clone()
}

/// A single star with several planets.
pub fn single() -> StarSystem {
    static CELL: OnceLock<StarSystem> = OnceLock::new();
    cached(&CELL, &SINGLE)
}

/// A multiple system with planets round more than one host.
pub fn multiple() -> StarSystem {
    static CELL: OnceLock<StarSystem> = OnceLock::new();
    cached(&CELL, &MULTIPLE)
}

/// A single star with an airless planet and planets with air.
pub fn airless() -> StarSystem {
    static CELL: OnceLock<StarSystem> = OnceLock::new();
    cached(&CELL, &AIRLESS)
}

/// IDs of the `count` stars nearest home, for samples of real systems.
pub fn nearest(count: usize) -> Vec<String> {
    candidates().take(count).collect()
}

/// The nearest multiple systems to home, for checks that want several.
pub fn multiples() -> Vec<StarSystem> {
    static CELL: OnceLock<Vec<StarSystem>> = OnceLock::new();
    CELL.get_or_init(|| {
        candidates()
            .filter_map(|id| system(&id))
            .filter(|s| s.stars.len() >= 2)
            .take(6)
            .collect()
    })
    .clone()
}

/// Every distinct fixture system.
pub fn all() -> Vec<StarSystem> {
    let mut systems = vec![single(), multiple(), airless()];
    systems.sort_by(|a, b| a.id.cmp(&b.id));
    systems.dedup_by(|a, b| a.id == b.id);
    systems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixtures_are_pinned_and_fit() {
        for fixture in [SINGLE, MULTIPLE, AIRLESS] {
            let system = system(fixture.pinned)
                .unwrap_or_else(|| panic!("{} pin {:?} is no star", fixture.name, fixture.pinned));
            assert!(
                (fixture.wants)(&system),
                "{} pin {:?} no longer fits; run the fixtures to find a new one",
                fixture.name,
                fixture.pinned
            );
        }
    }

    #[test]
    #[ignore = "finds new pins after generation changes"]
    fn find_fixture_pins() {
        for fixture in [SINGLE, MULTIPLE, AIRLESS] {
            let system = candidates()
                .filter_map(|id| system(&id))
                .find(fixture.wants)
                .unwrap();
            println!(
                "{}: {:?} ({} stars, {} planets, {:.1} ly from home)",
                fixture.name,
                system.id,
                system.stars.len(),
                system.planets.len(),
                system.position_ly.iter().map(|d| d * d).sum::<f64>().sqrt()
            );
        }
    }
}
