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
    /// The system's age, in billions of years.
    #[serde(default)]
    pub age_gyr: f64,
    #[serde(default)]
    pub stage: StarStage,
    /// The system's heavy elements relative to the Sun, [Fe/H] in dex.
    #[serde(default)]
    pub metallicity: f64,
}

/// Where a star is in its life.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StarStage {
    /// Still contracting onto the main sequence.
    PreMainSequence,
    #[default]
    MainSequence,
    /// Core hydrogen exhausted, before the giant branch.
    Subgiant,
    Giant,
    Supergiant,
    WhiteDwarf,
}

/// Two members of a multiple system orbiting their shared centre of mass. A
/// member is a star or another pair, so triples and quadruples nest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Barycentre {
    /// The system's key, `#`, then the letters of its stars, such as "AB".
    pub id: String,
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
    /// Orbit index around its host.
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

impl StarSystem {
    /// The primary: the brightest star, and the largest.
    pub fn primary(&self) -> Option<&Star> {
        self.stars.first()
    }

    pub fn barycentre(&self, id: &str) -> Option<&Barycentre> {
        self.barycentres.iter().find(|b| b.id == id)
    }

    /// The pair a star or barycentre belongs to, if any.
    pub fn pair_of(&self, member: &str) -> Option<&Barycentre> {
        self.barycentres
            .iter()
            .find(|b| b.members.iter().any(|m| m == member))
    }

    /// The outermost barycentre, or the star when it is single: the system
    /// as a whole.
    pub fn root(&self) -> Option<&str> {
        match self.barycentres.last() {
            Some(root) => Some(&root.id),
            None => self.primary().map(|s| s.id.as_str()),
        }
    }

    /// Mass of a star or barycentre (all its stars), in solar masses.
    pub fn member_mass(&self, id: &str) -> f64 {
        if let Some(pair) = self.barycentre(id) {
            return pair.members.iter().map(|m| self.member_mass(m)).sum();
        }
        self.stars
            .iter()
            .find(|s| s.id == id)
            .or_else(|| self.primary())
            .map_or(1.0, |s| s.mass_solar)
    }

    /// Mass a planet orbits, in solar masses.
    pub fn host_mass(&self, planet: &Planet) -> f64 {
        self.member_mass(&planet.host)
    }

    /// Stars and barycentres from the system as a whole down to this member,
    /// outermost first, the member included.
    pub fn lineage(&self, member: &str) -> Vec<String> {
        let mut chain = vec![member.to_owned()];
        while let Some(pair) = self.pair_of(chain.last().unwrap()) {
            chain.push(pair.id.clone());
        }
        chain.reverse();
        chain
    }

    /// Hosts with planets, in planet order.
    pub fn hosts(&self) -> Vec<&str> {
        let mut hosts: Vec<&str> = Vec::new();
        for planet in &self.planets {
            if !hosts.contains(&planet.host.as_str()) {
                hosts.push(&planet.host);
            }
        }
        hosts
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
