use super::*;
use crate::Selection;
use space_simulation::fixtures;

#[test]
fn presentation_modes_use_the_public_names() {
    for (mode, name) in [
        (PresentationMode::Simulation, "simulation"),
        (PresentationMode::Table, "table"),
    ] {
        let json = serde_json::to_string(&mode).unwrap();
        assert_eq!(json, format!("\"{name}\""));
        assert_eq!(
            serde_json::from_str::<PresentationMode>(&json).unwrap(),
            mode
        );
    }
    assert_eq!(PresentationMode::default(), PresentationMode::Simulation);
}

#[test]
fn table_uses_true_sizes_and_fits_the_star() {
    let system = &fixtures::multiple();
    let layout = TableLayout::new(system, 0);
    let columns: Vec<_> = system.on_page(0).map(|p| layout.position(p).x).collect();
    assert_eq!(columns.len(), system.planets.len());
    // One row per star or pair the planets orbit, the first level with the star.
    let hosts = system.hosts(0);
    for (index, host) in hosts.iter().enumerate() {
        let row: Vec<_> = system
            .on_page(0)
            .filter(|p| p.host == *host)
            .map(|p| layout.position(p))
            .collect();
        assert!(row.windows(2).all(|r| r[1].x - r[0].x > 2.0 * layout.unit));
        assert!(row.iter().all(|p| p.z == row[0].z));
        assert_eq!(row[0].z == 0.0, index == 0);
    }
    // A large star shows only its right tip; a small one fits whole.
    let star = system.star(0).unwrap().radius_solar * SUN_RADIUS_METRES;
    if star >= 5.0 * layout.unit {
        assert!(((star - layout.left) / layout.unit - 1.0).abs() < 1e-10);
    } else {
        assert!(layout.left < -star);
    }
    assert!(columns.iter().all(|x| x - layout.unit > star));
    assert!(columns.iter().all(|x| x + layout.unit < layout.right));
    let mut nav = Navigation {
        visit: Some(Box::new(system.clone())),
        ..Navigation::default()
    };
    nav.preset(PresentationMode::Table);
    nav.fit_preset();
    assert!(nav.distance < 3.0 * (layout.right - layout.left) && nav.distance > 3.0 * layout.unit);
}

#[test]
fn table_frames_every_planet_for_dwarfs_and_giants() {
    let mut system = fixtures::multiple();
    let page = 0;
    for radius_solar in [0.01, 1.0, 1000.0] {
        system
            .stars
            .iter_mut()
            .find(|star| star.page == page)
            .unwrap()
            .radius_solar = radius_solar;
        let system = &system;
        let layout = TableLayout::new(system, page);
        let nav = Navigation {
            visit: Some(Box::new(system.clone())),
            presentation_mode: PresentationMode::Table,
            ..Navigation::default()
        };
        let (target, distance, top_down) = nav.framing(system).unwrap();
        assert!(top_down);
        assert!(distance.is_finite());
        // Default framing uses a square viewport and a 50° vertical FOV.
        let half_width = distance * 25.0_f64.to_radians().tan();
        let tolerance = layout.unit * 1e-8;
        assert!(layout.left + tolerance >= target.x - half_width);
        assert!(layout.right - tolerance <= target.x + half_width);
        for planet in system.on_page(page) {
            let x = layout.position(planet).x;
            let radius = planet.radius_km * 1000.0;
            assert!(x - radius > layout.left);
            assert!(x + radius < layout.right);
        }
    }
}

#[test]
fn one_selection_replaces_the_other_and_following_stays_with_planets() {
    let system = fixtures::single();
    let mut nav = Navigation::default();
    nav.arrive(system.clone());
    let star = crate::navigation::galaxy_nav::PickedStar {
        id: system.id.clone(),
        position_ly: bevy::math::DVec3::from_array(system.position_ly),
    };
    nav.select(Some(Selection::Star(star.clone())));
    assert!(nav.selected_star().is_some());
    nav.select(Some(Selection::planet(&system, 0)));
    assert_eq!(nav.selected_star(), None);
    nav.following = true;
    nav.select(Some(Selection::planet(&system, 1)));
    assert!(nav.following);
    nav.select(Some(Selection::Star(star)));
    assert_eq!(nav.selected_planet(), None);
    assert!(!nav.following);
}
