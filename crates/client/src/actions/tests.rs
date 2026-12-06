use super::*;
use space_simulation::{
    fixtures,
    galaxy::cells::{Sky, parse_cell_star},
    galaxy::stream::{StarCell, StarPoint},
};

#[test]
fn breadcrumb_selections_replace_selection_without_moving_the_camera() {
    use crate::navigation::objects::{ObjectRef, selection_command};
    let system = fixtures::single();
    let id = system.planets[0].id.clone();
    let mut app = run(vec![]);
    let position = Sky::default().star(&system.id).unwrap().position_pc;
    app.world_mut()
        .resource_mut::<Navigation>()
        .charted
        .insert(system.id.clone(), position);
    let before = (
        nav(&app).target,
        nav(&app).eye,
        nav(&app).distance,
        nav(&app).page,
    );
    send(&mut app, vec![UiCommand::Inspect { planet: id.clone() }]);
    assert_eq!(nav(&app).selection, Some(Selection::Planet(id.clone())));
    assert!(nav(&app).visit.is_none() && !nav(&app).fly && !nav(&app).following);
    assert_eq!(nav(&app).selected_planet(), None);
    let star = crate::navigation::objects::parent_star(&id)
        .unwrap()
        .to_owned();
    for object in [
        ObjectRef::Galaxy,
        ObjectRef::Star { id: star },
        ObjectRef::Planet { id: id.clone() },
    ] {
        // Repeated breadcrumb clicks only select, never visit or follow.
        for _ in 0..2 {
            send(&mut app, vec![selection_command(&object)]);
            assert_eq!(nav(&app).selection.as_ref().unwrap().object(), object);
        }
        let location = crate::ui::breadcrumb::trail(nav(&app));
        assert_eq!(
            crate::ui::breadcrumb::inspector_object(nav(&app), &location),
            object
        );
        assert_eq!(
            (
                nav(&app).target,
                nav(&app).eye,
                nav(&app).distance,
                nav(&app).page
            ),
            before
        );
        assert!(!nav(&app).fly && !nav(&app).following && nav(&app).visit.is_none());
    }
}

#[test]
fn an_unstreamed_generated_planet_can_be_selected_by_id() {
    use space_simulation::{galaxy::GalaxyModel, galaxy::cells::Cell};
    let cell = Cell::containing(10, GalaxyModel::milky_way().home_pc).unwrap();
    let star = Sky::default().cell_star_at(cell, 0).unwrap().id;
    let system = crate::navigation::galaxy_nav::generated(&star, bevy::math::DVec3::ZERO).unwrap();
    let id = system.planets[0].id.clone();
    let app = run(vec![UiCommand::Inspect { planet: id.clone() }]);
    assert_eq!(nav(&app).selection, Some(Selection::Planet(id.clone())));
    assert!(nav(&app).visit.is_none());
    let trail = crate::ui::breadcrumb::selection_trail(nav(&app), crate::craft::Now::none());
    assert_eq!(trail.last().unwrap().label, system.planets[0].designation);
    let info = crate::ui::inspector::describe(
        &crate::navigation::objects::ObjectRef::Planet { id },
        None,
        crate::craft::Now::none(),
    );
    assert_eq!(info.title, system.planets[0].designation);
    assert!(info.rows().any(|(label, _)| label == "Mass"));
}

#[test]
fn selecting_a_search_star_never_travels_even_when_selected_again() {
    use space_simulation::{galaxy::GalaxyModel, galaxy::cells::Cell};
    let cell = Cell::containing(10, GalaxyModel::milky_way().home_pc).unwrap();
    let point = Sky::default().cell_star_at(cell, 0).unwrap();
    let mut app = run(vec![]);
    app.world_mut()
        .resource_mut::<Navigation>()
        .charted
        .insert(point.id.clone(), point.position_pc);
    let before = (
        nav(&app).target,
        nav(&app).eye,
        nav(&app).distance,
        nav(&app).visit.clone(),
    );
    for _ in 0..2 {
        send(
            &mut app,
            vec![UiCommand::SelectStar {
                id: point.id.clone(),
            }],
        );
        assert_eq!(
            nav(&app).selection.as_ref().unwrap().object(),
            crate::navigation::objects::ObjectRef::Star {
                id: point.id.clone()
            }
        );
        assert_eq!(
            (
                nav(&app).target,
                nav(&app).eye,
                nav(&app).distance,
                nav(&app).visit.clone()
            ),
            before
        );
        assert!(!nav(&app).fly);
    }
    send(&mut app, vec![UiCommand::Up]);
    assert!(nav(&app).selection.is_none());
}

#[test]
fn galaxy_selection_stops_tracking_and_keeps_the_visit() {
    let system = fixtures::single();
    let id = system.planets[0].id.clone();
    let mut app = run(vec![]);
    {
        let mut nav = app.world_mut().resource_mut::<Navigation>();
        nav.arrive(system.clone());
        nav.arrived = true;
        nav.select(Some(Selection::Planet(id)));
        nav.following = true;
    }
    send(&mut app, vec![UiCommand::SelectGalaxy]);
    assert_eq!(nav(&app).selection, Some(Selection::Galaxy));
    assert!(!nav(&app).following);
    assert_eq!(nav(&app).system().map(|s| &s.id), Some(&system.id));
}

#[test]
fn check_refuses_exactly_the_commands_apply_would_ignore() {
    let system = fixtures::single();
    let star = system.id.clone();
    let planet = system.planets[0].id.clone();
    let mut app = run(vec![]);
    stream(&mut app, &star);
    let check = |app: &App, command: &UiCommand| {
        command.check(
            nav(app),
            app.world().resource::<crate::stars::stream::Starfield>(),
            app.world().resource::<crate::craft::Fleet>(),
        )
    };
    let state = |app: &App| {
        let nav = nav(app);
        format!(
            "{:?} {:?} {} {} {:?} {:?} {} {}",
            nav.target,
            nav.eye,
            nav.distance,
            nav.page,
            nav.selection,
            nav.presentation_mode,
            nav.visit.is_some(),
            nav.following
        )
    };
    let refused = [
        (UiCommand::PickStar { id: "nope".into() }, "not loaded"),
        (
            UiCommand::Inspect {
                planet: "nope/1".into(),
            },
            "Unknown planet",
        ),
        (
            UiCommand::VisitStar {
                id: "nope".into(),
                presentation_mode: PresentationMode::Simulation,
            },
            "not loaded, visited",
        ),
        (
            UiCommand::FlyToPlanet {
                planet: "nope".into(),
            },
            "Unknown planet",
        ),
        (
            UiCommand::SetPresentationMode {
                presentation_mode: PresentationMode::Table,
            },
            "No system is visited",
        ),
        (UiCommand::Follow, "Select a planet"),
    ];
    for (command, reason) in refused {
        let before = state(&app);
        let err = check(&app, &command).unwrap_err();
        assert!(err.contains(reason), "{command:?}: {err}");
        send(&mut app, vec![command.clone()]);
        assert_eq!(state(&app), before, "{command:?} changed state");
    }
    for command in [
        UiCommand::PickStar { id: star.clone() },
        UiCommand::Inspect {
            planet: planet.clone(),
        },
        UiCommand::VisitStar {
            id: star,
            presentation_mode: PresentationMode::Simulation,
        },
        UiCommand::FlyToPlanet {
            planet: planet.clone(),
        },
    ] {
        check(&app, &command).unwrap_or_else(|err| panic!("{command:?}: {err}"));
    }
    // Once a system is visited, its modes and planets apply.
    send(&mut app, vec![UiCommand::FlyToPlanet { planet }]);
    for command in [
        UiCommand::SetPresentationMode {
            presentation_mode: PresentationMode::Table,
        },
        UiCommand::Follow,
    ] {
        check(&app, &command).unwrap_or_else(|err| panic!("{command:?}: {err}"));
    }
}

fn run(commands: Vec<UiCommand>) -> App {
    let mut app = App::new();
    app.add_message::<UiCommand>()
        .init_resource::<Navigation>()
        .init_resource::<Clock>()
        .init_resource::<crate::stars::stream::Starfield>()
        .init_resource::<crate::render::debug::RenderDebug>()
        .init_resource::<crate::render::atmosphere::AtmosphereTuning>()
        .init_resource::<crate::craft::Fleet>()
        .add_systems(Update, apply);
    send(&mut app, commands);
    app
}

fn send(app: &mut App, commands: Vec<UiCommand>) {
    for command in commands {
        app.world_mut().write_message(command);
    }
    app.update();
}

/// Streams a cell star into the loaded field, as the loader would.
fn stream(app: &mut App, id: &str) {
    let (cell, component, index) = parse_cell_star(id).unwrap();
    let star = Sky::default().star(id).unwrap();
    let mut field = app
        .world_mut()
        .resource_mut::<crate::stars::stream::Starfield>();
    let mut stars = field
        .cells
        .remove(&cell)
        .map_or_else(Vec::new, |loaded| loaded.stars);
    stars.push(StarPoint {
        position_pc: star.position_pc,
        luminosity_solar: star.star.luminosity_solar as f32,
        temperature_k: star.star.temperature_k as f32,
        radius_solar: star.star.radius_solar as f32,
        separation_au: 0.0,
        component,
        index: index as u32,
    });
    field.cells.insert(cell, StarCell::new(cell, stars));
}

fn nav(app: &App) -> &Navigation {
    app.world().resource::<Navigation>()
}

#[test]
fn velocity_marker_can_be_disabled_without_disabling_body_markers() {
    let mut app = run(vec![UiCommand::SetDisplay {
        option: Display::VelocityMarker,
        on: false,
    }]);
    assert!(!nav(&app).velocity_marker);
    assert!(nav(&app).markers);
    send(
        &mut app,
        vec![UiCommand::SetDisplay {
            option: Display::VelocityMarker,
            on: true,
        }],
    );
    assert!(nav(&app).velocity_marker);
}

#[test]
fn field_of_view_is_clamped_to_its_range() {
    let set = |degrees| UiCommand::SetFov { degrees };
    let mut app = run(vec![set(75.0)]);
    assert_eq!(nav(&app).fov_deg, 75.0);
    send(&mut app, vec![set(10.0)]);
    assert_eq!(nav(&app).fov_deg, 30.0);
    send(&mut app, vec![set(500.0), set(f32::NAN)]);
    assert_eq!(nav(&app).fov_deg, 130.0);
}

#[test]
fn magnitude_is_clamped_to_its_range_in_tenths() {
    let set = |magnitude| UiCommand::SetMagnitude { magnitude };
    let mut app = run(vec![set(5.54)]);
    assert_eq!(nav(&app).magnitude, 5.5);
    send(&mut app, vec![set(1.0)]);
    assert_eq!(nav(&app).magnitude, 3.0);
    send(&mut app, vec![set(9.0), set(f64::NAN)]);
    assert_eq!(nav(&app).magnitude, 9.0);
    send(&mut app, vec![set(11.0), set(f64::NAN)]);
    assert_eq!(nav(&app).magnitude, 10.5);
}

#[test]
fn movement_speed_is_clamped_and_rejects_non_finite_values() {
    let set = |speed| UiCommand::SetMoveSpeed { speed };
    let mut app = run(vec![set(1234.5)]);
    assert_eq!(nav(&app).move_speed, 1234.5);
    send(&mut app, vec![set(-10.0)]);
    assert_eq!(nav(&app).move_speed, crate::scene::MIN_SPEED);
    send(
        &mut app,
        vec![set(f64::MAX), set(f64::NAN), set(f64::INFINITY)],
    );
    assert_eq!(nav(&app).move_speed, crate::scene::MAX_SPEED);
}

#[test]
fn clicking_a_streamed_star_selects_then_visits_its_generated_system() {
    let id = fixtures::single().id;
    let mut app = run(vec![UiCommand::SetPresentationMode {
        presentation_mode: PresentationMode::Table,
    }]);
    // Presets need a system to frame.
    assert_eq!(nav(&app).presentation_mode, PresentationMode::Simulation);
    stream(&mut app, &id);
    send(&mut app, vec![UiCommand::PickStar { id: id.clone() }]);
    assert_eq!(nav(&app).selected_star().unwrap().id, id);
    assert!(nav(&app).visit.is_none());
    send(&mut app, vec![UiCommand::PickStar { id: id.clone() }]);
    assert_eq!(nav(&app).system().unwrap().id, id);
    send(
        &mut app,
        vec![UiCommand::SetPresentationMode {
            presentation_mode: PresentationMode::Table,
        }],
    );
    assert_eq!(nav(&app).presentation_mode, PresentationMode::Table);
    assert_eq!(nav(&app).page, 0);
}

#[test]
fn inspector_actions_reach_remote_stars_and_planets_like_a_second_click() {
    let system = fixtures::multiple();
    let star = system.id.clone();
    let planet = system.planets.last().unwrap().id.clone();
    let mut app = run(vec![]);
    let position = Sky::default().star(&star).unwrap().position_pc;
    app.world_mut()
        .resource_mut::<Navigation>()
        .charted
        .insert(star.clone(), position);
    for presentation_mode in [PresentationMode::Table, PresentationMode::Simulation] {
        send(
            &mut app,
            vec![UiCommand::VisitStar {
                id: star.clone(),
                presentation_mode,
            }],
        );
        assert_eq!(
            nav(&app).system().map(|s| s.id.as_str()),
            Some(star.as_str())
        );
        assert_eq!(nav(&app).presentation_mode, presentation_mode);
        assert!(nav(&app).selected_star().is_none());
    }
    send(&mut app, vec![UiCommand::ViewGalaxy]);
    assert!(nav(&app).visit.is_none());
    send(
        &mut app,
        vec![UiCommand::FlyToPlanet {
            planet: planet.clone(),
        }],
    );
    assert_eq!(
        nav(&app).system().map(|s| s.id.as_str()),
        Some(star.as_str())
    );
    assert_eq!(nav(&app).selection, Some(Selection::Planet(planet)));
    assert!(nav(&app).following);
}

#[test]
fn unstreamed_generated_stars_are_not_visited_by_id() {
    let id = fixtures::single().id;
    let mut app = run(vec![UiCommand::FlyToPlanet {
        planet: format!("{id}/0"),
    }]);
    assert!(nav(&app).visit.is_none());
    stream(&mut app, &id);
    send(
        &mut app,
        vec![UiCommand::VisitStar {
            id: id.clone(),
            presentation_mode: PresentationMode::Table,
        }],
    );
    assert_eq!(nav(&app).system().unwrap().id, id);
    assert_eq!(nav(&app).presentation_mode, PresentationMode::Table);
}

#[test]
fn pause_and_display_commands_apply() {
    let app = run(vec![
        UiCommand::SetPaused { paused: true },
        UiCommand::SetDisplay {
            option: Display::Labels,
            on: false,
        },
    ]);
    assert!(!nav(&app).labels);
    assert!(app.world().resource::<Clock>().0.paused);
}

#[test]
fn unknown_ids_are_ignored() {
    let app = run(vec![
        UiCommand::Inspect {
            planet: "missing".into(),
        },
        UiCommand::PickStar {
            id: "g1.2.8".into(),
        },
    ]);
    let nav = nav(&app);
    assert!(nav.visit.is_none());
    assert_eq!(nav.selection, None);
}

#[test]
fn script_json_parses_into_commands() {
    let parse = |json| serde_json::from_str::<UiCommand>(json).unwrap();
    assert_eq!(parse(r#"{"type":"view_galaxy"}"#), UiCommand::ViewGalaxy);
    assert_eq!(
        parse(r#"{"type":"set_presentation_mode","presentation_mode":"table"}"#),
        UiCommand::SetPresentationMode {
            presentation_mode: PresentationMode::Table
        }
    );
    assert_eq!(
        parse(r#"{"type":"set_display","option":"orbits","on":true}"#),
        UiCommand::SetDisplay {
            option: Display::Orbits,
            on: true
        }
    );
    assert_eq!(
        parse(r#"{"type":"set_fov","degrees":90}"#),
        UiCommand::SetFov { degrees: 90.0 }
    );
    assert_eq!(
        parse(r#"{"type":"pick_star","id":"g1.2.3"}"#),
        UiCommand::PickStar {
            id: "g1.2.3".into()
        }
    );
}

#[test]
fn galaxy_view_faces_the_centre_and_clears_system_selection() {
    use space_simulation::galaxy::{GalaxyModel, PC_METRES};
    let home = bevy::math::DVec3::from_array(GalaxyModel::milky_way().home_pc);
    {
        let mut nav = Navigation {
            visit: Some(Box::new(fixtures::single())),
            selection: Some(Selection::Planet("fixture/0".into())),
            ..default()
        };
        view_galaxy(&mut nav);
        let eye = nav.eye.unwrap() / PC_METRES + home;
        let direction = (nav.rotation * Vec3::NEG_Z).as_dvec3();
        assert!(direction.dot(-eye.normalize()) > 0.999999);
        assert!(nav.visit.is_none() && nav.selection.is_none());
        assert!(nav.realistic && nav.fly);
    }
}

#[test]
fn up_clears_the_selection_first_then_climbs_the_trail() {
    let system = fixtures::single();
    let mut app = run(vec![]);
    stream(&mut app, &system.id);
    send(
        &mut app,
        vec![
            UiCommand::VisitStar {
                id: system.id.clone(),
                presentation_mode: PresentationMode::Simulation,
            },
            UiCommand::Inspect {
                planet: system.planets[0].id.clone(),
            },
        ],
    );
    assert!(nav(&app).selection.is_some());
    send(&mut app, vec![UiCommand::Up]);
    assert!(nav(&app).selection.is_none());
    assert!(nav(&app).visit.is_some());
    // From the system, up is the galaxy seen from above.
    send(&mut app, vec![UiCommand::Up]);
    assert!(nav(&app).visit.is_none());
    assert!(nav(&app).distance > 10_000.0 * space_simulation::LY_METRES);
    // The galaxy is the top.
    send(&mut app, vec![UiCommand::Up]);
    assert!(nav(&app).visit.is_none());
}

#[test]
fn up_from_a_tracked_planet_frames_its_system_then_climbs_to_its_parent() {
    let system = fixtures::single();
    let mut app = run(vec![]);
    let (planet_id, distance) = {
        let nav = &mut app.world_mut().resource_mut::<Navigation>();
        nav.arrive(system.clone());
        nav.arrived = true;
        (
            system.planets[0].id.clone(),
            crate::navigation::presentation::fit_distance(&system, 0),
        )
    };
    send(
        &mut app,
        vec![UiCommand::Inspect { planet: planet_id }, UiCommand::Follow],
    );
    assert!(nav(&app).following);
    assert!(nav(&app).distance < distance);
    app.world_mut().resource_mut::<Navigation>().fly = false;
    send(&mut app, vec![UiCommand::Up]);
    let current = nav(&app);
    assert!(!current.following && current.selection.is_none());
    assert!(current.fly);
    assert_eq!(current.presentation_mode, PresentationMode::Simulation);
    assert_eq!(current.target, bevy::math::DVec3::ZERO);
    assert_eq!(current.distance, distance);
    assert!(current.eye.is_none());
    assert_eq!(
        crate::ui::breadcrumb::trail(current).last().unwrap().level,
        crate::ui::breadcrumb::Level::Star
    );
    send(&mut app, vec![UiCommand::Up]);
    assert!(nav(&app).visit.is_none());
}

#[test]
fn up_from_a_selected_but_untracked_planet_only_deselects() {
    let system = fixtures::single();
    let mut app = run(vec![]);
    stream(&mut app, &system.id);
    send(
        &mut app,
        vec![
            UiCommand::VisitStar {
                id: system.id.clone(),
                presentation_mode: PresentationMode::Simulation,
            },
            UiCommand::Inspect {
                planet: system.planets[0].id.clone(),
            },
        ],
    );
    assert!(nav(&app).selected_planet().is_some() && !nav(&app).following);
    app.world_mut().resource_mut::<Navigation>().fly = false;
    let distance = nav(&app).distance;
    send(&mut app, vec![UiCommand::Up]);
    assert!(nav(&app).selection.is_none() && !nav(&app).fly);
    assert_eq!(nav(&app).distance, distance);
    assert_eq!(nav(&app).system().map(|s| &s.id), Some(&system.id));
}

#[test]
fn a_loaded_systems_barycentre_can_be_selected_by_id_only_there() {
    let system = fixtures::multiple();
    let root = system.barycentres_on(0).last().unwrap().id.clone();
    let mut app = run(vec![]);
    let select = UiCommand::SelectBarycentre { id: root.clone() };
    let check = |app: &App, command: &UiCommand| {
        command.check(
            nav(app),
            app.world().resource::<crate::stars::stream::Starfield>(),
            app.world().resource::<crate::craft::Fleet>(),
        )
    };
    // Not loaded: nothing to select.
    assert!(check(&app, &select).is_err());
    send(&mut app, vec![select.clone()]);
    assert_eq!(nav(&app).selection, None);

    {
        let mut nav = app.world_mut().resource_mut::<Navigation>();
        nav.arrive(system);
    }
    let missing = UiCommand::SelectBarycentre {
        id: format!("{root}X"),
    };
    assert!(check(&app, &missing).is_err());
    assert_eq!(check(&app, &select), Ok(()));
    send(&mut app, vec![select]);
    assert_eq!(
        nav(&app).selection,
        Some(Selection::Barycentre(root.clone()))
    );
    assert_eq!(
        nav(&app).selection.as_ref().map(Selection::object),
        Some(crate::navigation::objects::ObjectRef::Barycentre { id: root })
    );
    // A second command does not follow it.
    send(&mut app, vec![UiCommand::Follow]);
    assert!(!nav(&app).following);
}
