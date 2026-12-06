//! Natural systems: planetary generation, wire models and body geometry.

pub mod atmosphere;
pub mod clearance;
pub mod composition;
mod forcing;
pub mod generated;
mod generation;
pub mod materials;
pub mod physical;
pub mod shape;
pub mod structure;
pub mod surface;

pub use generated::generated_system;
pub(crate) use generation::{Birth, metallicity_from, system_metallicity};
pub use generation::{
    Body, Class, EARTH_MASS_SOLAR, EARTH_RADIUS_KM, JUPITER_MASS_EARTH, RetentionSolve, bodies,
    galactic_bodies, galactic_planetary_system, planet_count, planetary_system, system_age_gyr,
    system_stars,
};
pub(crate) use generation::{MAX_SYSTEM_APOAPSIS_AU, system_within};
pub use shape::{Spheroid, planet_shape, star_shape};
