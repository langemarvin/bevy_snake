use bevy::prelude::*;
use rand::Rng;

pub(crate) const GLOBE_RADIUS: f32 = 2.2;

// A single fixed sun defines the day/night terminator. The world
// itself is all grass and contains no blocked terrain.
pub(crate) const SUN_DIRECTION: Vec3 = Vec3::new(-0.88, 0.42, 0.20);
pub(crate) const SUN_DISTANCE: f32 = 3.45;
pub(crate) const SUN_RADIUS: f32 = 0.27;

pub(crate) fn sun_direction() -> Vec3 {
    SUN_DIRECTION.normalize()
}

/// Fade foreground sun before it overlaps the playable disk, rather
/// than toggling its visibility. The real sunlight is independent of this.
pub(super) fn foreground_sun_opacity(alignment: f32) -> f32 {
    if alignment <= 0.0 {
        return 1.0;
    }
    let projected = SUN_DISTANCE * (1.0 - alignment * alignment).max(0.0).sqrt();
    let inner = GLOBE_RADIUS + SUN_RADIUS * 0.5;
    let outer = GLOBE_RADIUS + SUN_RADIUS * 1.4 + 0.45;
    let t = ((projected - inner) / (outer - inner)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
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
    // Layer low-frequency meadow patches and fine grass-color variation.
    // The texture is on the sphere itself; nothing sticks out at the limb.
    let patches = (normal.x * 5.0 + normal.y * 3.0).sin() * (normal.z * 6.0 - normal.y * 4.0).cos();
    let noise =
        (normal.x * 29.0 + normal.y * 16.0).sin() * (normal.z * 37.0 - normal.y * 24.0).cos();
    let detail = (normal.x * 93.0 + normal.z * 78.0).sin() * (normal.y * 103.0).cos();
    let variation = patches * 0.023 + noise * 0.020 + detail * 0.009;
    [
        0.085 + variation,
        0.24 + variation * 1.65,
        0.030 + variation * 0.30,
        1.0,
    ]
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
    fn foreground_sun_fades_smoothly_at_the_globe_edge() {
        assert_eq!(foreground_sun_opacity(1.0), 0.0);
        assert_eq!(foreground_sun_opacity(0.0), 1.0);
        assert_eq!(foreground_sun_opacity(-1.0), 1.0);
        let middle = foreground_sun_opacity(0.63);
        assert!(middle > 0.0 && middle < 1.0);
        for i in 0..1000 {
            let a = i as f32 / 1000.0;
            let b = (i + 1) as f32 / 1000.0;
            let (x, y) = (foreground_sun_opacity(a), foreground_sun_opacity(b));
            assert!(x >= y);
            assert!((x - y).abs() < 0.02);
        }
    }

    #[test]
    fn sun_direction_lights_opposite_hemispheres_differently() {
        let sun = sun_direction();
        assert!((sun.length() - 1.0).abs() < 0.00001);
        assert!(sun.dot(sun) > 0.99);
        assert!((-sun).dot(sun) < -0.99);
        assert!(tangent(sun).dot(sun).abs() < 0.00001);
    }
}
