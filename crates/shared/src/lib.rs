use serde::{Deserialize, Serialize};

mod atmosphere;
mod composition;
mod planet_result;
pub use atmosphere::{
    AerosolData, AerosolKind, AtmosphereData, AtmosphereReference, GasFraction, PlanetEnvironment,
};
pub use composition::{
    Layer, LayerMaterial, LayeredPlanet, MaterialBudget, ModelFidelity, PhaseAllocation,
    PlanetPhysical, RadiusReference,
};
pub use planet_result::{PhysicalRevision, PlanetResult, ResultProvenance, SurfaceKnowledge};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StarSystem {
    pub id: String,
    pub name: String,
    pub position_ly: [f64; 3],
    /// Every planet, by host and then innermost first.
    pub planets: Vec<Planet>,
    /// Every star; the primary, its brightest, comes first.
    #[serde(default)]
    pub stars: Vec<Star>,
    /// The pairs of a multiple system, innermost first. A single star has
    /// none.
    #[serde(default)]
    pub barycentres: Vec<Barycentre>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Star {
    /// Stable key that seeds the star and its planetary system.
    pub id: String,
    pub page: u32,
    /// Spectral type, such as "G2 V".
    pub spectral: String,
    /// Plain name, such as "Yellow dwarf".
    pub kind: String,
    pub mass_solar: f64,
    pub radius_solar: f64,
    pub luminosity_solar: f64,
    pub temperature_k: f64,
    /// Blackbody colour of the photosphere.
    pub colour: [u8; 3],
    pub spin: Spin,
    /// Letter within a multiple system, such as "B"; empty for a single star.
    #[serde(default)]
    pub component: String,
}

/// Two members of a multiple system orbiting their shared centre of mass. A
/// member is a star or another pair, so triples and quadruples nest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Barycentre {
    /// The system's key, `#`, then the letters of its stars, such as "AB".
    pub id: String,
    pub page: u32,
    /// Letters of the stars it holds, such as "AB".
    pub component: String,
    /// Star or barycentre IDs, heavier first.
    pub members: [String; 2],
    /// Orbit of the second member relative to the first.
    pub orbit: Orbit,
}

/// Rotation about an axis tilted from the orbital plane's pole. A tilt past 90°
/// is retrograde rotation, as for Venus and Uranus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spin {
    pub period_hours: f64,
    pub tilt_rad: f64,
    /// Direction the axis leans towards, around the orbital pole.
    pub azimuth_rad: f64,
    pub phase_rad: f64,
    /// Rotation synchronised with the orbit: one face always towards the star.
    #[serde(default)]
    pub locked: bool,
    /// Turns per orbits in a spin-orbit resonance other than 1:1, such as
    /// Mercury's 3:2.
    #[serde(default)]
    pub resonance: Option<[u32; 2]>,
}

/// A generated planet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Planet {
    /// Stable body ID: its host's ID and orbit index.
    pub id: String,
    /// Catalogue name, such as "TS 78040000-2-854 b".
    pub designation: String,
    /// Page (star system) and orbit index around its host.
    pub page: u32,
    pub orbit_index: u32,
    /// The star or barycentre it orbits.
    #[serde(default)]
    pub host: String,
    pub orbit: Orbit,
    pub radius_km: f64,
    pub mass_earth: f64,
    pub class: String,
    /// Generated physical environment; absent in older or hand-built records.
    #[serde(default)]
    pub environment: Option<PlanetEnvironment>,
    /// C/(M a²), composition-based shape input; absent in legacy records.
    #[serde(default)]
    pub inertia_factor: Option<f64>,
    /// Conserved composition and reference structure; absent means unknown.
    #[serde(default)]
    pub physical: Option<PlanetPhysical>,
    /// Authoritative physical result. Radius, mass, inertia, `physical` and the
    /// generated atmosphere above are projections of it, installed together.
    /// A record without it cannot be validated and is treated as invalid.
    #[serde(default)]
    pub initial_result: Option<PlanetResult>,
    /// Period ratio with the next planet in, outer:inner.
    pub resonance: Option<[u32; 2]>,
    pub spin: Spin,
    /// How it came to be where it is; absent in older or hand-built records.
    #[serde(default)]
    pub history: Option<History>,
}

/// A planet's dynamical history after its disc dispersed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct History {
    /// Semi-major axis where it formed. Far from today's orbit means it
    /// migrated through the disc or was scattered.
    pub formed_au: f64,
    /// Planets that collided with it and merged into it.
    pub mergers: u32,
}

/// Most planets one star or close pair can host.
pub const MAX_PLANETS: u32 = 14;

impl Planet {
    pub fn page(&self) -> u32 {
        self.page
    }
}

impl StarSystem {
    pub fn pages(&self) -> Vec<u32> {
        let mut pages: Vec<_> = self.planets.iter().map(Planet::page).collect();
        pages.sort_unstable();
        pages.dedup();
        if pages.is_empty() {
            pages.push(0);
        }
        pages
    }

    /// The page shown on arrival, without collecting every page.
    pub fn first_page(&self) -> u32 {
        self.planets.iter().map(Planet::page).min().unwrap_or(0)
    }

    /// The page's primary: its brightest star, and the largest.
    pub fn star(&self, page: u32) -> Option<&Star> {
        self.stars.iter().find(|s| s.page == page)
    }

    pub fn stars_on(&self, page: u32) -> impl Iterator<Item = &Star> {
        self.stars.iter().filter(move |s| s.page == page)
    }

    pub fn barycentres_on(&self, page: u32) -> impl Iterator<Item = &Barycentre> {
        self.barycentres.iter().filter(move |b| b.page == page)
    }

    pub fn barycentre(&self, id: &str) -> Option<&Barycentre> {
        self.barycentres.iter().find(|b| b.id == id)
    }

    /// The pair a star or barycentre belongs to, if any.
    pub fn pair_of(&self, page: u32, member: &str) -> Option<&Barycentre> {
        self.barycentres_on(page)
            .find(|b| b.members.iter().any(|m| m == member))
    }

    /// The page's outermost barycentre, or its star when it is single: the
    /// system as a whole.
    pub fn root(&self, page: u32) -> Option<&str> {
        match self.barycentres_on(page).last() {
            Some(root) => Some(&root.id),
            None => self.star(page).map(|s| s.id.as_str()),
        }
    }

    /// Mass of a star or barycentre (all its stars), in solar masses.
    pub fn member_mass(&self, page: u32, id: &str) -> f64 {
        if let Some(pair) = self.barycentres_on(page).find(|b| b.id == id) {
            return pair.members.iter().map(|m| self.member_mass(page, m)).sum();
        }
        self.stars_on(page)
            .find(|s| s.id == id)
            .or_else(|| self.star(page))
            .map_or(1.0, |s| s.mass_solar)
    }

    /// Mass a planet orbits, in solar masses.
    pub fn host_mass(&self, planet: &Planet) -> f64 {
        self.member_mass(planet.page, &planet.host)
    }

    /// Stars and barycentres from the system as a whole down to this member,
    /// outermost first, the member included.
    pub fn lineage(&self, page: u32, member: &str) -> Vec<String> {
        let mut chain = vec![member.to_owned()];
        while let Some(pair) = self.pair_of(page, chain.last().unwrap()) {
            chain.push(pair.id.clone());
        }
        chain.reverse();
        chain
    }

    /// Hosts with planets on a page, in planet order.
    pub fn hosts(&self, page: u32) -> Vec<&str> {
        let mut hosts: Vec<&str> = Vec::new();
        for planet in self.on_page(page) {
            if !hosts.contains(&planet.host.as_str()) {
                hosts.push(&planet.host);
            }
        }
        hosts
    }

    pub fn on_page(&self, page: u32) -> impl Iterator<Item = &Planet> {
        self.planets.iter().filter(move |p| p.page() == page)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Orbit {
    pub semi_major_au: f64,
    pub eccentricity: f64,
    pub inclination_rad: f64,
    pub ascending_node_rad: f64,
    pub phase_rad: f64,
}
