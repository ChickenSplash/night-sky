//! Deterministic diagnostic census, not an observationally fitted population.
use super::*;
use crate::star::multiple::Hosted;
use crate::system::{
    atmosphere::GasAtmosphere,
    clearance::Policy,
    composition::Material,
    physical,
    shape::{MAX_FLATTENING, planet_shape},
};
use space_shared::Planet;
use std::collections::BTreeMap;

const SYSTEMS_PER_COMPONENT: usize = 256;

#[derive(Default)]
struct CoverageSample {
    values: BTreeMap<String, Vec<(f64, String)>>,
    planets: usize,
    protected_secondary: usize,
}

impl CoverageSample {
    fn add(&mut self, p: &Hosted) {
        let b = &p.body;
        let env = p.environment.as_ref().unwrap();
        let retained = b.budget.retained();
        let mass = retained.total_mass_kg();
        let source = b.budget.source();
        let mut record = |name: String, value: f64| {
            assert!(value.is_finite() && value >= 0.0, "{} {name}", p.id());
            self.values.entry(name).or_default().push((value, p.id()));
        };
        for (name, value) in [
            ("retained_mass_E", mass / EARTH_MASS_KG),
            ("source_mass_E", source.total_mass_kg() / EARTH_MASS_KG),
            (
                "retained_heavy_mass_E",
                Material::ALL
                    .into_iter()
                    .filter(|m| !matches!(m, Material::Hydrogen | Material::Helium))
                    .map(|m| retained.mass_kg(m))
                    .sum::<f64>()
                    / EARTH_MASS_KG,
            ),
            ("equilibrium_temperature_K", env.equilibrium_temperature_k),
            (
                "column_temperature_floor_K",
                env.equilibrium_temperature_k.max(20.0),
            ),
            ("age_Gyr", env.age_gyr),
            ("flux_W_m2", env.irradiation_w_m2),
            ("bond_albedo", env.assumed_bond_albedo),
        ] {
            record(name.to_owned(), value);
        }
        let mut protected_secondary = 0.0;
        for m in Material::ALL {
            let accessible = retention::accessible_fraction(m);
            let protected = if accessible > 0.0 {
                source.mass_kg(m) * (1.0 - accessible)
            } else {
                0.0
            };
            record(
                format!("retained_fraction:{}", m.id()),
                retained.mass_kg(m) / mass,
            );
            if accessible > 0.0 {
                record(format!("protected_fraction:{}", m.id()), protected / mass);
                // Long-term escape spares the protected supply. Blow-off of
                // an unbound steam column does not: all water exchanges. Nor
                // does photolysis of a bare planet's runaway steam.
                let runaway = p.body.initial_result.record.surface == "rock"
                    && retained.mass_kg(Material::Hydrogen) == 0.0;
                assert!(
                    retained.mass_kg(m) >= protected * (1.0 - 1e-13)
                        || (m == Material::Water && (p.body.blowoff.mass_kg(m) > 0.0 || runaway)),
                    "{} {m:?}: protected material lost",
                    p.id()
                );
                if m != Material::Water {
                    protected_secondary += protected;
                }
            }
        }
        let host = retained.mass_kg(Material::Metal)
            + retained.mass_kg(Material::Silicate)
            + source.mass_kg(Material::Water) * (1.0 - retention::ACCESSIBLE_WATER_FRACTION);
        assert!(host > 0.0);
        let fraction = protected_secondary / (host + protected_secondary);
        record("protected_secondary_host_fraction".to_owned(), fraction);
        assert!(fraction <= 0.00301, "{}: trace host fraction", p.id());
        self.planets += 1;
        self.protected_secondary += usize::from(protected_secondary > 0.0);
    }

    fn report(&mut self) {
        eprintln!(
            "replacement coverage: n={} protected_secondary={}; sampled extrema, not domain bounds",
            self.planets, self.protected_secondary
        );
        for (name, values) in &mut self.values {
            values.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            let quantiles = [0.0, 0.05, 0.5, 0.95, 1.0]
                .map(|q| format!("{:.9e}", values[((values.len() - 1) as f64 * q) as usize].0))
                .join(", ");
            eprintln!(
                "  {name}: min/p05/p50/p95/max=[{quantiles}] min_id={} max_id={}",
                values.first().unwrap().1,
                values.last().unwrap().1
            );
        }
    }
}

#[derive(Default)]
struct Sample {
    // Mass, radius, density, water, metal, H/He, escaped/source.
    values: Vec<[f64; 7]>,
    classes: BTreeMap<&'static str, usize>,
    caveats: BTreeMap<String, usize>,
    no_air: usize,
    extended: usize,
    max_steps: u8,
    min_mass_floor: usize,
    max_gas_cap: usize,
}

impl Sample {
    fn add(&mut self, p: &Hosted) {
        let b = &p.body;
        let mass = b.physical().retained_mass_kg;
        self.values.push([
            b.mass_earth,
            b.radius_km / EARTH_RADIUS_KM,
            b.physical().mean_density_kg_m3,
            b.budget.retained().mass_kg(Material::Water) / mass,
            b.budget.retained().mass_kg(Material::Metal) / mass,
            b.physical().h_he_mass_fraction,
            b.budget.escaped().total_mass_kg() / b.budget.source().total_mass_kg(),
        ]);
        *self.classes.entry(b.class.name()).or_default() += 1;
        for caveat in &b.physical().approximations {
            *self.caveats.entry(caveat.clone()).or_default() += 1;
        }
        if let RetentionSolve::Integrated { steps } = b.retention_solve {
            assert!(steps <= retention::STEPS);
            self.max_steps = self.max_steps.max(steps);
        }
        let source_mass = b.budget.source().total_mass_kg() / EARTH_MASS_KG;
        self.min_mass_floor += usize::from((source_mass / 0.0022 - 1.0).abs() < 1e-8);
        self.max_gas_cap += usize::from(source_mass >= 3899.99);
        match &p.environment.as_ref().unwrap().atmosphere {
            None => self.no_air += 1,
            Some(air) => self.extended += usize::from(air.extended),
        }
    }

    fn quantiles(&self, column: usize) -> [f64; 5] {
        let mut sorted: Vec<_> = self.values.iter().map(|v| v[column]).collect();
        sorted.sort_by(f64::total_cmp);
        [0.0, 0.05, 0.5, 0.95, 1.0].map(|q| sorted[((sorted.len() - 1) as f64 * q) as usize])
    }

    fn report(&self, name: &str) {
        eprintln!("{name}: n={} classes={:?}", self.values.len(), self.classes);
        for (i, name) in [
            "mass_E",
            "radius_E",
            "density_kg_m3",
            "water",
            "metal",
            "H_He",
            "escaped_source",
        ]
        .into_iter()
        .enumerate()
        {
            let values = self.quantiles(i).map(|v| format!("{v:.6e}")).join(", ");
            eprintln!("  {name}: min/p05/p50/p95/max=[{values}]");
        }
        eprintln!(
            "  no_air={} extended={} max_steps={} source_floor={} source_cap={} caveats={:?}",
            self.no_air,
            self.extended,
            self.max_steps,
            self.min_mass_floor,
            self.max_gas_cap,
            self.caveats
        );
    }
}

/// H/He loss by stellar flux: who formed with an envelope, who kept it, and
/// the radii that result. Flux in units of Earth's.
#[derive(Default)]
struct GasLoss {
    // Source H/He mass fraction, surviving share of it, radius in Earth radii.
    bands: BTreeMap<usize, Vec<[f64; 3]>>,
}

impl GasLoss {
    const FLUX_EDGES: [f64; 4] = [1.0, 10.0, 100.0, 1000.0];
    // Near-even steps in log radius across the valley, so bins compare directly.
    const RADIUS_EDGES: [f64; 9] = [1.0, 1.2, 1.45, 1.75, 2.1, 2.5, 3.0, 3.6, 6.0];

    fn add(&mut self, p: &Hosted) {
        let b = &p.body;
        let light = |i: &crate::system::composition::Inventory| {
            i.mass_kg(Material::Hydrogen) + i.mass_kg(Material::Helium)
        };
        let source = light(b.budget.source());
        let flux = p.environment.as_ref().unwrap().irradiation_w_m2 / 1361.0;
        self.bands
            .entry(Self::FLUX_EDGES.partition_point(|&edge| flux >= edge))
            .or_default()
            .push([
                source / b.budget.source().total_mass_kg(),
                if source > 0.0 {
                    light(b.budget.retained()) / source
                } else {
                    0.0
                },
                b.radius_km / EARTH_RADIUS_KM,
            ]);
    }

    fn report(&self) {
        eprintln!(
            "gas loss by flux band (Earth fluxes, edges {:?}); envelopes are source H/He of at least 0.1% of mass; radius edges {:?}",
            Self::FLUX_EDGES,
            Self::RADIUS_EDGES
        );
        for (band, planets) in &self.bands {
            let formed: Vec<_> = planets.iter().filter(|v| v[0] >= 1e-3).collect();
            let share = |test: fn(f64) -> bool| {
                formed.iter().filter(|v| test(v[1])).count() as f64 / formed.len().max(1) as f64
            };
            let mut radii = [0; Self::RADIUS_EDGES.len() + 1];
            for v in planets {
                radii[Self::RADIUS_EDGES.partition_point(|&edge| v[2] >= edge)] += 1;
            }
            eprintln!(
                "  band {band}: n={} formed_envelope={} bare={:.3} kept_under_half={:.3} kept_over_half={:.3} any_h_he={} radii={radii:?}",
                planets.len(),
                formed.len(),
                share(|kept| kept == 0.0),
                share(|kept| kept > 0.0 && kept < 0.5),
                share(|kept| kept >= 0.5),
                planets.iter().filter(|v| v[1] > 0.0).count(),
            );
        }
    }
}

/// What kind of system each host has, by host mass band: whether its planets
/// inside the snow line (more than about a twelfth of Earth's flux) include
/// one of at least 2 Earth masses, and whether it has a gas giant. Also the
/// spread of planet masses within a host, in dex.
#[derive(Default)]
struct Architecture {
    kinds: [BTreeMap<&'static str, usize>; 3],
    spread: [Vec<f64>; 3],
}

impl Architecture {
    const INNER_FLUX: f64 = 0.085;
    const BANDS: [&'static str; 3] = ["<0.5", "0.5-1.5", ">=1.5"];

    fn add(&mut self, system: &crate::star::multiple::Bodies) {
        let mut hosts = BTreeMap::<&str, Vec<&Hosted>>::new();
        for p in &system.planets {
            hosts.entry(&p.host).or_default().push(p);
        }
        for (host, planets) in hosts {
            let band = match system.mass(host) {
                m if m < 0.5 => 0,
                m if m < 1.5 => 1,
                _ => 2,
            };
            let inner: Vec<_> = planets
                .iter()
                .filter(|p| {
                    p.environment.as_ref().unwrap().irradiation_w_m2 / 1361.0 > Self::INNER_FLUX
                })
                .collect();
            let giant = planets
                .iter()
                .any(|p| p.body.physical().h_he_mass_fraction >= 0.5);
            let kind = match (
                inner.is_empty(),
                inner.iter().any(|p| p.body.mass_earth >= 2.0),
                giant,
            ) {
                (true, _, _) => "no inner planets",
                (false, true, false) => "super-Earths",
                (false, true, true) => "super-Earths and giant",
                (false, false, false) => "terrestrial",
                (false, false, true) => "terrestrial and giant",
            };
            *self.kinds[band].entry(kind).or_default() += 1;
            let logs: Vec<_> = planets.iter().map(|p| p.body.mass_earth.log10()).collect();
            let mean = logs.iter().sum::<f64>() / logs.len() as f64;
            self.spread[band].push(
                (logs.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / logs.len() as f64).sqrt(),
            );
        }
    }

    fn report(&mut self) {
        for (band, name) in Self::BANDS.into_iter().enumerate() {
            let n = self.spread[band].len();
            let spread = &mut self.spread[band];
            spread.sort_by(f64::total_cmp);
            let shares: Vec<_> = self.kinds[band]
                .iter()
                .map(|(kind, count)| format!("{kind} {:.2}", *count as f64 / n as f64))
                .collect();
            eprintln!(
                "architecture host:{name}: n={n} [{}] mass spread within host dex p10/p50/p90=[{:.2}, {:.2}, {:.2}]",
                shares.join(", "),
                spread[n / 10],
                spread[n / 2],
                spread[n * 9 / 10]
            );
        }
    }
}

fn wire(p: &Hosted) -> Planet {
    physical::export_planet(p.clone(), 0, p.id(), None)
}

fn check(p: &Hosted) {
    let planet = wire(p);
    physical::validate(&planet)
        .unwrap_or_else(|error| panic!("{}: {error}: {:?}", p.id(), planet.physical))
        .unwrap();
    let b = &p.body;
    assert!(b.mass_earth > 0.0 && b.mass_earth <= 3900.0 * (1.0 + 1e-12));
    // Young, strongly irradiated giants inflate well past Jupiter in the
    // layered envelope model, which generation now reads directly.
    assert!(
        b.radius_km > 0.0 && b.radius_km < 30.0 * EARTH_RADIUS_KM,
        "{}: {} km",
        p.id(),
        b.radius_km
    );
    for m in Material::ALL {
        let original = b.budget.source().mass_kg(m);
        let accounted = b.budget.retained().mass_kg(m) + b.budget.escaped().mass_kg(m);
        assert!(
            (accounted - original).abs() <= original * 1e-13,
            "{} {m:?}",
            p.id()
        );
    }
    let shape = planet_shape(&planet);
    assert!(shape.flattening() <= MAX_FLATTENING * (1.0 + 1e-12));
    let clearance = Policy::default().planet(&planet).unwrap();
    assert!(clearance.preferred_m > clearance.exclusion_m);
    assert!(clearance.exclusion_m > shape.equatorial);
    if let Some(data) = &p.environment.as_ref().unwrap().atmosphere {
        let air = GasAtmosphere::try_from(data).unwrap();
        let gm = b.mass_earth * crate::EARTH_SOLAR * crate::SUN_GM;
        let optics = air.optics(gm, b.radius_km * 1000.0).unwrap();
        for coefficient in optics
            .rayleigh_m_inv
            .into_iter()
            .chain(optics.gas_absorption_m_inv)
            .chain(optics.aerosol_scattering_m_inv)
            .chain([optics.aerosol_absorption_m_inv])
        {
            assert!(coefficient.is_finite() && coefficient >= 0.0);
        }
    }
}

#[test]
fn deterministic_population_census() {
    let mut coverage = CoverageSample::default();
    let mut gas_loss = GasLoss::default();
    let mut samples = BTreeMap::<String, Sample>::new();
    let mut extremes = BTreeMap::<&str, (f64, String)>::new();
    let mut system_counts = [0; 4];
    // By host mass band (under 0.5, 0.5 to 1.5, over 1.5 solar masses), hosts
    // with planets only: planets per host, heavy mass per host, giant hosts.
    let mut host_counts = [[0usize; MAX_PLANETS as usize + 1]; 3];
    let mut host_heavy: [Vec<f64>; 3] = Default::default();
    let mut host_giants = [0usize; 3];
    let mut architecture = Architecture::default();
    for component in Component::ALL {
        for index in 0..SYSTEMS_PER_COMPONENT {
            let key = format!("composition-calibration:{component:?}:{index}");
            let system = galactic_bodies(&key, component);
            system_counts[system.stars.len() - 1] += 1;
            for (host, planets) in system.by_host() {
                let band = match system.mass(host) {
                    m if m < 0.5 => 0,
                    m if m < 1.5 => 1,
                    _ => 2,
                };
                host_counts[band][planets.len()] += 1;
                let heavy: f64 = planets
                    .iter()
                    .map(|b| b.mass_earth * (1.0 - b.physical().h_he_mass_fraction))
                    .sum();
                host_heavy[band].push(heavy);
                host_giants[band] += usize::from(
                    planets
                        .iter()
                        .any(|b| b.physical().h_he_mass_fraction >= 0.5),
                );
            }
            architecture.add(&system);
            for p in &system.planets {
                check(p);
                coverage.add(p);
                gas_loss.add(p);
                let mass = system.mass(&p.host);
                let age = p.environment.as_ref().unwrap().age_gyr;
                for group in [
                    "all".to_owned(),
                    format!("component:{component:?}"),
                    format!("class:{}", p.body.class.name()),
                    format!(
                        "host:{}",
                        if mass < 0.5 {
                            "<0.5"
                        } else if mass < 1.5 {
                            "0.5-1.5"
                        } else {
                            ">=1.5"
                        }
                    ),
                    format!(
                        "age:{}",
                        if age < 0.2 {
                            "<0.2"
                        } else if age < 5.0 {
                            "0.2-5"
                        } else {
                            ">=5"
                        }
                    ),
                    format!("stars:{}", system.stars.len()),
                ] {
                    samples.entry(group).or_default().add(p);
                }
                for (name, value) in [
                    ("radius_max", p.body.radius_km / EARTH_RADIUS_KM),
                    ("density_max", p.body.physical().mean_density_kg_m3),
                    (
                        "inverse_density_max",
                        1.0 / p.body.physical().mean_density_kg_m3,
                    ),
                    (
                        "pressure_max",
                        p.environment
                            .as_ref()
                            .unwrap()
                            .atmosphere
                            .as_ref()
                            .map_or(0.0, |a| a.pressure_pa),
                    ),
                    (
                        "extent_radius_max",
                        p.environment
                            .as_ref()
                            .unwrap()
                            .atmosphere
                            .as_ref()
                            .map_or(0.0, |a| a.extent_m / (p.body.radius_km * 1000.0)),
                    ),
                ] {
                    let entry = extremes.entry(name).or_insert((0.0, String::new()));
                    if value > entry.0 {
                        *entry = (value, p.id());
                    }
                }
            }
        }
    }
    eprintln!("systems by 1/2/3/4 stars: {system_counts:?}; extremes={extremes:?}");
    coverage.report();
    for (band, name) in ["<0.5", "0.5-1.5", ">=1.5"].into_iter().enumerate() {
        host_heavy[band].sort_by(f64::total_cmp);
        let n = host_heavy[band].len();
        eprintln!(
            "hosts with planets, host:{name}: n={n} planets_per_host={:?} heavy_mass_E p10/p50/p90=[{:.3}, {:.3}, {:.3}] with_gas_giant={:.3}",
            host_counts[band],
            host_heavy[band][n / 10],
            host_heavy[band][n / 2],
            host_heavy[band][n * 9 / 10],
            host_giants[band] as f64 / n as f64
        );
    }
    gas_loss.report();
    architecture.report();
    assert_eq!(coverage.planets, coverage.protected_secondary);
    for (name, sample) in &samples {
        sample.report(name);
    }
    for (_, id) in extremes.values() {
        let key = crate::star::multiple::system_key(id);
        let component = Component::ALL
            .into_iter()
            .find(|c| key.contains(&format!(":{c:?}:")))
            .unwrap();
        let system = galactic_bodies(key, component);
        let p = system.planets.iter().find(|p| p.id() == *id).unwrap();
        let b = &p.body;
        let env = p.environment.as_ref().unwrap();
        eprintln!(
            "outlier {id}: mass_E={:.6} radius_E={:.6} density={:.6} water={:.6} metal={:.6} H_He={:.6} host_Msun={:.6} age_Gyr={:.6} flux={:.6} AU={:.6} pressure_extent_ratio={:?}",
            b.mass_earth,
            b.radius_km / EARTH_RADIUS_KM,
            b.physical().mean_density_kg_m3,
            b.budget.retained().mass_kg(Material::Water) / b.physical().retained_mass_kg,
            b.budget.retained().mass_kg(Material::Metal) / b.physical().retained_mass_kg,
            b.physical().h_he_mass_fraction,
            system.mass(&p.host),
            env.age_gyr,
            env.irradiation_w_m2,
            b.orbit.semi_major_au,
            env.atmosphere.as_ref().map(|a| (
                a.pressure_pa,
                a.extent_m / (b.radius_km * 1000.0),
                a.extended
            ))
        );
    }
    let all = &samples["all"];
    for (column, edges) in [
        (0, &[0.01, 0.1, 1.0, 10.0, 100.0, 1000.0][..]),
        (1, &[0.2, 0.5, 1.0, 2.0, 4.0, 8.0, 12.0][..]),
        (2, &[500.0, 1000.0, 3000.0, 6000.0, 9000.0][..]),
    ] {
        let mut counts = vec![0; edges.len() + 1];
        for values in &all.values {
            counts[edges.partition_point(|&edge| values[column] >= edge)] += 1;
        }
        eprintln!("histogram column={column} edges={edges:?} counts={counts:?}");
    }
    assert!(all.values.len() > 10_000);
    assert_eq!(all.classes.len(), 6, "missing descriptive population");
    assert!(all.no_air > 0 && all.extended > 0);
    // Loose model-level alarms, not a fit to catalogue occurrence rates or an
    // exact snapshot of this seed set. Diagnostics above retain the full tails.
    assert!((0.01..2.0).contains(&all.quantiles(0)[2]));
    assert!((0.2..1.5).contains(&all.quantiles(1)[2]));
    assert!((1000.0..10000.0).contains(&all.quantiles(2)[2]));
    assert!(all.min_mass_floor < all.values.len() / 4);
    for count in all.classes.values() {
        let fraction = *count as f64 / all.values.len() as f64;
        assert!(
            (0.002..0.8).contains(&fraction),
            "collapsed population: {fraction}"
        );
    }
    assert!(
        samples["class:Water-rich planet"].quantiles(2)[2]
            < samples["class:Metal-rich planet"].quantiles(2)[2]
    );
    for group in [
        "host:<0.5",
        "host:0.5-1.5",
        "host:>=1.5",
        "age:<0.2",
        "age:0.2-5",
        "age:>=5",
        "stars:1",
        "stars:2",
        "stars:3",
        "stars:4",
    ] {
        assert!(samples[group].values.len() > 20, "under-sampled {group}");
    }
}

#[test]
fn reverse_order_and_parallel_regeneration_preserve_complete_planets() {
    let keys: Vec<_> = Component::ALL
        .into_iter()
        .flat_map(|component| {
            (0..8).map(move |i| {
                (
                    format!("composition-calibration:{component:?}:{i}"),
                    component,
                )
            })
        })
        .collect();
    let serial: Vec<_> = keys
        .iter()
        .map(|(k, c)| {
            galactic_bodies(k, *c)
                .planets
                .iter()
                .map(wire)
                .collect::<Vec<_>>()
        })
        .collect();
    std::thread::scope(|scope| {
        let jobs: Vec<_> = keys
            .chunks(14)
            .zip(serial.chunks(14))
            .rev()
            .map(|(keys, expected)| {
                scope.spawn(move || {
                    for ((key, component), expected) in keys.iter().zip(expected).rev() {
                        let actual = galactic_bodies(key, *component);
                        assert_eq!(
                            actual.planets.iter().map(wire).collect::<Vec<_>>(),
                            *expected
                        );
                        for p in &actual.planets {
                            check(p);
                        }
                    }
                })
            })
            .collect();
        for job in jobs {
            job.join().unwrap();
        }
    });
}

/// One row per census planet, for looking at whole systems offline:
/// `NS_PLANET_DUMP=path cargo test --release planet_dump -- --ignored`,
/// optionally with `NS_DUMP_SYSTEMS`.
#[test]
#[ignore = "writes a diagnostic file"]
fn planet_dump() {
    use std::fmt::Write as _;
    let path = std::env::var("NS_PLANET_DUMP").expect("NS_PLANET_DUMP");
    // A larger sample than the census, for rare outcomes: NS_DUMP_SYSTEMS per component.
    let systems = std::env::var("NS_DUMP_SYSTEMS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(SYSTEMS_PER_COMPONENT);
    let mut out = String::from(
        "system\tcomponent\thost\thost_mass\tindex\ta_au\tflux\tmass\theavy\tsource_hhe\thhe\twater\tradius\tclass\tage\tteq\tsurface\tsurface_t\tbar\tgas\tgas_fraction\te\tformed_au\tmergers\tspin_h\tspin\tperiod_h\n",
    );
    for component in Component::ALL {
        for index in 0..systems {
            let key = format!("composition-calibration:{component:?}:{index}");
            let system = galactic_bodies(&key, component);
            for p in &system.planets {
                let b = &p.body;
                let env = p.environment.as_ref().unwrap();
                let source = b.budget.source();
                let light = |i: &crate::system::composition::Inventory| {
                    i.mass_kg(Material::Hydrogen) + i.mass_kg(Material::Helium)
                };
                let top = env.atmosphere.as_ref().and_then(|a| {
                    a.gases
                        .iter()
                        .max_by(|x, y| x.mole_fraction.total_cmp(&y.mole_fraction))
                });
                writeln!(
                    out,
                    "{key}\t{component:?}\t{}\t{:.4}\t{}\t{:.5}\t{:.5e}\t{:.5e}\t{:.5e}\t{:.4e}\t{:.4e}\t{:.4e}\t{:.4}\t{}\t{:.4}\t{:.1}\t{}\t{:.1}\t{:.4e}\t{}\t{:.3}\t{:.4}\t{:.5}\t{}\t{:.4e}\t{}\t{:.4e}",
                    p.host,
                    system.mass(&p.host),
                    p.index,
                    b.orbit.semi_major_au,
                    env.irradiation_w_m2 / 1361.0,
                    b.mass_earth,
                    (source.total_mass_kg() - light(source)) / EARTH_MASS_KG,
                    light(source) / source.total_mass_kg(),
                    b.physical().h_he_mass_fraction,
                    b.budget.retained().mass_kg(Material::Water) / b.physical().retained_mass_kg,
                    b.radius_km / EARTH_RADIUS_KM,
                    b.class.name(),
                    env.age_gyr,
                    env.equilibrium_temperature_k,
                    b.initial_result.record.surface,
                    b.initial_result.record.surface_temperature_k,
                    env.atmosphere.as_ref().map_or(0.0, |a| a.pressure_pa / 1e5),
                    top.map_or("none", |g| g.gas.as_str()),
                    top.map_or(0.0, |g| g.mole_fraction),
                    b.orbit.eccentricity,
                    b.formation_distance_au,
                    b.mergers,
                    b.spin.period_hours,
                    if b.spin.locked {
                        "1:1".to_owned()
                    } else {
                        b.spin.resonance.map_or("free".to_owned(), |[p, q]| format!("{p}:{q}"))
                    },
                    crate::period_seconds(&b.orbit, system.mass(&p.host)) / 3_600.0,
                )
                .unwrap();
            }
        }
    }
    std::fs::write(path, out).unwrap();
}
