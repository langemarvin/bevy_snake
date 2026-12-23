use bevy::prelude::*;
use rand::Rng;

pub(crate) const GLOBE_RADIUS: f32 = 2.2;

// A connected grassy world with several irregular lakes and seas.
// Terrain and collision use exactly the same spherical shoreline function.
const LAKES: [(Vec3, f32); 6] = [
    (Vec3::new(-0.74, 0.51, 0.45), 0.46),
    (Vec3::new(0.69, -0.61, 0.40), 0.49),
    (Vec3::new(0.42, 0.78, -0.50), 0.56),
    (Vec3::new(-0.50, -0.71, -0.49), 0.53),
    (Vec3::new(0.14, 0.04, -0.99), 0.37),
    (Vec3::new(0.88, 0.45, -0.10), 0.28),
];

/// Signed surface distance to the nearest shoreline. Negative is water.
pub(super) fn shoreline(normal: Vec3) -> f32 {
    let n = normal.normalize_or_zero();
    let ripple = (n.x * 17.0 + n.z * 11.0).sin() * (n.y * 19.0 - n.z * 13.0).cos() * 0.022
        + (n.z * 28.0 + n.x * 20.0).sin() * 0.010;
    LAKES
        .iter()
        .map(|(center, radius)| {
            (n.dot(center.normalize()).clamp(-1.0, 1.0).acos() - radius + ripple) * GLOBE_RADIUS
        })
        .fold(f32::INFINITY, f32::min)
}

pub(super) fn on_land(normal: Vec3, radius: f32) -> bool {
    shoreline(normal) > radius
}

/// Great-circle distance in game world units.
pub(super) fn distance(a: Vec3, b: Vec3) -> f32 {
    a.cross(b).length().atan2(a.dot(b)) * GLOBE_RADIUS
}

pub(super) fn direction_to(a: Vec3, b: Vec3) -> Vec3 {
    (b - a * a.dot(b)).normalize_or_zero()
}

/// A stable tangent for placing objects; choose a different reference
/// near a pole so the frame never degenerates.
pub(super) fn tangent(normal: Vec3) -> Vec3 {
    let reference = if normal.y.abs() < 0.9 {
        Vec3::Y
    } else {
        Vec3::X
    };
    (reference - normal * reference.dot(normal)).normalize()
}

/// Local X is forward, local Z points away from the globe.
pub(super) fn orientation(normal: Vec3, forward: Vec3) -> Quat {
    let forward = (forward - normal * forward.dot(normal)).normalize_or_zero();
    let left = normal.cross(forward).normalize_or_zero();
    Quat::from_mat3(&Mat3::from_cols(forward, left, normal))
}

/// Sample uniformly over the entire surface, including both poles.
pub(super) fn random_normal(rng: &mut impl Rng) -> Vec3 {
    let y: f32 = rng.gen_range(-1.0..1.0);
    let angle = rng.gen_range(0.0..std::f32::consts::TAU);
    let r = (1.0 - y * y).sqrt();
    Vec3::new(r * angle.cos(), y, r * angle.sin())
}

/// Advance along a spherical curve of constant geodesic curvature.
/// The rotation axis is constant along this path: it transports both
/// surface normal and tangent together, without seams or pole singularities.
pub(super) fn advance(normal: Vec3, forward: Vec3, curvature: f32, arc: f32) -> (Vec3, Vec3) {
    let axis = normal.cross(forward) / GLOBE_RADIUS - curvature * normal;
    let rotation = Quat::from_axis_angle(axis.normalize(), axis.length() * arc);
    let n = (rotation * normal).normalize();
    let t = rotation * forward;
    (n, (t - n * n.dot(t)).normalize())
}

pub(super) fn color(normal: Vec3) -> [f32; 4] {
    let coast = shoreline(normal);
    let noise =
        (normal.x * 29.0 + normal.y * 16.0).sin() * (normal.z * 37.0 - normal.y * 24.0).cos();
    let detail = (normal.x * 93.0 + normal.z * 78.0).sin() * (normal.y * 103.0).cos();
    if coast < 0.0 {
        let shallow = (1.0 + coast * 6.0).clamp(0.0, 1.0);
        let waves = (normal.x * 64.0 + normal.z * 31.0).sin() * 0.008;
        [
            0.018 + shallow * 0.027,
            0.13 + shallow * 0.18 + waves,
            0.30 + shallow * 0.14,
            1.0,
        ]
    } else if coast < 0.048 {
        [0.53 + noise * 0.035, 0.39 + noise * 0.025, 0.18, 1.0]
    } else {
        let variation = noise * 0.031 + detail * 0.013;
        [
            0.095 + variation,
            0.25 + variation * 1.8,
            0.034 + variation * 0.35,
            1.0,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn great_circle_returns_to_start_without_a_border() {
        let (p, t) = advance(Vec3::Z, Vec3::X, 0.0, std::f32::consts::TAU * GLOBE_RADIUS);
        assert!(p.distance(Vec3::Z) < 0.00001);
        assert!(t.distance(Vec3::X) < 0.00001);
    }

    #[test]
    fn repeated_turns_preserve_position_and_tangent() {
        let (mut n, mut t) = (Vec3::Z, Vec3::X);
        for i in 0..20000 {
            let turn = if i % 100 < 50 { 1.5 } else { -1.5 };
            (n, t) = advance(n, t, turn, 0.025);
            assert!((n.length() - 1.0).abs() < 0.0001);
            assert!(n.dot(t).abs() < 0.0001);
            assert!((t.length() - 1.0).abs() < 0.0001);
        }
    }

    #[test]
    fn water_and_initial_path_use_the_same_geometry() {
        assert!(!on_land(LAKES[0].0.normalize(), 0.05));
        for step in -20..=24 {
            let (n, _) = advance(Vec3::Z, Vec3::X, 0.0, step as f32 * 0.05);
            assert!(on_land(n, 0.06), "blocked at step {step}");
        }
        assert!(on_land(Vec3::Y, 0.05));
        assert!(on_land(-Vec3::Y, 0.05));
    }
}
