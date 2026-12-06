//! Stars from published evolutionary tracks: birth mass, [Fe/H] and age in;
//! luminosity, radius, temperature, present mass and phase out, or the white
//! dwarf or collapsed remnant the star has become. The table is built offline
//! by `scripts/prepare-stellar-tracks.py` and embedded:
//!
//! - MIST v1.2 tracks (0.1 to 300 solar masses, [Fe/H] -1 to +0.5) by
//!   equivalent evolutionary point (EEP), from the pre-main sequence to white
//!   dwarf cooling or carbon burning;
//! - MIST white dwarf cooling tracks, at solar metallicity;
//! - Sonora Bobcat substellar tracks (0.0005 to 0.08 solar masses), solar.
//!
//! See docs/simulation/stars.md#evolutionary-tracks.
//!
//! A lookup interpolates between the four tracks around the star in log mass
//! and [Fe/H] at each evolutionary point, which keeps short phases sharp, then
//! searches those points for the star's age.

use std::sync::OnceLock;

static BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/resources/stellar-tracks.bin"
));
const MAGIC: &[u8; 8] = b"NSTRK002";
const SCALE: f64 = 4096.0;
/// Lightest MIST track, solar masses. Below it the Bobcat grid takes over,
/// bridged up to here.
pub(crate) const MIST_MIN_MASS: f64 = 0.1;
/// Heaviest Bobcat mass.
const BOBCAT_MAX_MASS: f64 = 0.08;

/// Where a star is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    /// Below the hydrogen-burning limit: cooling for ever.
    Substellar,
    /// Still contracting onto the main sequence.
    PreMain,
    Main,
    /// Core hydrogen exhausted, not yet a giant.
    Subgiant,
    /// Climbing the red giant branch to its tip.
    GiantBranch,
    /// Burning helium in its core: the red clump, horizontal branch or a
    /// massive star's blue loop.
    HeliumBurning,
    /// The asymptotic giant branch, or a massive star's last stages.
    Asymptotic,
    /// Shedding its envelope on the way to becoming a white dwarf.
    PostAsymptotic,
    WhiteDwarf,
}

/// A star, in solar units and kelvin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Point {
    pub luminosity: f64,
    /// log10 of `luminosity`.
    pub log_luminosity: f64,
    pub radius: f64,
    pub kelvin: f64,
    /// Present mass, after mass loss.
    pub mass: f64,
    pub phase: Phase,
}

/// What a star of a birth mass, [Fe/H] and age is today.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum State {
    /// Still a star: on its track, a giant, or shedding its envelope.
    Star(Point),
    /// A white dwarf this long after leaving its track.
    WhiteDwarf { cooling_gyr: f64, point: Point },
    /// A neutron star or black hole: not a star.
    Remnant,
}

/// How a track ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    /// It outlives the table's ages.
    Time,
    WhiteDwarf,
    Collapse,
}

struct Mist {
    log_masses: Vec<f64>,
    fehs: Vec<f64>,
    points: usize,
    /// Kept indices of the primary points (see the script).
    primary: [usize; 10],
    /// Per track (mass-major, then [Fe/H]): last kept point and end.
    last: Vec<(usize, End)>,
    /// Per track and point: log10 age (Gyr), log L, log R, log present mass.
    nodes: Vec<[f32; 4]>,
    /// Per track and point: the largest log R so far.
    widest: Vec<f32>,
}

struct Cooling {
    masses: Vec<f64>,
    ages: (f64, f64, usize),
    /// Per white dwarf mass and cooling age: log L, log R.
    nodes: Vec<[f32; 2]>,
}

struct Substellar {
    masses: (f64, f64, usize),
    ages: (f64, f64, usize),
    nodes: Vec<[f32; 2]>,
}

struct Table {
    mist: Mist,
    cooling: Cooling,
    substellar: Substellar,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(BYTES).expect("embedded stellar track table"))
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let bytes = self
            .data
            .get(self.at..self.at + n)
            .ok_or("stellar track table is short")?;
        self.at += n;
        Ok(bytes)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<usize, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()) as usize)
    }
    fn u32(&mut self) -> Result<usize, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()) as usize)
    }
    fn i16(&mut self) -> Result<f32, String> {
        Ok((f64::from(i16::from_le_bytes(self.take(2)?.try_into().unwrap())) / SCALE) as f32)
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
}

fn parse(data: &[u8]) -> Result<Table, String> {
    if data.len() < 16 || &data[..8] != MAGIC {
        return Err("not a stellar track table".into());
    }
    let (body, tail) = data.split_at(data.len() - 8);
    let checksum = body.iter().fold(0xcbf29ce484222325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    });
    if checksum != u64::from_le_bytes(tail.try_into().unwrap()) {
        return Err("stellar track table checksum".into());
    }
    let mut r = Reader { data: body, at: 8 };
    let (masses, fehs, points) = (r.u32()?, r.u32()?, r.u32()?);
    let log_masses = (0..masses).map(|_| r.f64()).collect::<Result<_, _>>()?;
    let feh_values = (0..fehs).map(|_| r.f64()).collect::<Result<_, _>>()?;
    let mut primary = [0; 10];
    for p in &mut primary {
        *p = r.u16()?;
    }
    let mut last = Vec::with_capacity(masses * fehs);
    for _ in 0..masses * fehs {
        let index = r.u16()?;
        let end = match r.u8()? {
            1 => End::WhiteDwarf,
            2 => End::Collapse,
            _ => End::Time,
        };
        last.push((index, end));
    }
    let mut nodes = Vec::with_capacity(masses * fehs * points);
    for _ in 0..masses * fehs * points {
        nodes.push([r.f32()?, r.i16()?, r.i16()?, r.i16()?]);
    }
    let widest = nodes
        .chunks(points)
        .flat_map(|track| {
            track.iter().scan(f32::MIN, |widest, node| {
                *widest = widest.max(node[2]);
                Some(*widest)
            })
        })
        .collect();
    let (wd_count, wd_ages) = (r.u32()?, r.u32()?);
    let wd_range = (r.f64()?, r.f64()?);
    let mut wd_masses = Vec::with_capacity(wd_count);
    let mut wd_nodes = vec![[0.0; 2]; wd_count * wd_ages];
    for m in 0..wd_count {
        wd_masses.push(r.f64()?);
        for k in 0..wd_ages {
            wd_nodes[m * wd_ages + k][0] = r.i16()?;
        }
        for k in 0..wd_ages {
            wd_nodes[m * wd_ages + k][1] = r.i16()?;
        }
    }
    let (sub_masses, sub_ages) = (r.u32()?, r.u32()?);
    let sub_mass = (r.f64()?, r.f64()?);
    let sub_age = (r.f64()?, r.f64()?);
    let mut sub_nodes = vec![[0.0; 2]; sub_masses * sub_ages];
    for node in &mut sub_nodes {
        node[0] = r.i16()?;
    }
    for node in &mut sub_nodes {
        node[1] = r.i16()?;
    }
    if r.at != body.len() {
        return Err("stellar track table size".into());
    }
    Ok(Table {
        mist: Mist {
            log_masses,
            fehs: feh_values,
            points,
            primary,
            last,
            nodes,
            widest,
        },
        cooling: Cooling {
            masses: wd_masses,
            ages: (wd_range.0, wd_range.1, wd_ages),
            nodes: wd_nodes,
        },
        substellar: Substellar {
            masses: (sub_mass.0, sub_mass.1, sub_masses),
            ages: (sub_age.0, sub_age.1, sub_ages),
            nodes: sub_nodes,
        },
    })
}

/// Index and fraction along a regular axis, clamped into it.
fn regular(value: f64, (lo, hi, n): (f64, f64, usize)) -> (usize, f64) {
    let x = ((value - lo) / (hi - lo) * (n - 1) as f64).clamp(0.0, (n - 1) as f64);
    let i = (x as usize).min(n - 2);
    (i, x - i as f64)
}

/// Index and fraction along a sorted axis, clamped into it.
fn sorted(value: f64, axis: &[f64]) -> (usize, f64) {
    let i = axis
        .partition_point(|&v| v <= value)
        .clamp(1, axis.len() - 1)
        - 1;
    let t = ((value - axis[i]) / (axis[i + 1] - axis[i])).clamp(0.0, 1.0);
    (i, t)
}

/// The four tracks around a birth mass and [Fe/H], with their weights.
struct Corners {
    tracks: [usize; 4],
    weights: [f64; 4],
    /// The last point all four tracks reach.
    last: usize,
}

impl Mist {
    fn corners(&self, mass: f64, feh: f64) -> Corners {
        let (i, ti) = sorted(mass.log10(), &self.log_masses);
        let (f, tf) = sorted(feh, &self.fehs);
        let fehs = self.fehs.len();
        let tracks = [
            i * fehs + f,
            i * fehs + f + 1,
            (i + 1) * fehs + f,
            (i + 1) * fehs + f + 1,
        ];
        let weights = [
            (1.0 - ti) * (1.0 - tf),
            (1.0 - ti) * tf,
            ti * (1.0 - tf),
            ti * tf,
        ];
        let last = tracks
            .iter()
            .zip(weights)
            .filter(|(_, w)| *w > 0.0)
            .map(|(&t, _)| self.last[t].0)
            .min()
            .unwrap_or(0);
        Corners {
            tracks,
            weights,
            last,
        }
    }

    /// The four tracks' values at a point, blended.
    fn blend(&self, corners: &Corners, point: usize) -> [f64; 4] {
        let mut out = [0.0; 4];
        for (&track, &weight) in corners.tracks.iter().zip(&corners.weights) {
            if weight == 0.0 {
                continue;
            }
            let node = self.nodes[track * self.points + point];
            for (o, v) in out.iter_mut().zip(node) {
                *o += weight * f64::from(v);
            }
        }
        out
    }

    fn widest(&self, corners: &Corners, point: usize) -> f64 {
        corners
            .tracks
            .iter()
            .zip(&corners.weights)
            .map(|(&t, &w)| w * f64::from(self.widest[t * self.points + point]))
            .sum()
    }

    /// How the blended track ends: the heaviest-weighted corner's end.
    fn end(&self, corners: &Corners) -> End {
        let (best, _) = corners
            .tracks
            .iter()
            .zip(&corners.weights)
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap();
        self.last[*best].1
    }

    fn phase(&self, point: usize, log_g: f64) -> Phase {
        let p = &self.primary;
        match point {
            k if k < p[1] => Phase::PreMain,
            k if k < p[3] => Phase::Main,
            // Past the main sequence, a subgiant until its surface gravity
            // falls to a giant's.
            k if k < p[4] && log_g > 3.5 => Phase::Subgiant,
            k if k < p[4] => Phase::GiantBranch,
            k if k < p[6] => Phase::HeliumBurning,
            k if k < p[8] => Phase::Asymptotic,
            _ => Phase::PostAsymptotic,
        }
    }

    /// A star's values at a fractional point along its blended track.
    fn at(&self, corners: &Corners, point: f64) -> (f64, Point) {
        let k = (point.floor() as usize).min(corners.last.saturating_sub(1));
        let t = (point - k as f64).clamp(0.0, 1.0);
        let (a, b) = (self.blend(corners, k), self.blend(corners, k + 1));
        let v: [f64; 4] = std::array::from_fn(|i| a[i] + t * (b[i] - a[i]));
        let nearest = if t < 0.5 { k } else { k + 1 };
        (v[0], self.point(v, nearest))
    }

    fn point(&self, [_, log_l, log_r, log_m]: [f64; 4], nearest: usize) -> Point {
        let log_g = 4.437_851_18 + log_m - 2.0 * log_r;
        Point {
            luminosity: 10f64.powf(log_l),
            log_luminosity: log_l,
            radius: 10f64.powf(log_r),
            kelvin: super::SUN_TEMPERATURE_K * 10f64.powf(0.25 * log_l - 0.5 * log_r),
            mass: 10f64.powf(log_m),
            phase: self.phase(nearest, log_g),
        }
    }
}

impl Cooling {
    fn point(&self, mass: f64, cooling_gyr: f64) -> Point {
        let (i, ti) = sorted(mass, &self.masses);
        let log_age = (cooling_gyr.max(1e-12) * 1e9).log10();
        let (k, tk) = regular(log_age, self.ages);
        let n = self.ages.2;
        let node = |m: usize, a: usize| self.nodes[m * n + a];
        let mut v = [0.0; 2];
        for (m, a, w) in [
            (i, k, (1.0 - ti) * (1.0 - tk)),
            (i, k + 1, (1.0 - ti) * tk),
            (i + 1, k, ti * (1.0 - tk)),
            (i + 1, k + 1, ti * tk),
        ] {
            let node = node(m, a);
            v[0] += w * f64::from(node[0]);
            v[1] += w * f64::from(node[1]);
        }
        Point {
            luminosity: 10f64.powf(v[0]),
            log_luminosity: v[0],
            radius: 10f64.powf(v[1]),
            kelvin: super::SUN_TEMPERATURE_K * 10f64.powf(0.25 * v[0] - 0.5 * v[1]),
            mass,
            phase: Phase::WhiteDwarf,
        }
    }
}

impl Substellar {
    fn values(&self, mass: f64, age_gyr: f64) -> [f64; 2] {
        let (i, ti) = regular(mass.log10(), self.masses);
        let (k, tk) = regular((age_gyr.max(1e-9) * 1e9).log10(), self.ages);
        let n = self.ages.2;
        let mut v = [0.0; 2];
        for (m, a, w) in [
            (i, k, (1.0 - ti) * (1.0 - tk)),
            (i, k + 1, (1.0 - ti) * tk),
            (i + 1, k, ti * (1.0 - tk)),
            (i + 1, k + 1, ti * tk),
        ] {
            let node = self.nodes[m * n + a];
            v[0] += w * f64::from(node[0]);
            v[1] += w * f64::from(node[1]);
        }
        v
    }
}

fn substellar_point(log_l: f64, log_r: f64, mass: f64, phase: Phase) -> Point {
    Point {
        luminosity: 10f64.powf(log_l),
        log_luminosity: log_l,
        radius: 10f64.powf(log_r),
        kelvin: super::SUN_TEMPERATURE_K * 10f64.powf(0.25 * log_l - 0.5 * log_r),
        mass,
        phase,
    }
}

/// The star a birth mass, [Fe/H] and age make: on its track, a white dwarf,
/// or a remnant.
pub(crate) fn state(mass: f64, feh: f64, age_gyr: f64) -> State {
    let table = table();
    if mass < MIST_MIN_MASS {
        return State::Star(below_mist(table, mass, feh, age_gyr));
    }
    let mist = &table.mist;
    let corners = mist.corners(mass, feh);
    let log_age = age_gyr.max(1e-12).log10();
    let end_age = mist.blend(&corners, corners.last)[0];
    if log_age >= end_age {
        let last = mist.blend(&corners, corners.last);
        return match mist.end(&corners) {
            End::Collapse => State::Remnant,
            End::WhiteDwarf => {
                let cooling_gyr = age_gyr - 10f64.powf(end_age);
                let wd_mass = 10f64.powf(last[3]);
                State::WhiteDwarf {
                    cooling_gyr,
                    point: table.cooling.point(wd_mass, cooling_gyr),
                }
            }
            End::Time => State::Star(mist.point(last, corners.last)),
        };
    }
    // The last point younger than the star.
    let (mut lo, mut hi) = (0, corners.last);
    if log_age <= mist.blend(&corners, 0)[0] {
        return State::Star(mist.point(mist.blend(&corners, 0), 0));
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if mist.blend(&corners, mid)[0] <= log_age {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let (a, b) = (mist.blend(&corners, lo), mist.blend(&corners, hi));
    let t = ((log_age - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0);
    let v: [f64; 4] = std::array::from_fn(|i| a[i] + t * (b[i] - a[i]));
    State::Star(mist.point(v, if t < 0.5 { lo } else { hi }))
}

/// Below the lightest MIST track: Bobcat up to 0.08 solar masses, then a
/// bridge in log mass to the 0.1 solar mass track.
fn below_mist(table: &Table, mass: f64, feh: f64, age_gyr: f64) -> Point {
    if mass <= BOBCAT_MAX_MASS {
        let [log_l, log_r] = table.substellar.values(mass, age_gyr);
        let phase = if mass < 0.075 {
            Phase::Substellar
        } else {
            Phase::Main
        };
        return substellar_point(log_l, log_r, mass, phase);
    }
    let [l0, r0] = table.substellar.values(BOBCAT_MAX_MASS, age_gyr);
    let State::Star(top) = state(MIST_MIN_MASS, feh, age_gyr) else {
        unreachable!("the lightest MIST star outlives the table");
    };
    let t = (mass / BOBCAT_MAX_MASS).log10() / (MIST_MIN_MASS / BOBCAT_MAX_MASS).log10();
    let log_l = l0 + t * (top.log_luminosity - l0);
    let log_r = r0 + t * (top.radius.log10() - r0);
    substellar_point(log_l, log_r, mass, top.phase)
}

/// How long a star of this birth mass and [Fe/H] stays a star (to the end of
/// its track: white dwarf cooling or core collapse), in billions of years.
/// Infinite for a track that outlives the table.
pub(crate) fn life_gyr(mass: f64, feh: f64) -> f64 {
    if mass < MIST_MIN_MASS {
        return f64::INFINITY;
    }
    let mist = &table().mist;
    let corners = mist.corners(mass, feh);
    match mist.end(&corners) {
        End::Time => f64::INFINITY,
        _ => 10f64.powf(mist.blend(&corners, corners.last)[0]),
    }
}

/// How a star of this birth mass and [Fe/H] ends.
pub(crate) fn end(mass: f64, feh: f64) -> End {
    if mass < MIST_MIN_MASS {
        return End::Time;
    }
    let mist = &table().mist;
    mist.end(&mist.corners(mass, feh))
}

/// Luminosity on reaching the main sequence: the light a disc formed in.
pub(crate) fn zams_luminosity(mass: f64, feh: f64) -> f64 {
    let table = table();
    if mass < MIST_MIN_MASS {
        // Bridged stars and brown dwarfs: their light at 1 billion years.
        return below_mist(table, mass, feh, 1.0).luminosity;
    }
    let mist = &table.mist;
    let corners = mist.corners(mass, feh);
    10f64.powf(mist.blend(&corners, mist.primary[1].min(corners.last))[1])
}

/// The widest a star has been by this age, in solar radii: what it has
/// swallowed. For a white dwarf, its progenitor's widest.
pub(crate) fn widest_radius(mass: f64, feh: f64, age_gyr: f64) -> f64 {
    if mass < MIST_MIN_MASS {
        return below_mist(table(), mass, feh, age_gyr.min(0.001)).radius;
    }
    let mist = &table().mist;
    let corners = mist.corners(mass, feh);
    let log_age = age_gyr.max(1e-12).log10();
    let point = (0..=corners.last)
        .take_while(|&k| mist.blend(&corners, k)[0] <= log_age)
        .last()
        .unwrap_or(0);
    10f64.powf(mist.widest(&corners, point))
}

/// Points along every MIST track, for the population's plane.
pub(crate) fn points() -> usize {
    table().mist.points
}

/// A star's log10 age (Gyr) and values at a fractional point of its blended
/// track, or `None` past the track's end.
pub(crate) fn at_point(mass: f64, feh: f64, point: f64) -> Option<(f64, Point)> {
    let mist = &table().mist;
    let corners = mist.corners(mass.max(MIST_MIN_MASS), feh);
    (point <= corners.last as f64).then(|| mist.at(&corners, point))
}

/// A white dwarf of this mass this long after it formed.
pub(crate) fn white_dwarf(mass: f64, cooling_gyr: f64) -> Point {
    table().cooling.point(mass, cooling_gyr)
}

/// The white dwarf a star of this birth mass and [Fe/H] leaves: its present
/// mass at the end of its track.
pub(crate) fn white_dwarf_mass(mass: f64, feh: f64) -> f64 {
    let mist = &table().mist;
    let corners = mist.corners(mass.max(MIST_MIN_MASS), feh);
    10f64.powf(mist.blend(&corners, corners.last)[3])
}

#[cfg(test)]
mod tests;

// TEMPORARY shim while the generators move over.
pub(crate) fn point(mass: f64, age: f64) -> Point {
    match state(mass, 0.0, age) {
        State::Star(p) | State::WhiteDwarf { point: p, .. } => p,
        State::Remnant => white_dwarf(1.2, 0.0),
    }
}
pub(crate) fn on_track(mass: f64, age: f64) -> Option<Point> {
    match state(mass, 0.0, age) {
        State::Star(p) => Some(p),
        _ => None,
    }
}
