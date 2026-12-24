use bevy::prelude::*;
use rand::Rng;

pub(crate) const GLOBE_RADIUS: f32 = 2.2;

// Continuous, deterministic relief on the unit sphere: broad hills plus
// smaller ridges, with no latitude/longitude seams. The gradient gives the
// actual ground normal, so terrain shading and crawling agree.
const TERRAIN_WAVES: [(Vec3, f32, f32); 4] = [
    (Vec3::new(4.1, 2.8, -3.2), 0.7, 0.052),
    (Vec3::new(-7.3, 5.2, 4.1), 2.1, 0.029),
    (Vec3::new(11.0, -8.2, 6.7), 1.4, 0.013),
    (Vec3::new(-15.3, -9.1, 12.6), 0.2, 0.006),
];

#[derive(Resource, Clone, Debug)]
pub(super) struct Terrain {
    pub seed: u64,
    phases: [f32; 4],
    rotation: Quat,
}

impl Default for Terrain {
    fn default() -> Self {
        Self::from_seed(0x6a2a551)
    }
}

impl Terrain {
    pub fn from_seed(seed: u64) -> Self {
        use rand::{rngs::StdRng, SeedableRng};
        let mut rng = StdRng::seed_from_u64(seed);
        Self {
            seed,
            phases: std::array::from_fn(|_| rng.gen_range(0.0..std::f32::consts::TAU)),
            rotation: Quat::from_axis_angle(
                random_normal(&mut rng),
                rng.gen_range(0.0..std::f32::consts::TAU),
            ),
        }
    }

    fn height_gradient(&self, n: Vec3) -> (f32, Vec3) {
        let mut height = 0.015;
        let mut gradient = Vec3::ZERO;
        for (i, (frequency, phase, amplitude)) in TERRAIN_WAVES.into_iter().enumerate() {
            let frequency = self.rotation * frequency;
            let angle = frequency.dot(n) + phase + self.phases[i];
            height += amplitude * angle.sin();
            gradient += frequency * (amplitude * angle.cos());
        }
        (height, gradient - n * gradient.dot(n))
    }

    pub fn radius(&self, n: Vec3) -> f32 {
        GLOBE_RADIUS + self.height_gradient(n).0
    }

    pub fn frame(&self, n: Vec3, direction: Vec3) -> (Vec3, Vec3, Vec3) {
        let (height, gradient) = self.height_gradient(n);
        let r = GLOBE_RADIUS + height;
        let surface = n * r;
        let ground_normal = (n * r - gradient).normalize();
        let forward = (direction * r + n * gradient.dot(direction)).normalize();
        (surface, ground_normal, forward)
    }

    pub fn orientation(&self, n: Vec3, forward: Vec3) -> Quat {
        let (_, ground_normal, along) = self.frame(n, forward);
        orientation(ground_normal, along)
    }

    pub fn color(&self, normal: Vec3) -> [f32; 4] {
        let mut c = color(normal);
        let elevation = self.height_gradient(normal).0;
        c[0] += elevation * 0.13;
        c[1] += elevation * 0.18;
        c
    }
}

// Initial solar axis and orbital distances for the miniature system.
// The sun is inertially fixed; the Earth and moon are in circular orbits.
pub(crate) const SUN_DIRECTION: Vec3 = Vec3::new(-0.88, 0.42, 0.20);
pub(crate) const SUN_DISTANCE: f32 = 9.0;
pub(crate) const SUN_RADIUS: f32 = 0.42;
pub(crate) const MOON_DISTANCE: f32 = 7.2;
pub(crate) const MOON_RADIUS: f32 = 0.46;
pub(crate) const EARTH_ORBIT_PERIOD: f32 = 120.0;
pub(crate) const MOON_ORBIT_PERIOD: f32 = 30.0;

#[derive(Resource, Debug, Default, Clone, Copy)]
pub(crate) struct OrbitClock {
    pub elapsed: f32,
}

impl OrbitClock {
    /// Actual circular orbits in an inertial frame with the sun at zero.
    /// Rendering uses an Earth-centered floating origin, so the existing
    /// surface physics stays precise while the Earth travels around the sun.
    pub(crate) fn earth_in_solar_frame(&self) -> Vec3 {
        let start = sun_direction();
        let angle = std::f32::consts::TAU * self.elapsed.rem_euclid(EARTH_ORBIT_PERIOD)
            / EARTH_ORBIT_PERIOD;
        Quat::from_axis_angle(tangent(start), angle) * (-start * SUN_DISTANCE)
    }
    pub(crate) fn sun_position(&self) -> Vec3 {
        -self.earth_in_solar_frame()
    }
    pub(crate) fn moon_in_solar_frame(&self) -> Vec3 {
        let start = -sun_direction();
        let angle =
            std::f32::consts::TAU * self.elapsed.rem_euclid(MOON_ORBIT_PERIOD) / MOON_ORBIT_PERIOD;
        self.earth_in_solar_frame()
            + Quat::from_axis_angle(tangent(start), angle) * (start * MOON_DISTANCE)
    }
    pub(crate) fn moon_position(&self) -> Vec3 {
        self.moon_in_solar_frame() - self.earth_in_solar_frame()
    }
}

#[derive(Component)]
pub(crate) enum CelestialRole {
    SunBody,
    SunLight,
    MoonBody,
    MoonLight,
}

pub(super) fn advance_orbits(time: Res<Time<Fixed>>, mut clock: ResMut<OrbitClock>) {
    // Keep monotonic gameplay time for difficulty and history. Only the orbital phase wraps.
    clock.elapsed += time.delta_secs();
}

pub(crate) fn sun_direction() -> Vec3 {
    SUN_DIRECTION.normalize()
}

/// Fade only when the distant sun passes the camera's near plane.
/// Planetary occultation is ordinary depth testing, not a visibility toggle.
pub(super) fn sun_near_plane_opacity(depth: f32) -> f32 {
    let t = (depth / 1.2).clamp(0.0, 1.0);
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
    fn relief_is_bounded_and_normals_follow_surface() {
        let terrain = Terrain::from_seed(42);
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for row in 0..=40 {
            let theta = std::f32::consts::PI * row as f32 / 40.0;
            for col in 0..80 {
                let phi = std::f32::consts::TAU * col as f32 / 80.0;
                let n = Vec3::new(
                    theta.sin() * phi.cos(),
                    theta.cos(),
                    theta.sin() * phi.sin(),
                );
                let (p, up, forward) = terrain.frame(n, tangent(n));
                let r = p.length();
                min = min.min(r);
                max = max.max(r);
                assert!(up.is_finite() && forward.is_finite());
                assert!(up.dot(forward).abs() < 0.0001);
                assert!(up.dot(n) > 0.92);
                assert!((r - GLOBE_RADIUS).abs() < 0.12);
            }
        }
        assert!(max - min > 0.10 && max - min < 0.20);
        let again = Terrain::from_seed(42);
        let other = Terrain::from_seed(43);
        assert_eq!(terrain.radius(Vec3::Z), again.radius(Vec3::Z));
        assert!((terrain.radius(Vec3::Z) - other.radius(Vec3::Z)).abs() > 0.0001);
    }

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
    fn earth_and_moon_follow_centered_circular_orbits() {
        let start = OrbitClock::default();
        for elapsed in [0.0, 7.5, 15.0, 30.0, 60.0, 120.0] {
            let at = OrbitClock { elapsed };
            assert!((at.earth_in_solar_frame().length() - SUN_DISTANCE).abs() < 0.0001);
            assert!((at.moon_position().length() - MOON_DISTANCE).abs() < 0.0001);
        }
        let half = OrbitClock {
            elapsed: EARTH_ORBIT_PERIOD / 2.0,
        };
        assert!(
            half.earth_in_solar_frame()
                .distance(-start.earth_in_solar_frame())
                < 0.0001
        );
        let moon_cycle = OrbitClock {
            elapsed: MOON_ORBIT_PERIOD,
        };
        assert!(moon_cycle.moon_position().distance(start.moon_position()) < 0.0001);
        assert!(
            OrbitClock { elapsed: 7.5 }
                .moon_position()
                .distance(start.moon_position())
                > 1.0
        );
    }

    #[test]
    fn sun_orbit_is_beyond_the_entire_camera_orbit() {
        let camera_distance = ((GLOBE_RADIUS + 0.20 + 3.1).powi(2) + 1.8_f32.powi(2)).sqrt();
        assert!(SUN_DISTANCE - SUN_RADIUS * 1.4 > camera_distance);
        assert!(MOON_DISTANCE - MOON_RADIUS > camera_distance);
        assert_eq!(sun_near_plane_opacity(-1.0), 0.0);
        assert_eq!(sun_near_plane_opacity(1.2), 1.0);
        assert!((sun_near_plane_opacity(0.6) - 0.5).abs() < 0.00001);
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
