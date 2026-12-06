//! An opt-in graphical integration smoke test, also useful for visual regression review.
use crate::{Clock, Navigation, navigation::presentation::PresentationMode, scene::CameraRig};
use bevy::{
    app::AppExit,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

/// Flies to a pinned system near home: the single star, else the multiple.
pub fn jump(nav: &mut Navigation, multiple: bool) {
    nav.arrive(if multiple {
        space_simulation::fixtures::multiple()
    } else {
        space_simulation::fixtures::single()
    });
}

/// Captures a system-to-system jump halfway through its camera flight.
const MID_FLIGHT: usize = 8;

#[allow(clippy::too_many_arguments)]
pub fn exercise(
    mut commands: Commands,
    mut step: Local<usize>,
    mut settled: Local<u32>,
    mut enabled: Local<Option<bool>>,
    mut nav: ResMut<Navigation>,
    mut clock: ResMut<Clock>,
    rig: Res<CameraRig>,
    mut exit: MessageWriter<AppExit>,
) {
    let first = enabled.is_none();
    if !*enabled.get_or_insert_with(|| std::env::args().any(|a| a == "--smoke-test")) {
        return;
    }
    if first {
        // Wireframe captures first; the realistic ones opt in from step 13.
        nav.realistic = false;
    }
    let capture = |commands: &mut Commands, name: &str| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../data")
            .join(format!("smoke-{name}.png"));
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    };
    if *step == MID_FLIGHT {
        let (name, midway) = ("jump-flight", rig.progress().is_some_and(|p| p >= 0.45));
        if midway {
            capture(&mut commands, name);
            *step += 1;
        } else if !rig.flying() {
            *settled += 1;
            if *settled > 30 {
                warn!("Smoke test: no animation started for {name}");
                *step += 1;
            }
        }
        return;
    }
    // Screenshots wait for each camera flight to land, whatever the frame rate.
    if rig.flying() {
        *settled = 0;
        return;
    }
    *settled += 1;
    if *settled < if *step == 0 { 80 } else { 20 } {
        return;
    }
    *settled = 0;
    match *step {
        0 => {
            clock.0.paused = true;
            capture(&mut commands, "system");
        }
        1 => {
            if let Some(selection) = nav
                .system()
                .map(|system| crate::Selection::planet(system, 0))
            {
                nav.select(Some(selection));
            }
            nav.focus_selected();
        }
        2 => capture(&mut commands, "planet"),
        3 => {
            // Zoomed out from the visited star into the surrounding galaxy.
            nav.frame();
            nav.distance = 120.0 * space_simulation::LY_METRES;
        }
        4 => capture(&mut commands, "galaxy"),
        5 => jump(&mut nav, true),
        6 => capture(&mut commands, "jump"),
        7 => jump(&mut nav, false),
        9 => nav.preset(PresentationMode::Table),
        10 => capture(&mut commands, "table"),
        11 => nav.preset(PresentationMode::Simulation),
        12 => capture(&mut commands, "restored-orbits"),
        13 => {
            // Bodies alone, so the points are not hidden under their outlines.
            nav.realistic = true;
            // Galaxy exposure: compression must expose the system for itself.
            nav.set_exposure(0.0);
            nav.set_compression(1.0);
            nav.wireframe = false;
            nav.markers = false;
            jump(&mut nav, false);
        }
        14 => capture(&mut commands, "realistic"),
        15 => nav.set_compression(0.0),
        16 => capture(&mut commands, "realistic-linear"),
        17 => {
            nav.set_compression(1.0);
            nav.wireframe = true;
            if let Some(selection) = nav
                .system()
                .map(|system| crate::Selection::planet(system, 0))
            {
                nav.select(Some(selection));
            }
            nav.focus_selected();
        }
        18 => capture(&mut commands, "realistic-planet"),
        19 => {
            // Galaxy-friendly exposure: the corona must fade out smoothly.
            nav.set_exposure(0.0);
            jump(&mut nav, false);
            let radius = nav
                .system()
                .and_then(|system| system.primary())
                .map_or(1.0, |s| s.radius_solar);
            nav.distance = 5.0 * radius * space_simulation::SUN_RADIUS_METRES;
            nav.rotation = Quat::from_rotation_y(0.3) * Quat::from_rotation_x(-0.2);
        }
        20 => capture(&mut commands, "realistic-star"),
        21 => nav.set_compression(0.0),
        22 => capture(&mut commands, "realistic-star-linear"),
        // Low enough for the corona to show its structure.
        23 => nav.set_exposure(-16.0),
        24 => capture(&mut commands, "realistic-corona"),
        _ => {
            exit.write(AppExit::Success);
        }
    }
    *step += 1;
}
