//! All-star heating for retention, and the approximate cold-trap partition.
use super::condensation::vapour_pressure;
use super::*;
use crate::{light, orbit, seed::Rng, star::multiple::Bodies, system::forcing::Forcing};
use glam::DVec3;
use space_shared::{Star, StarSystem};
use std::f64::consts::TAU;

pub(crate) mod partition;

/// SI Stefan-Boltzmann constant (rounded), used by independent heating checks.
#[cfg(test)]
const STEFAN_BOLTZMANN: f64 = 5.670_374_419e-8;
/// Fixed quadrature budget over independent mean anomalies, not clock time.
const PHASE_SAMPLES: usize = 32;
/// Live presentation threshold, not a physical erase of trace gas.
pub(crate) const MIN_PRESSURE_PA: f64 = 0.1;

#[derive(Clone, Copy, Debug)]
struct Heating {
    flux: f64,
    /// Flux weighted by an uncalibrated activity/history proxy, not actual XUV.
    loss_flux: f64,
    /// XUV flux while the hosts are saturated, and the flux-weighted age at
    /// which that ends. Several stars share one saturation age.
    xuv_saturated: f64,
    xuv_saturation_gyr: f64,
}

/// XUV share of a star's light while its activity is saturated.
const XUV_SATURATED_RATIO: f64 = 3.16e-4;

/// Fill only after the entire stellar hierarchy and final stable orbits exist.
/// Retention installs each planet's structure, atmosphere and spin together
/// from one result. Tides may damp eccentricity first; nothing else changes
/// orbital placement or formation inventories.
pub(crate) fn populate(bodies: &mut Bodies, age_gyr: f64) {
    let system = StarSystem {
        id: String::new(),
        name: String::new(),
        position_ly: [0.0; 3],
        stars: bodies.stars.clone(),
        barycentres: bodies.barycentres.clone(),
        planets: Vec::new(),
        page_stars: Vec::new(),
    };
    let samples = stellar_samples(&system);
    for hosted in &mut bodies.planets {
        crate::system::generation::circularise(&mut hosted.body, age_gyr);
        let heating = heating(&system, &samples, &hosted.host, hosted.body.orbit, age_gyr);
        let id = hosted.id();
        let mut rng = Rng::new(&format!("{id}:atmosphere:v1"));
        let forcing = Forcing::new(
            heating.flux,
            heating.loss_flux,
            rng.range(0.1, 0.6),
            age_gyr,
        )
        .and_then(|forcing| forcing.with_xuv(heating.xuv_saturated, heating.xuv_saturation_gyr))
        .expect("generated stellar forcing must be finite and valid");
        hosted.environment = Some(crate::system::generation::retention::finalise(
            &mut hosted.body,
            &id,
            system.member_mass(0, &hosted.host),
            &forcing,
        ));
    }
    // Formation masses were used during spacing; retained masses can only fall.
    for (host, planets) in bodies.by_host() {
        for pair in planets.windows(2) {
            assert!(
                crate::system::generation::stable(
                    pair[0],
                    pair[1].orbit.semi_major_au,
                    pair[1].orbit.eccentricity,
                    pair[1].mass_earth,
                    bodies.mass(host)
                ),
                "retained planets must remain Hill stable"
            );
        }
    }
}

/// Radical inverse gives a deterministic low-discrepancy phase sequence.
/// Each orbit gets a different prime, so long-period companions are included
/// without a finite clock window freezing them at their initial positions.
fn phase(mut index: usize, base: usize) -> f64 {
    let mut unit = 0.0;
    let mut weight = 1.0 / base as f64;
    while index > 0 {
        unit += (index % base) as f64 * weight;
        index /= base;
        weight /= base as f64;
    }
    unit * TAU
}

fn stellar_samples(system: &StarSystem) -> Vec<Vec<(&str, [f64; 3])>> {
    let mut sample = system.clone();
    (1..=PHASE_SAMPLES)
        .map(|n| {
            for (pair, prime) in sample.barycentres.iter_mut().zip([2, 3, 5]) {
                pair.orbit.phase_rad = phase(n, prime);
            }
            // Returned member IDs must borrow the original system, not the sample.
            let placed = orbit::member_positions(&sample, 0, 0.0);
            system
                .stars
                .iter()
                .map(|star| star.id.as_str())
                .chain(system.barycentres.iter().map(|pair| pair.id.as_str()))
                .map(|id| (id, orbit::find(&placed, id).unwrap_or([0.0; 3])))
                .collect()
        })
        .collect()
}

fn heating(
    system: &StarSystem,
    samples: &[Vec<(&str, [f64; 3])>],
    host: &str,
    mut planet_orbit: space_shared::Orbit,
    age_gyr: f64,
) -> Heating {
    let mut heat = Heating {
        flux: 0.0,
        loss_flux: 0.0,
        xuv_saturated: 0.0,
        xuv_saturation_gyr: 0.0,
    };
    for (n, placed) in samples.iter().enumerate() {
        // Stratify the planet's full mean-anomaly range. Unlike the first N
        // points of a high-base radical inverse, this never undersamples its
        // periapsis and reproduces the isolated-star eccentric-orbit average.
        planet_orbit.phase_rad = TAU * (n as f64 + 0.5) / samples.len() as f64;
        let host_position = DVec3::from_array(orbit::find(placed, host).unwrap_or([0.0; 3]));
        let local = DVec3::from_array(orbit::position(
            &planet_orbit,
            system.member_mass(0, host),
            0.0,
        ));
        let planet = host_position + local;
        for star in &system.stars {
            let at = DVec3::from_array(orbit::find(placed, &star.id).unwrap_or([0.0; 3]));
            let distance = (at - planet)
                .length()
                .max(star.radius_solar * crate::SUN_RADIUS_METRES);
            let flux = light::flux(star.luminosity_solar, distance);
            heat.flux += flux / samples.len() as f64;
            heat.loss_flux += flux * activity_history(star, age_gyr) / samples.len() as f64;
            let xuv = flux * XUV_SATURATED_RATIO / samples.len() as f64;
            heat.xuv_saturated += xuv;
            heat.xuv_saturation_gyr += xuv * saturation_gyr(star);
        }
    }
    heat.xuv_saturation_gyr = if heat.xuv_saturated > 0.0 {
        heat.xuv_saturation_gyr / heat.xuv_saturated
    } else {
        0.1
    };
    heat
}

/// How long a star's activity stays saturated. Low-mass stars stay active longer.
fn saturation_gyr(star: &Star) -> f64 {
    (0.1 / star.mass_solar.powi(2)).clamp(0.05, 3.0)
}

/// Saturation then inverse-age decline integrated over system age. Hot-star factor loosely proxies UV, not a stellar
/// spectrum/evolution calculation. Normalisation makes a 4.5 Gyr Sun ~1.
fn activity_history(star: &Star, age_gyr: f64) -> f64 {
    let saturation_gyr = saturation_gyr(star);
    let integrated = if age_gyr <= saturation_gyr {
        age_gyr
    } else {
        saturation_gyr * (1.0 + (age_gyr / saturation_gyr).ln())
    };
    let hot = (star.temperature_k / 5772.0).powi(4).clamp(1.0, 30.0);
    // A minimum forcing avoids treating newborn systems as loss-free.
    (integrated / 0.48).max(0.05) * hot
}

#[cfg(test)]
mod tests;
