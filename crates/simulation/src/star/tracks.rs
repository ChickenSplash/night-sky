//! Stars from published evolutionary tracks: mass and age in, luminosity,
//! radius and temperature out. The table is built offline by
//! `scripts/prepare-stellar-tracks.py` from Sonora Bobcat (Marley et al. 2021,
//! 0.0005 to 0.08 solar masses) and Spada et al. (2013, 0.10 to 1.25), both
//! CC BY 4.0, at solar metallicity, and embedded.
//! See docs/simulation/stars.md#evolutionary-tracks.
//!
//! - In the table, a lookup is one bilinear interpolation in log mass and
//!   log age, of log luminosity and log radius. Between 0.08 and 0.10 solar
//!   masses it bridges the two sources the same way.
//! - Above 1.25 solar masses, the old power laws continue the table
//!   homologously: a star of mass M at age t is the 1.25 solar mass track at
//!   the same share of its life, scaled by the power laws' ratios, so every
//!   property is continuous across the edge at every age. This is a labelled
//!   approximation until the table covers every mass.
//! - Ages under the table's first, 1 Myr, read the first age.

use std::sync::OnceLock;

static BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/resources/stellar-tracks.bin"
));
const MAGIC: &[u8; 8] = b"NSTRK001";
const NODE_BYTES: usize = 9;
const HEADER_BYTES: usize = 8 + 8 + 32;

/// Where a star is on its track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    /// Below the hydrogen-burning limit: cooling for ever.
    Substellar,
    /// Still contracting onto the main sequence.
    PreMain,
    Main,
    /// Core hydrogen exhausted, before the giant branch.
    PostMain,
}

impl Phase {
    fn from_byte(byte: u8) -> Self {
        match byte {
            1 => Phase::Substellar,
            2 => Phase::PreMain,
            4 => Phase::PostMain,
            _ => Phase::Main,
        }
    }
}

/// A star on its track, in solar units and kelvin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Point {
    pub luminosity: f64,
    /// log10 of `luminosity`, which the table holds.
    pub log_luminosity: f64,
    pub radius: f64,
    pub kelvin: f64,
    pub phase: Phase,
}

struct Table {
    masses: usize,
    ages: usize,
    log_mass: (f64, f64),
    log_age: (f64, f64),
    /// log10 of each mass row's track end, in years; infinite when the track
    /// runs past the table's last age.
    life: Vec<f64>,
    /// (log L, log R, phase) per node, mass-major.
    nodes: Vec<(f32, f32, u8)>,
    /// Luminosity on reaching the main sequence, per mass row.
    zams: Vec<f64>,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(BYTES).expect("embedded stellar track table"))
}

fn parse(data: &[u8]) -> Result<Table, String> {
    if data.len() < HEADER_BYTES + 8 || &data[..8] != MAGIC {
        return Err("not a stellar track table".into());
    }
    let (body, tail) = data.split_at(data.len() - 8);
    let checksum = body.iter().fold(0xcbf29ce484222325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    });
    if checksum != u64::from_le_bytes(tail.try_into().unwrap()) {
        return Err("stellar track table checksum".into());
    }
    let u32_at = |at: usize| u32::from_le_bytes(body[at..at + 4].try_into().unwrap()) as usize;
    let f64_at = |at: usize| f64::from_le_bytes(body[at..at + 8].try_into().unwrap());
    let f32_at = |at: usize| f32::from_le_bytes(body[at..at + 4].try_into().unwrap());
    let (masses, ages) = (u32_at(8), u32_at(12));
    let log_mass = (f64_at(16), f64_at(24));
    let log_age = (f64_at(32), f64_at(40));
    let nodes_at = HEADER_BYTES + 4 * masses;
    if body.len() != nodes_at + NODE_BYTES * masses * ages {
        return Err("stellar track table size".into());
    }
    let life = (0..masses)
        .map(|i| f64::from(f32_at(HEADER_BYTES + 4 * i)))
        .collect();
    let nodes: Vec<_> = (0..masses * ages)
        .map(|n| {
            let at = nodes_at + NODE_BYTES * n;
            (f32_at(at), f32_at(at + 4), body[at + 8])
        })
        .collect();
    let zams = (0..masses)
        .map(|i| {
            let row = &nodes[i * ages..(i + 1) * ages];
            let main = row.iter().find(|n| n.2 == 3).or(row.last()).unwrap();
            10f64.powf(f64::from(main.0))
        })
        .collect();
    Ok(Table {
        masses,
        ages,
        log_mass,
        log_age,
        life,
        nodes,
        zams,
    })
}

/// Heaviest mass the table covers; above it the continuation takes over.
pub(crate) const TABLE_MAX_MASS: f64 = 1.25;
/// Lightest mass the table covers.
pub(crate) const TABLE_MIN_MASS: f64 = 0.0005;

impl Table {
    /// Fractional row and column of a mass and age, clamped into the grid.
    fn position(&self, log_mass: f64, log_age: f64) -> (usize, f64, usize, f64) {
        let along = |value: f64, (lo, hi): (f64, f64), n: usize| {
            let x = ((value - lo) / (hi - lo) * (n - 1) as f64).clamp(0.0, (n - 1) as f64);
            let i = (x as usize).min(n - 2);
            (i, x - i as f64)
        };
        let (i, fi) = along(log_mass, self.log_mass, self.masses);
        let (k, fk) = along(log_age, self.log_age, self.ages);
        (i, fi, k, fk)
    }

    fn point(&self, mass: f64, age_gyr: f64) -> Point {
        self.point_log(mass.log10(), (age_gyr.max(1e-9) * 1e9).log10())
    }

    fn point_log(&self, log_mass: f64, log_age: f64) -> Point {
        let (i, fi, k, fk) = self.position(log_mass, log_age);
        let node = |di: usize, dk: usize| self.nodes[(i + di) * self.ages + k + dk];
        let corners = [node(0, 0), node(0, 1), node(1, 0), node(1, 1)];
        let weights = [
            (1.0 - fi) * (1.0 - fk),
            (1.0 - fi) * fk,
            fi * (1.0 - fk),
            fi * fk,
        ];
        let (mut log_l, mut log_r) = (0.0, 0.0);
        for (corner, weight) in corners.iter().zip(weights) {
            log_l += weight * f64::from(corner.0);
            log_r += weight * f64::from(corner.1);
        }
        let nearest = corners[usize::from(fi >= 0.5) * 2 + usize::from(fk >= 0.5)];
        Point {
            luminosity: 10f64.powf(log_l),
            log_luminosity: log_l,
            radius: 10f64.powf(log_r),
            kelvin: super::SUN_TEMPERATURE_K * 10f64.powf(0.25 * log_l - 0.5 * log_r),
            phase: Phase::from_byte(nearest.2),
        }
    }

    /// log10 of a mass row's track end in years, interpolated in log mass.
    fn log_life(&self, log_mass: f64) -> f64 {
        let (i, fi, _, _) = self.position(log_mass, self.log_age.0);
        let (a, b) = (self.life[i], self.life[i + 1]);
        if a.is_infinite() && b.is_infinite() {
            f64::INFINITY
        } else {
            // A finite neighbour beside an infinite one ends at the table's end.
            let a = if a.is_finite() { a } else { self.log_age.1 };
            let b = if b.is_finite() { b } else { self.log_age.1 };
            a + fi * (b - a)
        }
    }

    fn life_gyr(&self, mass: f64) -> f64 {
        10f64.powf(self.log_life(mass.log10())) / 1e9
    }

    fn zams(&self, mass: f64) -> f64 {
        let (i, fi, _, _) = self.position(mass.log10(), self.log_age.0);
        let (a, b) = (self.zams[i].log10(), self.zams[i + 1].log10());
        10f64.powf(a + fi * (b - a))
    }
}

/// Main-sequence lifetime by the old power law, only for the ratios that
/// continue the table above its edge.
fn power_life(mass: f64) -> f64 {
    10.0 * mass.powf(-2.5)
}

/// How long a star of this birth mass stays on its track (pre-main sequence,
/// main sequence and subgiant phase), in billions of years. Infinite for a
/// track that outlasts the table's 15 billion years.
pub(crate) fn life_gyr(mass: f64) -> f64 {
    let table = table();
    if mass <= TABLE_MAX_MASS {
        table.life_gyr(mass.max(TABLE_MIN_MASS))
    } else {
        let edge = table.life_gyr(TABLE_MAX_MASS);
        (edge * power_life(mass) / power_life(TABLE_MAX_MASS)).max(0.003)
    }
}

/// A star of this birth mass at this age, while it is on its track.
pub(crate) fn point(mass: f64, age_gyr: f64) -> Point {
    let table = table();
    if mass <= TABLE_MAX_MASS {
        return table.point(mass.max(TABLE_MIN_MASS), age_gyr);
    }
    // The edge track at the same share of its life, scaled.
    let share = age_gyr / life_gyr(mass);
    let edge = table.point(TABLE_MAX_MASS, share * life_gyr(TABLE_MAX_MASS));
    let luminosity = edge.luminosity * power_luminosity(mass) / power_luminosity(TABLE_MAX_MASS);
    let radius = edge.radius * (mass / TABLE_MAX_MASS).powf(0.8);
    Point {
        luminosity,
        log_luminosity: luminosity.log10(),
        radius,
        kelvin: super::temperature(luminosity, radius),
        phase: edge.phase,
    }
}

/// A star of this birth mass at this age, or `None` once it has left its
/// track: `life_gyr` and `point` in one, for the hot path of drawing stars.
pub(crate) fn on_track(mass: f64, age_gyr: f64) -> Option<Point> {
    if mass > TABLE_MAX_MASS {
        return (age_gyr < life_gyr(mass)).then(|| point(mass, age_gyr));
    }
    let table = table();
    let log_mass = mass.max(TABLE_MIN_MASS).log10();
    let log_age = (age_gyr.max(1e-9) * 1e9).log10();
    (log_age < table.log_life(log_mass)).then(|| table.point_log(log_mass, log_age))
}

/// Luminosity on reaching the main sequence: the reference a disc forms
/// around, before the star brightens.
pub(crate) fn zams_luminosity(mass: f64) -> f64 {
    let table = table();
    if mass <= TABLE_MAX_MASS {
        table.zams(mass.max(TABLE_MIN_MASS))
    } else {
        table.zams(TABLE_MAX_MASS) * power_luminosity(mass) / power_luminosity(TABLE_MAX_MASS)
    }
}

/// The old main-sequence power law, only for the continuation's ratios.
fn power_luminosity(mass: f64) -> f64 {
    if mass < 2.0 {
        mass.powi(4)
    } else {
        std::f64::consts::SQRT_2 * mass.powf(3.5)
    }
}

#[cfg(test)]
mod tests;
