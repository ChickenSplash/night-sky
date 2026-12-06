//! One borderless readout shared by both breadcrumb trails.
mod atmosphere;
mod composition;
mod layered;
mod planet_layout;
mod presentation;
pub mod window;
use crate::format::number;
use crate::{
    Navigation,
    actions::UiCommand,
    craft::Now,
    navigation::objects::{self, ObjectRef},
    navigation::presentation::PresentationMode,
    stars::stream::Starfield,
    ui::kit::halo::{CURRENT, HOVER, HUD_LINE_GAP, LINK, halo_text, halo_wrapped_text},
};
use bevy::math::DVec3;
use bevy_egui::egui;
use presentation::{Fact, Section, Value};
use space_simulation::{
    LY_METRES,
    galaxy::{GalaxyModel, PC_METRES},
};

#[derive(Default)]
pub struct Cache {
    key: Option<(ObjectRef, Option<DVec3>)>,
    physical_revision: Option<space_shared::PhysicalRevision>,
    info: Info,
}

impl Cache {
    /// A star's facts include its motion once its position is known. A
    /// craft's change every frame, so are never kept. A planet's change with
    /// its loaded revision.
    pub(crate) fn get(
        &mut self,
        object: &ObjectRef,
        position_ly: Option<DVec3>,
        now: Now,
        active: Option<&space_shared::StarSystem>,
    ) -> &Info {
        // Loaded records may change without changing the object ID. Remote
        // inspection stays on generated facts.
        let physical_revision = match object {
            ObjectRef::Planet { id } => active
                .into_iter()
                .flat_map(|s| &s.planets)
                .find(|p| p.id == *id)
                .and_then(|p| p.initial_result.as_ref())
                .map(|r| r.revision.clone()),
            _ => None,
        };
        if self.key.as_ref() != Some(&(object.clone(), position_ly))
            || self.physical_revision != physical_revision
            || matches!(object, ObjectRef::Craft { .. })
        {
            self.info = describe_with(object, position_ly, now, active);
            self.key = Some((object.clone(), position_ly));
            self.physical_revision = physical_revision;
        }
        &self.info
    }
}

#[derive(Default)]
pub struct Info {
    pub title: String,
    /// Validated active regions, shared with the interactive interior window.
    interior: Option<space_shared::LayeredPlanet>,
    pub fields: Vec<Fact>,
    section: Section,
    pub note: String,
    /// Galactocentric, km/s, for a located star or system.
    velocity_kms: Option<[f64; 3]>,
}

impl Info {
    fn fact(&mut self, label: &str, value: impl Into<String>) {
        // Compatibility adapter for non-planet readouts with dynamic labels.
        self.field(&label.to_lowercase().replace(' ', "_"), label, None, value);
    }
    fn field(
        &mut self,
        id: &str,
        label: &str,
        unit: Option<&'static str>,
        value: impl Into<String>,
    ) {
        self.fields.push(Fact {
            id: id.into(),
            section: self.section,
            label: label.into(),
            unit,
            value: Value::Known(value.into()),
        });
    }
    fn unknown(&mut self, id: &str, label: &str, reason: &str) {
        self.fields.push(Fact {
            id: id.into(),
            section: self.section,
            label: label.into(),
            unit: None,
            value: Value::Unknown(reason.into()),
        });
    }
    pub fn rows(&self) -> impl Iterator<Item = (&str, &str)> {
        self.fields
            .iter()
            .map(|f| (f.label.as_str(), f.value.text()))
    }
}

/// Where an inspected star or system is, in light years from home, if known.
pub(crate) fn position_ly(
    object: &ObjectRef,
    nav: &Navigation,
    field: &Starfield,
) -> Option<DVec3> {
    match object {
        ObjectRef::Star { id } | ObjectRef::Barycentre { id } => {
            crate::navigation::galaxy_nav::selectable_star(nav, field, id)
                .map(|star| star.position_ly)
        }
        _ => None,
    }
}

/// `position_ly` is the system's, from home, when known.
#[cfg(test)]
pub fn describe(object: &ObjectRef, position_ly: Option<DVec3>, now: Now) -> Info {
    describe_with(object, position_ly, now, None)
}

fn describe_with(
    object: &ObjectRef,
    position_ly: Option<DVec3>,
    now: Now,
    active: Option<&space_shared::StarSystem>,
) -> Info {
    use crate::format::{luminosity_text, mass_text, period_text, rotation_text, star_radius_text};
    let mut info = Info::default();
    match object {
        ObjectRef::Galaxy => {
            let model = space_simulation::galaxy::GalaxyModel::milky_way();
            info.title = "Milky Way".into();
            info.fact("Star systems", format!("{:.0} billion", model.stars / 1e9));
            info.fact(
                "Model boundary radius",
                format!("{:.0} kpc", model.radius_pc / 1000.0),
            );
            info.fact(
                "Central black hole",
                format!("{:.1} million solar masses", model.black_hole_solar / 1e6),
            );
            info.fact(
                "Rotation at home",
                format!(
                    "{:.0} km/s",
                    model.circular_speed_kms(model.home_pc[0].hypot(model.home_pc[2]))
                ),
            );
            info.note = "Simulation model · not catalogue measurements".into();
        }
        ObjectRef::Star { id } | ObjectRef::Barycentre { id } => {
            let key = space_simulation::star::multiple::system_key(id);
            if let Some(system) = objects::system(key) {
                let name = space_simulation::galaxy::cells::catalogue_name(key);
                let velocity = position_ly.map(|at| velocity_kms(key, at));
                // The system as a whole is its outermost barycentre.
                let member = if id == key {
                    system.root().unwrap_or(key).to_owned()
                } else {
                    id.clone()
                };
                if let Some(pair) = system.barycentre(&member) {
                    info.title = objects::member_label(&name, &pair.component);
                    pair_facts(&mut info, &system, pair, id == key);
                } else if let Some(star) = system
                    .stars
                    .iter()
                    .find(|star| star.id == member)
                    .or_else(|| system.primary())
                {
                    info.title = objects::member_label(&name, &star.component);
                    info.fact("Type", format!("{} · {}", star.kind, star.spectral));
                    info.fact(
                        "Mass",
                        format!("{} solar masses", number(star.mass_solar, 2)),
                    );
                    info.fact("Radius", star_radius_text(star.radius_solar));
                    info.fact(
                        "Flattening",
                        crate::format::flattening_text(
                            space_simulation::star_shape(star).flattening(),
                        ),
                    );
                    info.fact(
                        "Temperature",
                        format!("{} K", number(star.temperature_k, 0)),
                    );
                    info.fact(
                        "Luminosity",
                        format!("{} solar", luminosity_text(star.luminosity_solar)),
                    );
                    info.fact("Age", format!("{} billion years", number(star.age_gyr, 2)));
                    info.fact("Metallicity", format!("[Fe/H] {:+.2}", star.metallicity));
                    info.fact("Rotation", rotation_text(star.spin.period_hours));
                    info.fact("Axial tilt", crate::format::tilt_text(star.spin.tilt_rad));
                    if let Some(pair) = system.pair_of(&star.id) {
                        let other = pair.members.iter().find(|m| **m != star.id);
                        let partner = other.map_or("", |m| member_component(&system, m));
                        info.fact("Companion", objects::member_label(&name, partner));
                        info.fact(
                            "Separation",
                            crate::format::au_text(pair.orbit.semi_major_au),
                        );
                    }
                }
                if let Some(velocity) = velocity {
                    motion_facts(&mut info, velocity);
                }
            }
        }
        ObjectRef::Planet { id } => {
            if let Some(star) = objects::parent_star(id)
                && let Some(system) = active
                    .filter(|s| s.planets.iter().any(|p| p.id == *id))
                    .map(std::borrow::Cow::Borrowed)
                    .or_else(|| objects::system(star).map(std::borrow::Cow::Owned))
                && let Some(planet) = system.planets.iter().find(|planet| planet.id == *id)
            {
                let days = space_simulation::planet_period(&system, planet) / 86400.0;
                info.title = planet.designation.clone();
                if space_simulation::system::physical::validate(planet).is_ok() {
                    info.interior = planet.initial_result.as_ref().map(|r| r.record.clone());
                }
                info.field("planet.class", "Type", None, planet.class.clone());
                if !system.barycentres.is_empty() {
                    let host: Vec<_> = member_component(&system, &planet.host)
                        .chars()
                        .map(String::from)
                        .collect();
                    info.field(
                        "orbit.host",
                        "Orbits",
                        None,
                        match host.split_last() {
                            Some((last, rest)) if !rest.is_empty() => {
                                format!("Stars {} and {last}", rest.join(", "))
                            }
                            _ => format!("Star {}", host.concat()),
                        },
                    );
                }
                info.field(
                    "planet.mass",
                    "Mass",
                    Some(if planet.mass_earth >= 31.783 {
                        "Jupiter masses"
                    } else {
                        "Earth masses"
                    }),
                    mass_text(planet.mass_earth),
                );
                info.field(
                    "planet.radius",
                    "Radius",
                    Some("km"),
                    format!("{} km", number(planet.radius_km, 0)),
                );
                composition::facts(&mut info, planet);
                info.section = Section::Orbit;
                info.field(
                    "rotation.flattening",
                    "Flattening",
                    Some("fraction"),
                    crate::format::flattening_text(
                        space_simulation::planet_shape(planet).flattening(),
                    ),
                );
                info.section = Section::Orbit;
                info.field(
                    "orbit.distance",
                    "Orbital distance",
                    Some("AU"),
                    format!("{} AU", number(planet.orbit.semi_major_au, 3)),
                );
                info.field(
                    "orbit.period",
                    "Orbital period",
                    Some(if days >= 730.0 { "years" } else { "days" }),
                    period_text(days),
                );
                info.field(
                    "orbit.eccentricity",
                    "Eccentricity",
                    Some("fraction"),
                    format!("{:.3}", planet.orbit.eccentricity),
                );
                info.section = Section::Orbit;
                info.field(
                    "rotation.period",
                    "Rotation",
                    if planet.spin.locked {
                        None
                    } else {
                        Some(if planet.spin.period_hours < 2.0 {
                            "minutes"
                        } else if planet.spin.period_hours < 48.0 {
                            "hours"
                        } else if planet.spin.period_hours / 24.0 < 730.0 {
                            "days"
                        } else {
                            "years"
                        })
                    },
                    if planet.spin.locked {
                        "Tidally locked".into()
                    } else {
                        rotation_text(planet.spin.period_hours)
                    },
                );
                if let Some([turns, orbits]) = planet.spin.resonance {
                    info.field(
                        "rotation.resonance",
                        "Spin-orbit resonance",
                        None,
                        format!("{turns}:{orbits} ({turns} turns every {orbits} orbits)"),
                    );
                }
                info.field(
                    "rotation.tilt",
                    "Axial tilt",
                    Some("degrees"),
                    crate::format::tilt_text(planet.spin.tilt_rad),
                );
                info.section = Section::Orbit;
                if let Some([p, q]) = planet.resonance {
                    info.field(
                        "orbit.resonance",
                        "Resonance",
                        None,
                        format!("{p}:{q} with inner neighbour"),
                    );
                }
                if let Some(history) = planet.history {
                    let now = planet.orbit.semi_major_au;
                    // Placement shifts orbits a little from where they
                    // formed; only migration through the disc moves a
                    // planet this far in.
                    if history.formed_au >= 1.5 * now {
                        info.field(
                            "orbit.formed",
                            "Formed at",
                            None,
                            format!(
                                "{} (migrated inward)",
                                crate::format::au_text(history.formed_au)
                            ),
                        );
                    }
                    if history.mergers > 0 {
                        info.field(
                            "orbit.mergers",
                            "Collisions",
                            None,
                            match history.mergers {
                                1 => "Merged with 1 planet after formation".to_owned(),
                                n => format!("Merged with {n} planets after formation"),
                            },
                        );
                    }
                }
                atmosphere::facts(&mut info, planet.environment.as_ref());
                planet_layout::organise(&mut info, planet);
                info.section = Section::Overview;
            }
        }
        ObjectRef::Craft { id } => {
            if let Some(live) = now.get(id) {
                let (title, rows) = crate::craft::facts(live, now.seconds);
                info.title = title;
                for (label, value) in rows {
                    info.fact(&label, value);
                }
                info.note = "Player-made · simulated live".into();
            }
        }
    }
    if info.title.is_empty() {
        info.title = "Object unavailable".into();
    }
    info.fields.sort_by_key(|field| field.section);
    info
}

/// A system's galactocentric velocity in km/s, from its position from home.
fn velocity_kms(key: &str, position_ly: DVec3) -> [f64; 3] {
    let home = DVec3::from_array(GalaxyModel::milky_way().home_pc);
    let position_pc = home + position_ly * (LY_METRES / PC_METRES);
    space_simulation::galaxy::kinematics::system_velocity_kms(key, position_pc.to_array())
}

fn motion_facts(info: &mut Info, velocity: [f64; 3]) {
    info.fact(
        "Galactic velocity",
        format!("{} km/s", number(DVec3::from_array(velocity).length(), 0)),
    );
    info.velocity_kms = Some(velocity);
}

/// Letters of a star or barycentre within its system.
fn member_component<'a>(system: &'a space_shared::StarSystem, id: &'a str) -> &'a str {
    system.barycentre(id).map_or_else(
        || space_simulation::star::multiple::member_letters(id),
        |pair| pair.component.as_str(),
    )
}

/// A pair's orbit, and for a whole system what it holds.
fn pair_facts(
    info: &mut Info,
    system: &space_shared::StarSystem,
    pair: &space_shared::Barycentre,
    whole: bool,
) {
    use crate::format::{luminosity_text, period_text};
    let stars: Vec<_> = system
        .stars
        .iter()
        .filter(|star| pair.component.contains(star.component.as_str()))
        .collect();
    let kind = match stars.len() {
        2 => "Binary",
        3 => "Triple",
        _ => "Quadruple",
    };
    info.fact(
        "Type",
        if whole {
            format!("{kind} star system")
        } else {
            "Pair within its system".into()
        },
    );
    for star in &stars {
        info.fact(
            &format!("Star {}", star.component),
            format!("{} · {}", star.kind, star.spectral),
        );
    }
    let [first, second] = pair.members.each_ref().map(|m| member_component(system, m));
    info.fact("Pair", format!("{first} and {second}"));
    let mass = system.member_mass(&pair.id);
    info.fact("Total mass", format!("{} solar masses", number(mass, 2)));
    let light: f64 = stars.iter().map(|s| s.luminosity_solar).sum();
    info.fact("Luminosity", format!("{} solar", luminosity_text(light)));
    info.fact(
        "Separation",
        crate::format::au_text(pair.orbit.semi_major_au),
    );
    let days = space_simulation::period_seconds(&pair.orbit, mass) / 86_400.0;
    info.fact("Orbital period", period_text(days));
    info.fact("Eccentricity", format!("{:.3}", pair.orbit.eccentricity));
}

/// A one-click equivalent of a scene gesture on the inspected object.
pub struct Action {
    pub label: String,
    /// Already showing this, so it would only reframe.
    pub current: bool,
    pub command: UiCommand,
}

/// Unreachable actions are left out rather than shown doing nothing.
pub fn actions(object: &ObjectRef, nav: &Navigation, field: &Starfield, now: Now) -> Vec<Action> {
    let visited_star = nav.location().map(|system| system.id.clone());
    match object {
        ObjectRef::Galaxy => vec![Action {
            label: "View from above".into(),
            current: false,
            command: UiCommand::ViewGalaxy,
        }],
        ObjectRef::Star { id } | ObjectRef::Barycentre { id } => {
            // Any member acts for its whole system.
            let id = &space_simulation::star::multiple::system_key(id).to_owned();
            if !crate::navigation::galaxy_nav::reachable(nav, field, id) {
                return Vec::new();
            }
            let here = visited_star.as_deref() == Some(id.as_str());
            let showing = |mode| {
                nav.presentation_mode == mode
                    && nav.system().is_some_and(|system| system.id.clone() == *id)
            };
            let visit = |label: &str, presentation_mode| Action {
                label: label.into(),
                current: presentation_mode != PresentationMode::Simulation
                    && showing(presentation_mode),
                command: UiCommand::VisitStar {
                    id: id.clone(),
                    presentation_mode,
                },
            };
            vec![
                visit(
                    if here {
                        "Frame system"
                    } else {
                        "Fly to system"
                    },
                    PresentationMode::Simulation,
                ),
                visit("Table view", PresentationMode::Table),
            ]
        }
        ObjectRef::Planet { id } => {
            let local = nav
                .system()
                .is_some_and(|system| system.planets.iter().any(|planet| planet.id == *id));
            let reachable = local
                || objects::parent_star(id)
                    .is_some_and(|star| crate::navigation::galaxy_nav::reachable(nav, field, star));
            if !reachable {
                return Vec::new();
            }
            let following = nav.following
                && matches!(&nav.selection, Some(crate::Selection::Planet(planet)) if planet == id);
            vec![Action {
                label: "Fly to planet".into(),
                current: following,
                command: UiCommand::FlyToPlanet { planet: id.clone() },
            }]
        }
        ObjectRef::Craft { id } => {
            let Some(live) = now.get(id) else {
                return Vec::new();
            };
            vec![Action {
                label: format!("Follow {}", live.craft.kind.label().to_lowercase()),
                current: nav.following && nav.selected_craft() == Some(id.as_str()),
                command: UiCommand::FlyToCraft { id: id.clone() },
            }]
        }
    }
}

/// Read-only developer view of the very same facts and available UI actions.
/// Unreachable actions remain omitted.
pub fn readout(
    object: &ObjectRef,
    nav: &Navigation,
    field: &Starfield,
    cache: &mut Cache,
    now: Now,
) -> serde_json::Value {
    use serde_json::json;
    let position = position_ly(object, nav, field);
    let info = cache.get(object, position, now, nav.system());
    let export = |action: Action, group: &str| {
        json!({
            "label": action.label, "current": action.current, "available": true,
            "group": group, "kind": "command",
            "commands": [action.command],
        })
    };
    let buttons: Vec<_> = actions(object, nav, field, now)
        .into_iter()
        .map(|action| export(action, "navigation"))
        .collect();
    json!({
        "object": object,
        "title": info.title,
        "facts": info.rows().map(|(label, value)| json!({"label": label, "value": value})).collect::<Vec<_>>(),
        "fields": info.fields,
        "note": info.note, "actions": buttons,
        "velocity_kms": info.velocity_kms,
    })
}

/// Clickable halo text, white when already showing what it would do.
fn action_text(ui: &mut egui::Ui, action: &Action) -> bool {
    halo_text(ui, &action.label, egui::Sense::click(), |response| {
        if response.hovered() {
            HOVER
        } else if action.current {
            CURRENT
        } else {
            LINK
        }
    })
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .clicked()
}

/// The scene readout stays compact; physical detail belongs in the object window
/// and the full shared data remains available to browser/developer consumers.
fn scene_field(field: &Fact, object: &ObjectRef) -> bool {
    !matches!(object, ObjectRef::Planet { .. })
        || matches!(
            field.id.as_str(),
            "planet.class" | "planet.mass" | "planet.radius" | "composition.gravity"
        )
        || field.section == Section::Orbit
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    object: &ObjectRef,
    nav: &Navigation,
    field: &Starfield,
    cache: &mut Cache,
    now: Now,
    out: &mut Vec<UiCommand>,
) {
    let position = position_ly(object, nav, field);
    cache.get(object, position, now, nav.system());
    let width = ui.available_width().min(480.0);
    halo_wrapped_text(ui, &cache.info.title, width, CURRENT);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        for section in Section::ALL {
            let fields: Vec<_> = cache
                .info
                .fields
                .iter()
                .filter(|f| f.section == section && scene_field(f, object))
                .collect();
            if fields.is_empty() {
                continue;
            }
            if matches!(object, ObjectRef::Planet { .. }) {
                ui.add_space(HUD_LINE_GAP);
                halo_wrapped_text(ui, section.label(), width, LINK);
            }
            for field in fields {
                ui.horizontal(|ui| {
                    let label_width = (width * 0.4).min(150.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(label_width, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_min_width(label_width);
                            halo_wrapped_text(ui, &field.label, label_width, LINK);
                        },
                    );
                    halo_wrapped_text(ui, field.value.text(), width - label_width - 16.0, CURRENT);
                });
            }
        }
    });
    if !cache.info.note.is_empty() {
        halo_wrapped_text(ui, &cache.info.note, width, LINK);
    }
    let actions = actions(object, nav, field, now);
    if !actions.is_empty() {
        ui.add_space(HUD_LINE_GAP);
        ui.horizontal_wrapped(|ui| {
            ui.set_max_width(width);
            for (index, action) in actions.into_iter().enumerate() {
                if index > 0 {
                    halo_text(ui, "·", egui::Sense::hover(), |_| LINK);
                }
                if action_text(ui, &action) {
                    out.push(action.command);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_planet_readout_filters_details_without_removing_shared_facts() {
        let systems = space_simulation::fixtures::all();
        for planet in systems.iter().flat_map(|s| &s.planets) {
            let object = ObjectRef::Planet {
                id: planet.id.clone(),
            };
            let info = describe(&object, None, Now::none());
            let shown: Vec<_> = info
                .fields
                .iter()
                .filter(|f| scene_field(f, &object))
                .collect();
            for id in [
                "planet.class",
                "planet.mass",
                "planet.radius",
                "composition.gravity",
            ] {
                assert!(shown.iter().any(|f| f.id == id), "{id}");
            }
            assert!(
                shown
                    .iter()
                    .all(|f| matches!(f.section, Section::Overview | Section::Orbit))
            );
            assert!(!shown.iter().any(|f| f.id.starts_with("atmosphere.")
                || f.id.starts_with("result.")
                || f.id.starts_with("layered.")));
            assert!(info.fields.iter().any(|f| f.id == "atmosphere.pressure"));
            assert!(
                info.fields
                    .iter()
                    .any(|f| f.section == Section::Composition)
            );
        }
    }

    #[test]
    fn typed_planet_fields_share_ids_sections_units_values_and_unknowns() {
        let mut system = space_simulation::fixtures::single();
        let index = system
            .planets
            .iter()
            .position(|p| {
                p.environment
                    .as_ref()
                    .is_some_and(|e| e.atmosphere.is_some())
            })
            .unwrap();
        let object = ObjectRef::Planet {
            id: system.planets[index].id.clone(),
        };
        let info = describe(&object, None, Now::none());
        let mut ids = std::collections::HashSet::new();
        for field in &info.fields {
            assert!(ids.insert(&field.id), "duplicate field {}", field.id);
            assert!(!field.value.text().is_empty());
        }
        for section in Section::ALL {
            assert!(
                info.fields.iter().any(|f| f.section == section),
                "{section:?}"
            );
        }
        let density = info
            .fields
            .iter()
            .find(|f| f.id == "composition.density")
            .unwrap();
        assert_eq!(density.unit, Some("kg/m³"));
        assert!(matches!(density.value, Value::Known(_)));
        let exported = readout(
            &object,
            &Navigation::default(),
            &Starfield::default(),
            &mut Cache::default(),
            Now::none(),
        );
        assert_eq!(
            exported["fields"],
            serde_json::to_value(&info.fields).unwrap()
        );
        let mut relabelled = info.fields.clone();
        relabelled[0].label = "Translated display label".into();
        assert_eq!(info.fields[0].id, relabelled[0].id);
        system.planets[index].physical = None;
        let unknown = describe_with(&object, None, Now::none(), Some(&system));
        assert!(
            unknown
                .fields
                .iter()
                .any(|f| f.id == "composition.density" && matches!(f.value, Value::Unknown(_)))
        );
        assert!(!unknown.rows().any(|(_, value)| value == "0.0 kg/m³"));
    }

    #[test]
    fn migration_and_mergers_show_only_when_they_happened() {
        let mut system = space_simulation::fixtures::single();
        let object = ObjectRef::Planet {
            id: system.planets[0].id.clone(),
        };
        let shown = |system: &space_shared::StarSystem, id: &str| {
            describe_with(&object, None, Now::none(), Some(system))
                .fields
                .iter()
                .any(|f| f.id == id)
        };
        let a = system.planets[0].orbit.semi_major_au;
        system.planets[0].history = Some(space_shared::History {
            formed_au: 1.1 * a,
            mergers: 0,
        });
        assert!(!shown(&system, "orbit.formed"));
        assert!(!shown(&system, "orbit.mergers"));
        system.planets[0].history = Some(space_shared::History {
            formed_au: 4.0 * a,
            mergers: 2,
        });
        assert!(shown(&system, "orbit.formed"));
        assert!(shown(&system, "orbit.mergers"));
    }

    #[test]
    fn spin_orbit_resonances_are_named() {
        let mut system = space_simulation::fixtures::single();
        let object = ObjectRef::Planet {
            id: system.planets[0].id.clone(),
        };
        system.planets[0].spin.locked = false;
        system.planets[0].spin.resonance = Some([3, 2]);
        let info = describe_with(&object, None, Now::none(), Some(&system));
        assert!(
            info.rows()
                .any(|(label, value)| label == "Spin-orbit resonance" && value.starts_with("3:2"))
        );
    }

    #[test]
    fn developer_readout_matches_facts_and_action_commands_for_each_object_kind() {
        let system = &space_simulation::fixtures::multiple();
        let mut nav = Navigation::default();
        let position = space_simulation::galaxy::cells::Sky::default()
            .star(&system.id)
            .unwrap()
            .position_pc;
        nav.charted.insert(system.id.clone(), position);
        let field = Starfield::default();
        let fleet = crate::craft::Fleet::default();
        let now = Now {
            fleet: &fleet,
            seconds: 0.0,
        };
        let star = system.id.clone();
        let mut objects = vec![
            ObjectRef::Galaxy,
            ObjectRef::Star { id: star },
            ObjectRef::Planet {
                id: system.planets[0].id.clone(),
            },
        ];
        if let Some(pair) = system.barycentres.first() {
            objects.push(ObjectRef::Barycentre {
                id: pair.id.clone(),
            });
        }
        let mut cache = Cache::default();
        for object in objects {
            let exported = readout(&object, &nav, &field, &mut cache, now);
            let info = describe(&object, position_ly(&object, &nav, &field), now);
            assert_eq!(exported["title"], info.title);
            // A charted star is located, so its motion is known.
            if matches!(object, ObjectRef::Star { .. }) {
                assert_eq!(exported["velocity_kms"].as_array().unwrap().len(), 3);
                assert!(info.rows().any(|(label, _)| label == "Galactic velocity"));
            }
            assert_eq!(
                exported["facts"].as_array().unwrap().len(),
                info.fields.len()
            );
            for (fact, (label, value)) in exported["facts"]
                .as_array()
                .unwrap()
                .iter()
                .zip(info.rows())
            {
                assert_eq!(fact["label"], label);
                assert_eq!(fact["value"], value);
            }
            let buttons: Vec<_> = exported["actions"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|button| button["group"] == "navigation")
                .collect();
            for (button, action) in buttons.iter().zip(actions(&object, &nav, &field, now)) {
                assert_eq!(button["label"], action.label);
                assert_eq!(button["current"], action.current);
                assert_eq!(button["available"], true);
                let parsed =
                    crate::devtools::command_line::parse(&button["commands"][0].to_string())
                        .unwrap();
                assert_eq!(parsed, action.command);
            }
            assert_eq!(buttons.len(), actions(&object, &nav, &field, now).len());
        }
    }

    #[test]
    fn unreachable_actions_are_omitted() {
        let nav = Navigation::default();
        let field = Starfield::default();
        let fleet = crate::craft::Fleet::default();
        let now = Now {
            fleet: &fleet,
            seconds: 0.0,
        };
        let mut cache = Cache::default();
        let unreachable = inspection_for_unreachable();
        let exported = readout(&unreachable, &nav, &field, &mut cache, now);
        assert_eq!(exported["actions"], serde_json::json!([]));
    }

    #[test]
    fn inspection_uses_the_loaded_revision_and_refreshes_without_a_worker_status_change() {
        let mut active = space_simulation::fixtures::single();
        let id = active.planets[0].id.clone();
        let object = ObjectRef::Planet { id };
        active.planets[0].designation = "Loaded revision".into();
        let mut cache = Cache::default();
        let first = cache.get(&object, None, Now::none(), Some(&active));
        assert_eq!(first.title, "Loaded revision");
        assert!(first.fields.iter().any(|f| f.id == "result.status"));
        active.planets[0].designation = "Next revision".into();
        active.planets[0]
            .initial_result
            .as_mut()
            .unwrap()
            .revision
            .model = "next model".into();
        let next = cache.get(&object, None, Now::none(), Some(&active));
        assert_eq!(next.title, "Next revision");
        assert!(
            next.fields
                .iter()
                .any(|f| f.id == "result.revision" && f.value.text() == "next model")
        );
    }

    fn inspection_for_unreachable() -> ObjectRef {
        ObjectRef::Star {
            id: "g100.0.0".into(),
        }
    }
}
