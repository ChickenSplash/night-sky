//! System positions and orbital-plane frames.
use bevy::math::{DQuat, DVec3};
use space_shared::{Spin, StarSystem};
use space_simulation::{plane_tilt, spin_angle};

fn rotation([inclination, node, twist]: [f64; 3]) -> DQuat {
    DQuat::from_rotation_y(node)
        * DQuat::from_rotation_x(inclination)
        * DQuat::from_rotation_y(twist)
}

/// A system's orbital-plane tilt: inclination, node and twist, in radians.
pub fn system_tilt(system: &StarSystem) -> [f64; 3] {
    space_simulation::system_tilt(system)
}

/// Rotation from a system's orbital-plane axes into galactic axes. Each
/// system has its own plane.
pub fn system_frame(system: &StarSystem) -> DQuat {
    rotation(system_tilt(system))
}

/// Rotation from a star's orbital-plane axes into galactic axes, from its ID
/// alone: the same as `system_frame` for the system of this star.
pub fn star_frame(id: &str) -> DQuat {
    rotation(plane_tilt(id))
}

/// A body's wireframe orientation in its system's plane: its axis tilted, then
/// turned to its current rotation angle.
pub(super) fn spin_basis(frame: DQuat, spin: &Spin, seconds: f64) -> DQuat {
    frame
        * DQuat::from_rotation_y(spin.azimuth_rad)
        * DQuat::from_rotation_x(spin.tilt_rad)
        // Orbit positions progress from +X towards +Z; positive Y rotation
        // turns +X towards -Z. Negate the spin to match orbital direction.
        * DQuat::from_rotation_y(-spin_angle(spin, seconds))
}

/// A system's position: light years from home, in galactic axes.
pub fn system_origin_ly(system: &StarSystem) -> DVec3 {
    DVec3::from_array(system.position_ly)
}
