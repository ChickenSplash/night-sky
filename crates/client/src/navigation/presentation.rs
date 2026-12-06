//! Presentation layouts never modify orbital elements or simulation time.
use crate::Navigation;
use bevy::math::{DVec3, Quat};
use space_shared::{Planet, StarSystem};
use space_simulation::{AU_METRES, SUN_RADIUS_METRES};

/// Scene layout and preset framing, independent of camera tracking or free flight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresentationMode {
    #[default]
    Simulation,
    Table,
}

/// Camera range that frames a page's stars and planets in simulation mode.
pub fn fit_distance(system: &StarSystem, page: u32) -> f64 {
    space_simulation::system_extent_au(system, page).max(3.0) * 3.1 * AU_METRES
}

/// A row of planets to the right of their star, all at physical radii, one row
/// per star or pair they orbit. Spacing scales with the page's largest planet;
/// a large star shows only its right limb. Only the primary is shown.
pub struct TableLayout {
    pub unit: f64,
    first: f64,
    pitch: f64,
    pub left: f64,
    pub right: f64,
    /// Planet hosts, one per row, top to bottom.
    hosts: Vec<String>,
}

impl TableLayout {
    pub fn new(system: &StarSystem, page: u32) -> Self {
        let unit = system
            .on_page(page)
            .map(|p| p.radius_km * 1000.0)
            .fold(1.0e6, f64::max);
        let last = system
            .on_page(page)
            .map(|p| p.orbit_index)
            .max()
            .unwrap_or(0);
        let star = system
            .star(page)
            .map_or(SUN_RADIUS_METRES, |s| s.radius_solar * SUN_RADIUS_METRES);
        let pitch = 3.2 * unit;
        let first = star + 3.0 * unit;
        let right = first + f64::from(last) * pitch + 2.0 * unit;
        let left = if star < 5.0 * unit {
            -star - unit
        } else {
            star - unit
        };
        Self {
            unit,
            first,
            pitch,
            left,
            right,
            hosts: system.hosts(page).into_iter().map(str::to_owned).collect(),
        }
    }

    pub fn position(&self, planet: &Planet) -> DVec3 {
        let column = f64::from(planet.orbit_index);
        let row = self
            .hosts
            .iter()
            .position(|h| *h == planet.host)
            .unwrap_or(0);
        DVec3::new(
            self.first + column * self.pitch,
            0.0,
            row as f64 * self.row_pitch(),
        )
    }

    /// Distance between rows, leaving room for the labels below each.
    fn row_pitch(&self) -> f64 {
        5.0 * self.unit
    }

    /// Distance from the first row to the last.
    pub fn depth(&self) -> f64 {
        self.hosts.len().saturating_sub(1) as f64 * self.row_pitch()
    }
}

impl Navigation {
    pub fn focus_selected(&mut self) {
        let Some((page, radius_km)) = self
            .system()
            .and_then(|s| s.planets.get(self.selected_planet()?))
            .map(|planet| (planet.page(), planet.radius_km))
        else {
            return;
        };
        self.presentation_mode = PresentationMode::Simulation;
        self.page = page;
        self.rotation = Quat::from_rotation_y(0.3) * Quat::from_rotation_x(-0.85);
        self.following = true;
        self.fly = true;
        self.distance = radius_km * 1000.0 * 12.0;
        self.move_speed =
            (self.distance * 0.35).clamp(crate::scene::MIN_SPEED, crate::scene::MAX_SPEED);
    }

    /// Follow the selected craft from a few lengths away, in simulation mode.
    /// Camera placement tracks its system or local galactic frame.
    pub fn follow_craft(&mut self) {
        self.presentation_mode = PresentationMode::Simulation;
        self.rotation = Quat::from_rotation_y(0.3) * Quat::from_rotation_x(-0.85);
        self.following = true;
        self.fly = true;
        self.distance = crate::craft::FOLLOW_M;
        self.move_speed =
            (self.distance * 0.35).clamp(crate::scene::MIN_SPEED, crate::scene::MAX_SPEED);
    }

    pub fn preset(&mut self, presentation_mode: PresentationMode) {
        if self.visit.is_none() {
            return;
        }
        if presentation_mode == PresentationMode::Simulation {
            self.frame();
        } else {
            self.following = false;
            self.fly = true;
            self.presentation_mode = presentation_mode;
            if self.selected_star().is_some() {
                self.selection = None;
            }
        }
    }

    /// Keep a presentation preset framed on the visited system as it changes.
    pub fn fit_preset(&mut self) {
        let Some((target, distance, top_down)) =
            self.system().and_then(|system| self.framing(system))
        else {
            return;
        };
        self.target = target;
        self.distance = distance;
        if top_down {
            self.rotation = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        }
    }

    /// A preset's camera target, range and whether it looks straight down.
    fn framing(&self, system: &StarSystem) -> Option<(DVec3, f64, bool)> {
        match self.presentation_mode {
            PresentationMode::Simulation => None,
            PresentationMode::Table => {
                let layout = TableLayout::new(system, self.page);
                let aspect = self
                    .viewport
                    .as_ref()
                    .map(|v| v.physical_size.x as f64 / v.physical_size.y.max(1) as f64)
                    .unwrap_or(1.0);
                // The width fits every planet at its true radius. Leave vertical
                // room for the row's labels without giving a giant star more space.
                let width = layout.right - layout.left;
                let height = 7.0 * layout.unit + layout.depth();
                let distance = height.max(width / aspect) * 0.5 / self.tan_half_fov();
                Some((
                    DVec3::new(
                        (layout.left + layout.right) * 0.5,
                        0.0,
                        layout.unit + layout.depth() * 0.5,
                    ),
                    distance,
                    true,
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests;
