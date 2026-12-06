use super::*;
use crate::Selection;
use space_simulation::fixtures;

#[test]
fn remote_selection_drives_inspector_even_when_location_disappears() {
    let mut nav = at(fixtures::single());
    let planet = &fixtures::multiple().planets[0];
    nav.select(Some(Selection::Planet(planet.id.clone())));
    let location = trail(&nav);
    let selected = selection_trail(&nav, crate::craft::Now::none());
    assert_eq!(location.last().unwrap().level, Level::Star);
    assert_eq!(selected.last().unwrap().object, planet_ref(planet));
    assert_eq!(inspector_object(&nav, &location), planet_ref(planet));
    nav.arrived = false;
    assert_eq!(inspector_object(&nav, &trail(&nav)), planet_ref(planet));
}

fn planet_ref(planet: &space_shared::Planet) -> ObjectRef {
    ObjectRef::Planet {
        id: planet.id.clone(),
    }
}

#[test]
fn a_galaxy_selection_has_a_trail_independent_of_location() {
    let mut nav = at(fixtures::single());
    let location = trail(&nav);
    nav.select(Some(Selection::Galaxy));
    let selected = selection_trail(&nav, crate::craft::Now::none());
    assert_eq!(
        selected
            .iter()
            .map(|crumb| crumb.label.clone())
            .collect::<Vec<_>>(),
        ["Milky Way"]
    );
    assert_eq!(selected.last().unwrap().object, ObjectRef::Galaxy);
    assert_eq!(inspector_object(&nav, &location), ObjectRef::Galaxy);
    assert_eq!(trail(&nav), location);
    nav.select(None);
    assert!(selection_trail(&nav, crate::craft::Now::none()).is_empty());
    assert_eq!(
        inspector_object(&nav, &location),
        location.last().unwrap().object
    );
}

#[test]
fn every_crumb_kind_uses_its_normal_selection_command() {
    for (object, command) in [
        (ObjectRef::Galaxy, UiCommand::SelectGalaxy),
        (
            ObjectRef::Star { id: "star".into() },
            UiCommand::SelectStar { id: "star".into() },
        ),
        (
            ObjectRef::Barycentre { id: "pair".into() },
            UiCommand::SelectBarycentre { id: "pair".into() },
        ),
        (
            ObjectRef::Planet {
                id: "planet".into(),
            },
            UiCommand::Inspect {
                planet: "planet".into(),
            },
        ),
        (
            ObjectRef::Craft { id: "craft".into() },
            UiCommand::SelectCraft { id: "craft".into() },
        ),
    ] {
        assert_eq!(objects::selection_command(&object), command);
    }
}

#[test]
fn a_local_planet_selection_survives_reordering_by_identity() {
    let mut system = fixtures::single();
    let mut nav = at(system.clone());
    let id = system.planets[0].id.clone();
    nav.select(Some(Selection::Planet(id.clone())));
    system.planets.reverse();
    let index = nav.selected_planet().unwrap();
    assert_eq!(nav.system().unwrap().planets[index].id, id);
}

fn labels(nav: &Navigation) -> Vec<String> {
    trail(nav).into_iter().map(|c| c.label).collect()
}

/// Arrived at `system`.
fn at(system: StarSystem) -> Navigation {
    let mut nav = Navigation::default();
    nav.arrive(system);
    nav.arrived = true;
    nav
}

#[test]
fn open_space_is_only_the_galaxy() {
    let nav = Navigation::default();
    assert_eq!(labels(&nav), ["Milky Way"]);
    assert_eq!(up(&nav), None);
}

#[test]
fn a_multiple_system_is_named_for_all_its_stars() {
    let system = fixtures::multiple();
    let nav = at(system.clone());
    let trail = trail(&nav);
    assert_eq!(
        trail.iter().map(|c| c.level).collect::<Vec<_>>(),
        [Level::Galaxy, Level::Star]
    );
    let root = system.barycentres_on(0).last().unwrap();
    assert_eq!(
        trail[1].label,
        objects::member_label(&system.name, &root.component)
    );
    assert_eq!(up(&nav), Some(UiCommand::ViewGalaxy));
}

#[test]
fn physical_planet_location_is_independent_of_selection() {
    let system = fixtures::single();
    let mut nav = at(system.clone());
    let planet = &system.planets[0];
    nav.select(Some(Selection::Planet(planet.id.clone())));
    assert_eq!(trail(&nav).last().unwrap().level, Level::Star);
    assert_eq!(
        selection_trail(&nav, crate::craft::Now::none())
            .last()
            .unwrap()
            .level,
        Level::Planet
    );
    nav.location_body = Some(planet.id.clone());
    nav.select(None);
    let trail = trail(&nav);
    assert_eq!(trail.last().unwrap().label, planet.designation);
    assert_eq!(
        trail.last().unwrap().object,
        ObjectRef::Planet {
            id: planet.id.clone()
        }
    );
    assert_eq!(
        up(&nav),
        Some(UiCommand::VisitStar {
            id: system.id.clone(),
            presentation_mode: crate::navigation::presentation::PresentationMode::Simulation,
        })
    );
}

#[test]
fn a_visited_star_follows_the_galaxy_and_a_star_elsewhere_is_left_out() {
    let system = fixtures::single();
    let other = fixtures::multiple();
    let name = system.name.clone();
    let nav = Navigation {
        selection: Some(Selection::Star(crate::navigation::galaxy_nav::PickedStar {
            id: other.id.clone(),
            position_ly: bevy::math::DVec3::from_array(other.position_ly),
        })),
        ..at(system)
    };
    assert_eq!(labels(&nav), ["Milky Way".to_owned(), name]);
    assert_eq!(text(&trail(&nav)).matches(" › ").count(), 1);
}

#[test]
fn not_yet_arrived_shows_no_star() {
    let nav = Navigation {
        arrived: false,
        ..at(fixtures::single())
    };
    assert_eq!(trail(&nav).len(), 1);
}

#[test]
fn a_star_of_a_multiple_system_is_a_location_below_the_whole_system() {
    let system = fixtures::multiple();
    let mut nav = at(system.clone());
    let root = system.barycentres_on(0).last().unwrap();
    let star = system
        .stars_on(0)
        .find(|s| {
            system
                .pair_of(0, &s.id)
                .is_some_and(|pair| pair.id == root.id)
        })
        .unwrap();
    let letter = space_simulation::star::multiple::member_letters(&star.id);
    nav.location_body = Some(star.id.clone());
    let location = trail(&nav);
    assert_eq!(
        location.iter().map(|c| c.label.clone()).collect::<Vec<_>>(),
        [
            "Milky Way".to_owned(),
            objects::member_label(&system.name, &root.component),
            objects::member_label(&system.name, letter),
        ]
    );
    assert_eq!(
        location[2].object,
        ObjectRef::Star {
            id: star.id.clone()
        }
    );
    assert_eq!(
        up(&nav),
        Some(UiCommand::VisitStar {
            id: system.id.clone(),
            presentation_mode: crate::navigation::presentation::PresentationMode::Simulation,
        })
    );
}

#[test]
fn a_companions_planet_is_reached_through_the_barycentre_and_its_star() {
    // The first nearby multiple with a planet round a companion star.
    let (system, planet) = fixtures::multiples()
        .into_iter()
        .find_map(|system| {
            let primary = system.star(0)?.id.clone();
            let planet = system
                .planets
                .iter()
                .find(|p| p.host != primary && system.barycentre(&p.host).is_none())?
                .clone();
            Some((system, planet))
        })
        .expect("a nearby companion with a planet");
    let mut nav = at(system.clone());
    let root = system.barycentres_on(0).last().unwrap();
    let letter = space_simulation::star::multiple::member_letters(&planet.host);
    nav.location_body = Some(planet.id.clone());
    let location = trail(&nav);
    let labels: Vec<&String> = location.iter().map(|c| &c.label).collect();
    assert_eq!(labels[0], "Milky Way");
    assert_eq!(
        *labels[1],
        objects::member_label(&system.name, &root.component)
    );
    assert_eq!(
        *labels[labels.len() - 2],
        objects::member_label(&system.name, letter)
    );
    assert_eq!(*labels.last().unwrap(), &planet.designation);
    assert_eq!(
        location[1].object,
        ObjectRef::Star {
            id: objects::star_id(&system, 0)
        }
    );
    assert_eq!(
        location[location.len() - 2].object,
        ObjectRef::Star {
            id: planet.host.clone()
        }
    );
    nav.location_body = None;
    nav.select(Some(Selection::Planet(planet.id.clone())));
    let selected = selection_trail(&nav, crate::craft::Now::none());
    assert_eq!(
        selected.iter().map(|c| &c.label).collect::<Vec<_>>(),
        labels
    );
    // Each crumb describes its own object.
    let fact = |object: &ObjectRef, label: &str| {
        crate::ui::inspector::describe(object, None, crate::craft::Now::none())
            .rows()
            .find(|(l, _)| *l == label)
            .map(|(_, value)| value.to_owned())
    };
    assert!(
        fact(&location[1].object, "Type")
            .unwrap()
            .ends_with("star system")
    );
    assert!(fact(&location[location.len() - 2].object, "Companion").is_some());
    assert!(
        fact(location.last().map(|c| &c.object).unwrap(), "Orbits")
            .unwrap()
            .ends_with(letter)
    );
}

#[test]
fn a_selected_member_star_or_pair_hangs_below_the_whole_system() {
    let system = fixtures::multiple();
    let mut nav = at(system.clone());
    let root = system.barycentres_on(0).last().unwrap();
    let whole = objects::member_label(&system.name, &root.component);
    let star = system.stars_on(0).last().unwrap();
    let pick = |id: &str| crate::navigation::galaxy_nav::PickedStar {
        id: id.to_owned(),
        position_ly: bevy::math::DVec3::ZERO,
    };
    let now = crate::craft::Now::none;

    nav.select(Some(Selection::Star(pick(&star.id))));
    let selected = selection_trail(&nav, now());
    let last = selected.last().unwrap();
    assert_eq!(selected[1].label, whole);
    assert_eq!(
        last.label,
        objects::member_label(
            &system.name,
            space_simulation::star::multiple::member_letters(&star.id)
        )
    );
    assert_eq!(last.label, objects::page_member_label(&system, 0, &star.id));
    assert_eq!(
        last.object,
        ObjectRef::Star {
            id: star.id.clone()
        }
    );

    // The whole system's pair is the system crumb itself, not a second one.
    nav.select(Some(Selection::Barycentre(root.id.clone())));
    let selected = selection_trail(&nav, now());
    assert_eq!(selected.len(), 2);
    assert_eq!(selected[1].label, whole);
    assert_eq!(objects::page_member_label(&system, 0, &root.id), whole);

    // An inner pair of a triple or quadruple sits below it.
    if let Some(inner) = system.barycentres_on(0).find(|pair| pair.id != root.id) {
        nav.select(Some(Selection::Barycentre(inner.id.clone())));
        let selected = selection_trail(&nav, now());
        let last = selected.last().unwrap();
        assert_eq!(
            last.label,
            objects::member_label(&system.name, &inner.component)
        );
        assert_eq!(
            last.object,
            ObjectRef::Barycentre {
                id: inner.id.clone()
            }
        );
    }
}
