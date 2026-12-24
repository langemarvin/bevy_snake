use rand::{rngs::StdRng, Rng, SeedableRng};
use std::f32::consts::{PI, TAU};

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use super::{
    death::DyingSnake,
    digestion::{body_radius, DigestingFruit},
    planet::{
        orientation, random_normal, sun_near_plane_opacity, tangent, CelestialRole, OrbitClock,
        Terrain, GLOBE_RADIUS, MOON_RADIUS, SUN_RADIUS,
    },
    Snake, SnakeElement,
};

const RING_SIDES: usize = 12;
const CURVE_STEP: f32 = 0.045;

pub fn spawn_planet(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    terrain: Res<Terrain>,
) {
    // Seamless relief with proper slope normals and baked meadow colors.
    let surface = meshes.add(planet_mesh(&terrain));
    let ground_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.86,
        ..default()
    });
    commands.spawn((
        Mesh3d(surface),
        MeshMaterial3d(ground_material),
        TerrainMesh::Ground,
        Transform::default(),
    ));

    // Fine, flat detail marks sit on the curvature rather than creating
    // sharp blades jutting out at the horizon.
    let grass = meshes.add(grass_mesh(&terrain));
    let blades = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(grass),
        MeshMaterial3d(blades),
        TerrainMesh::Grass,
        Transform::default(),
        bevy::light::NotShadowCaster,
    ));
    let sphere = meshes.add(Sphere::new(1.0));
    let sun = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.80, 0.28, 1.0),
        emissive: LinearRgba::rgb(260.0, 120.0, 18.0),
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let halo = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.55, 0.10, 0.12),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    commands
        .spawn((
            CelestialRole::SunBody,
            Sun {
                core: sun.clone(),
                halo: halo.clone(),
                opacity: 1.0,
                applied_opacity: 1.0,
            },
            Transform::from_translation(OrbitClock::default().sun_position()),
            Visibility::default(),
        ))
        .with_children(|star| {
            star.spawn((
                Mesh3d(sphere.clone()),
                MeshMaterial3d(sun),
                Transform::from_scale(Vec3::splat(SUN_RADIUS)),
                bevy::light::NotShadowCaster,
            ));
            star.spawn((
                Mesh3d(sphere),
                MeshMaterial3d(halo),
                Transform::from_scale(Vec3::splat(SUN_RADIUS * 1.4)),
                bevy::light::NotShadowCaster,
            ));
        });
    let moon = meshes.add(sphere_mesh(64, 128, moon_color, moon_surface));
    let moon_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.96,
        emissive: LinearRgba::rgb(0.012, 0.015, 0.022),
        ..default()
    });
    commands.spawn((
        CelestialRole::MoonBody,
        Mesh3d(moon),
        MeshMaterial3d(moon_material),
        Transform::from_translation(OrbitClock::default().moon_position()),
        bevy::light::NotShadowCaster,
    ));
}

#[derive(Component)]
pub(super) struct Sun {
    core: Handle<StandardMaterial>,
    halo: Handle<StandardMaterial>,
    opacity: f32,
    applied_opacity: f32,
}

#[derive(Component)]
pub(super) enum TerrainMesh {
    Ground,
    Grass,
}

pub(super) fn regenerate_terrain(
    terrain: &Terrain,
    meshes: &mut Assets<Mesh>,
    objects: &Query<(&TerrainMesh, &Mesh3d)>,
) {
    for (kind, mesh) in objects {
        if let Some(mut asset) = meshes.get_mut(&mesh.0) {
            *asset = match kind {
                TerrainMesh::Ground => planet_mesh(terrain),
                TerrainMesh::Grass => grass_mesh(terrain),
            };
        }
    }
}

fn planet_mesh(terrain: &Terrain) -> Mesh {
    sphere_mesh(
        128,
        256,
        |n| terrain.color(n),
        |n| {
            let (p, up, _) = terrain.frame(n, tangent(n));
            (p, up)
        },
    )
}

fn sphere_mesh(
    lat: usize,
    lon: usize,
    tint: impl Fn(Vec3) -> [f32; 4],
    surface: impl Fn(Vec3) -> (Vec3, Vec3),
) -> Mesh {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    for row in 0..=lat {
        let theta = PI * row as f32 / lat as f32;
        for col in 0..=lon {
            let phi = TAU * col as f32 / lon as f32;
            let n = Vec3::new(
                theta.sin() * phi.cos(),
                theta.cos(),
                theta.sin() * phi.sin(),
            );
            let (position, normal) = surface(n);
            positions.push(position.to_array());
            normals.push(normal.to_array());
            colors.push(tint(n));
            if row < lat && col < lon {
                let a = (row * (lon + 1) + col) as u32;
                let b = a + (lon + 1) as u32;
                indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

// Subtle geometric craters and raised rims on the moon, not just color.
fn moon_height(n: Vec3) -> f32 {
    let mut height = 0.003 * (n.x * 17.0 + n.z * 9.0).sin() * (n.y * 22.0 - n.z * 13.0).cos();
    for (center, radius) in moon_craters() {
        let d = n.dot(center.normalize()).clamp(-1.0, 1.0).acos() / radius;
        if d < 1.0 {
            height -= 0.017 * (1.0 - d * d).powi(2);
        }
        let rim = ((d - 1.0) / 0.20).abs();
        if rim < 1.0 {
            height += 0.008 * (1.0 - rim * rim).powi(2);
        }
    }
    height
}

fn moon_surface(n: Vec3) -> (Vec3, Vec3) {
    let point = |n: Vec3| n * (MOON_RADIUS + moon_height(n));
    let x = tangent(n);
    let y = n.cross(x);
    let dx = point((n + x * 0.001).normalize()) - point((n - x * 0.001).normalize());
    let dy = point((n + y * 0.001).normalize()) - point((n - y * 0.001).normalize());
    (point(n), dx.cross(dy).normalize())
}

fn moon_craters() -> [(Vec3, f32); 6] {
    [
        (Vec3::new(0.40, 0.63, 0.66), 0.23),
        (Vec3::new(-0.74, 0.14, 0.66), 0.31),
        (Vec3::new(0.20, -0.75, 0.63), 0.16),
        (Vec3::new(-0.31, -0.51, -0.80), 0.26),
        (Vec3::new(0.71, 0.10, -0.69), 0.32),
        (Vec3::new(0.08, 0.93, -0.29), 0.19),
    ]
}

// Procedural gray lunar maria and craters, on a true 3D sphere.
fn moon_color(n: Vec3) -> [f32; 4] {
    let details = (n.x * 17.0 + n.z * 9.0).sin() * (n.y * 22.0 - n.z * 13.0).cos();
    let mut shade = 0.29 + details * 0.055;
    for (center, radius) in moon_craters() {
        let d = n.dot(center.normalize()).clamp(-1.0, 1.0).acos();
        if d < radius {
            shade -= 0.085 * (1.0 - d / radius);
        }
        if (d - radius).abs() < 0.025 {
            shade += 0.035;
        }
    }
    [shade, shade * 1.02, shade * 1.07, 1.0]
}

pub(super) fn update_celestial(
    orbit: Res<OrbitClock>,
    mut objects: Query<(&CelestialRole, &mut Transform)>,
) {
    // All inertial positions are rebased to the current Earth position.
    let sun = orbit.sun_position();
    let moon = orbit.moon_position();
    for (role, mut transform) in &mut objects {
        match role {
            CelestialRole::SunBody => transform.translation = sun,
            CelestialRole::SunLight => {
                *transform = Transform::from_translation(sun).looking_at(Vec3::ZERO, Vec3::Y)
            }
            CelestialRole::MoonBody => transform.translation = moon,
            CelestialRole::MoonLight => transform.translation = moon,
        }
    }
}

fn grass_mesh(terrain: &Terrain) -> Mesh {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    // Seeded irregular clusters, rather than a Fibonacci/grid pattern.
    // The short blades cluster together into tufts of varying size;
    // tips rise only slightly, leaving the globe's outline smooth.
    let mut rng = StdRng::seed_from_u64(terrain.seed ^ 0x6a2a551);
    for _ in 0..1150 {
        let center = random_normal(&mut rng);
        let x = tangent(center);
        let y = center.cross(x);
        let spread = rng.gen_range(0.035..0.12);
        let blades = rng.gen_range(5..12);
        let shade = rng.gen_range(-0.014..0.022);
        for _ in 0..blades {
            let angle = rng.gen_range(0.0..TAU);
            let d = rng.gen_range(0.0..spread);
            let n = (center * GLOBE_RADIUS + (x * angle.cos() + y * angle.sin()) * d).normalize();
            let along = Quat::from_axis_angle(n, rng.gen_range(0.0..TAU)) * tangent(n);
            let across = n.cross(along);
            let width = rng.gen_range(0.0055..0.010);
            let length = rng.gen_range(0.033..0.066);
            let height = rng.gen_range(0.010..0.022);
            for (offset, elevation, tip) in [
                (-across * width - along * length * 0.3, 0.0025, false),
                (along * length, height, true),
                (across * width - along * length * 0.3, 0.0025, false),
            ] {
                let v = (n * GLOBE_RADIUS + offset).normalize();
                let (p, up, _) = terrain.frame(v, tangent(v));
                positions.push((p + v * elevation).to_array());
                normals.push(up.to_array());
                let bright = if tip { 0.034 } else { 0.0 };
                colors.push([
                    0.041 + shade + bright,
                    0.135 + shade * 1.6 + bright * 2.8,
                    0.017 + bright * 0.3,
                    1.0,
                ]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

#[derive(Debug, Resource)]
pub(super) struct CameraRig {
    normal: Vec3,
    up: Vec3,
    settled: bool,
}
impl Default for CameraRig {
    fn default() -> Self {
        Self {
            normal: Vec3::Z,
            up: Vec3::X,
            settled: false,
        }
    }
}

/// Close overhead camera tracks both head position and heading, like the
/// original Snake camera, but in the player's moving tangent frame.
pub(super) fn follow_player(
    snakes: Query<&Snake>,
    dying: Query<&DyingSnake>,
    time: Res<Time<Real>>,
    orbit: Res<OrbitClock>,
    terrain: Res<Terrain>,
    state: Res<State<crate::snake::GameState>>,
    history: Res<super::rewind::RewindHistory>,
    // The same rig serves both live play and rewind. Independent Local
    // states would jump back toward the fatal position after the hold.
    mut rig: ResMut<CameraRig>,
    mut camera: Single<&mut Transform, (With<Camera3d>, Without<DirectionalLight>)>,
    mut sun: Single<(&mut Sun, &mut Visibility)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let settling = history.settling();
    if settling && rig.settled {
        return;
    }
    rig.settled = settling;
    let player = snakes.iter().find(|s| s.bot.is_none()).or_else(|| {
        dying
            .iter()
            .find(|d| d.snake.bot.is_none())
            .map(|d| &d.snake)
    });
    let Some(last) = player.and_then(|s| s.elements.last()) else {
        return;
    };
    let (head, heading) = last.pos(last.length);
    let old_normal = rig.normal;
    let dt = time.delta_secs().min(0.25);
    // Snap only after a far-away round restart, otherwise track smoothly.
    let snap = settling || old_normal.dot(head) < 0.5;
    let rate = if *state.get() == crate::snake::GameState::Rewinding {
        super::rewind::PLAYBACK_SPEED
    } else {
        1.0
    };
    let position_blend = if snap {
        1.0
    } else {
        1.0 - (-dt * 14.0 * rate).exp()
    };
    let normal = old_normal.lerp(head, position_blend).normalize_or_zero();
    let normal = if normal.length_squared() > 0.5 {
        normal
    } else {
        head
    };
    let previous_up = rig.up;
    let transported = Quat::from_rotation_arc(old_normal, normal) * previous_up;
    let up = (transported - normal * transported.dot(normal)).normalize_or_zero();
    let up = if up.length_squared() > 0.5 {
        up
    } else {
        tangent(normal)
    };
    // Parallel transport the head's heading to the smoothed camera
    // normal, then turn the screen up axis toward that heading.
    let desired = Quat::from_rotation_arc(head, normal) * heading;
    let desired = (desired - normal * desired.dot(normal)).normalize_or_zero();
    let angle = normal.dot(up.cross(desired)).atan2(up.dot(desired));
    let turn_blend = if snap {
        1.0
    } else {
        1.0 - (-dt * 5.0 * rate).exp()
    };
    let up = Quat::from_axis_angle(normal, angle * turn_blend) * up;
    rig.normal = normal;
    rig.up = up;
    // Lean back about 30 degrees from the zenith, looking slightly ahead
    // of the head. This reveals the globe's curvature and the road ahead.
    let ground = terrain.radius(normal);
    let target = normal * ground + up * 0.18;
    let eye = normal * (ground + 3.1) - up * 1.8;
    **camera = Transform::from_translation(eye).looking_at(target, up);
    // The star's fixed orbit lies beyond every possible camera position.
    // It can never enter between the camera and planet. Let normal depth
    // testing hide it behind the globe, and only softly fade at the near plane.
    let camera_forward = camera.rotation * -Vec3::Z;
    let depth = (orbit.sun_position() - eye).dot(camera_forward);
    let target_opacity = sun_near_plane_opacity(depth);
    let (sun, visibility) = &mut *sun;
    let blend = 1.0 - (-dt * 8.0).exp();
    sun.opacity += (target_opacity - sun.opacity) * blend;
    let opacity = sun.opacity.clamp(0.0, 1.0);
    **visibility = if opacity < 0.001 && target_opacity == 0.0 {
        Visibility::Hidden
    } else {
        Visibility::Visible
    };
    if (opacity - sun.applied_opacity).abs() < 0.0005 {
        return;
    }
    sun.applied_opacity = opacity;
    if let Some(mut core) = materials.get_mut(&sun.core) {
        core.base_color = Color::srgba(1.0, 0.80, 0.28, opacity);
        core.emissive = LinearRgba::rgb(260.0 * opacity, 120.0 * opacity, 18.0 * opacity);
    }
    if let Some(mut halo) = materials.get_mut(&sun.halo) {
        halo.base_color = Color::srgba(1.0, 0.55, 0.10, 0.12 * opacity);
    }
}

pub fn update_meshes(
    mut meshes: ResMut<Assets<Mesh>>,
    snakes: Query<&Snake>,
    terrain: Res<Terrain>,
    mut transforms: Query<&mut Transform, Without<Snake>>,
) {
    for snake in &snakes {
        update_snake_visual(snake, snake.width, &terrain, &mut meshes, &mut transforms);
    }
}

pub(super) fn update_snake_visual(
    snake: &Snake,
    radius: f32,
    terrain: &Terrain,
    meshes: &mut Assets<Mesh>,
    transforms: &mut Query<&mut Transform, Without<Snake>>,
) {
    let Some(mut mesh) = meshes.get_mut(&snake.body_mesh) else {
        return;
    };
    let Some(first) = snake.elements.first() else {
        return;
    };
    let Some(last) = snake.elements.last() else {
        return;
    };
    let (tail, tail_direction) = first.pos(0.0);
    let (head, direction) = last.pos(last.length);
    let (tail_ground, tail_up, _) = terrain.frame(tail, tail_direction);
    let (head_ground, head_up, head_forward) = terrain.frame(head, direction);
    if let Ok(mut tail_transform) = transforms.get_mut(snake.tail_visual) {
        *tail_transform = Transform::from_translation(tail_ground + tail_up * (radius + 0.012))
            .with_scale(Vec3::splat(radius));
    }
    if let Ok(mut head_transform) = transforms.get_mut(snake.head_visual) {
        *head_transform = Transform::from_translation(head_ground + head_up * (radius + 0.012))
            .with_rotation(orientation(head_up, head_forward))
            .with_scale(Vec3::new(1.26, 1.13, 1.08) * radius);
    }
    let tube = build_tube(&snake.elements, radius, terrain, &snake.digesting);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, tube.positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, tube.normals);
    mesh.insert_indices(Indices::U32(tube.indices));
}

#[derive(Default)]
struct Tube {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

/// Sweep a tube over the curved surface. Even zero-curvature segments
/// need subdivision, since a great circle is curved in world space.
fn build_tube(
    elements: &[SnakeElement],
    radius: f32,
    terrain: &Terrain,
    digesting: &[DigestingFruit],
) -> Tube {
    let mut tube = Tube::default();
    let Some(first) = elements.first() else {
        return tube;
    };
    let length: f32 = elements.iter().map(|e| e.length).sum();
    let mut ring = |(surface, direction): (Vec3, Vec3), from_tail: f32| {
        let base = tube.positions.len() as u32;
        let r = body_radius(radius, (length - from_tail).max(0.0), length, digesting);
        let (ground, up, forward) = terrain.frame(surface, direction);
        let center = ground + up * (r + 0.012);
        let sideways = up.cross(forward);
        for side in 0..RING_SIDES {
            let angle = TAU * side as f32 / RING_SIDES as f32;
            let normal = sideways * angle.cos() + up * angle.sin();
            tube.positions.push((center + r * normal).to_array());
            tube.normals.push(normal.to_array());
            if base > 0 {
                let current = base + side as u32;
                let next = base + ((side + 1) % RING_SIDES) as u32;
                let sides = RING_SIDES as u32;
                tube.indices.extend_from_slice(&[
                    current - sides,
                    next - sides,
                    current,
                    next - sides,
                    next,
                    current,
                ]);
            }
        }
    };
    ring(first.pos(0.0), 0.0);
    let mut from_tail = 0.0;
    for element in elements {
        if element.length <= f32::EPSILON {
            continue;
        }
        let steps = (element.length / CURVE_STEP).ceil() as usize;
        for step in 1..=steps {
            let offset = element.length * step as f32 / steps as f32;
            ring(element.pos(offset), from_tail + offset);
        }
        from_tail += element.length;
    }
    tube
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn great_circle_tube_stays_above_surface_and_faces_outward() {
        let terrain = Terrain::from_seed(12);
        let tube = build_tube(&[element(0.0)], 0.05, &terrain, &[]);
        assert!(tube.positions.len() > 2 * RING_SIDES);
        assert!(tube.positions.iter().all(|p| {
            let p = Vec3::from_array(*p);
            p.length() > terrain.radius(p.normalize()) - 0.001
        }));
        for triangle in tube.indices.chunks_exact(3) {
            let [a, b, c] = [triangle[0], triangle[1], triangle[2]]
                .map(|i| Vec3::from_array(tube.positions[i as usize]));
            let normal = Vec3::from_array(tube.normals[triangle[0] as usize]);
            assert!((b - a).cross(c - a).dot(normal) > 0.0);
        }
    }
    #[test]
    fn curved_tube_reaches_the_gameplay_head() {
        let element = element(1.0);
        let (head, direction) = element.pos(element.length);
        let terrain = Terrain::from_seed(12);
        let tube = build_tube(&[element], 0.05, &terrain, &[]);
        let ring = &tube.positions[tube.positions.len() - RING_SIDES..];
        let center = ring.iter().copied().map(Vec3::from_array).sum::<Vec3>() / RING_SIDES as f32;
        let (ground, up, _) = terrain.frame(head, direction);
        assert!(center.distance(ground + up * 0.062) < 0.00001);
    }
    #[test]
    fn digestion_creates_a_real_local_mesh_bulge() {
        let terrain = Terrain::from_seed(12);
        let fruit = DigestingFruit {
            distance_from_head: 0.5,
            growth: 0.65,
            radius: 0.09,
        };
        let plain = build_tube(&[element(0.3)], 0.05, &terrain, &[]);
        let bulged = build_tube(&[element(0.3)], 0.05, &terrain, &[fruit]);
        let ring_radius = |ring: &[[f32; 3]]| {
            Vec3::from_array(ring[0]).distance(Vec3::from_array(ring[RING_SIDES / 2])) * 0.5
        };
        let radius = bulged
            .positions
            .chunks_exact(RING_SIDES)
            .map(ring_radius)
            .fold(0.0, f32::max);
        assert!(radius > 0.075);
        assert!(
            (ring_radius(&bulged.positions[..RING_SIDES])
                - ring_radius(&plain.positions[..RING_SIDES]))
            .abs()
                < 0.00001
        );
    }
    fn element(curvature: f32) -> SnakeElement {
        SnakeElement {
            normal: Vec3::Z,
            direction: Vec3::X,
            length: 1.0,
            curvature,
        }
    }
}
