use std::f32::consts::{PI, TAU};

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use super::{
    death::DyingSnake,
    planet::{color, on_land, orientation, tangent, GLOBE_RADIUS},
    Snake, SnakeElement,
};

const RING_SIDES: usize = 12;
const CURVE_STEP: f32 = 0.045;

pub fn spawn_planet(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Smooth, closed spherical terrain. Every vertex takes its color from
    // the same shoreline function used by food, AI and collision detection.
    let surface = meshes.add(planet_mesh());
    let terrain = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.86,
        ..default()
    });
    commands.spawn((
        Mesh3d(surface),
        MeshMaterial3d(terrain),
        Transform::default(),
    ));

    // Small grass tufts are combined into one mesh to avoid thousands of
    // draw calls. They are decorative and never impede snakes.
    let grass = meshes.add(grass_mesh());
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
        Transform::default(),
        bevy::light::NotShadowCaster,
    ));
}

fn planet_mesh() -> Mesh {
    const LAT: usize = 96;
    const LON: usize = 192;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    for row in 0..=LAT {
        let theta = PI * row as f32 / LAT as f32;
        for col in 0..=LON {
            let phi = TAU * col as f32 / LON as f32;
            let n = Vec3::new(
                theta.sin() * phi.cos(),
                theta.cos(),
                theta.sin() * phi.sin(),
            );
            positions.push((n * GLOBE_RADIUS).to_array());
            normals.push(n.to_array());
            colors.push(color(n));
            if row < LAT && col < LON {
                let a = (row * (LON + 1) + col) as u32;
                let b = a + (LON + 1) as u32;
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

fn grass_mesh() -> Mesh {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    // Fibonacci sampling distributes the tufts evenly across both poles.
    for i in 0..2200 {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / 2200.0;
        let phi = i as f32 * 2.399963;
        let r = (1.0 - y * y).sqrt();
        let n = Vec3::new(r * phi.cos(), y, r * phi.sin());
        if !on_land(n, 0.065) {
            continue;
        }
        let base = n * (GLOBE_RADIUS + 0.004);
        let x = tangent(n);
        let y = n.cross(x);
        let shade = (i as f32 * 1.95).sin() * 0.025;
        for side in [x, y] {
            for p in [
                base - side * 0.019,
                base + side * 0.019,
                base + n * (0.025 + shade.abs() * 0.5) + side * 0.012,
            ] {
                positions.push(p.to_array());
                normals.push(n.to_array());
                colors.push([0.06 + shade, 0.31 + shade, 0.021, 1.0]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

/// Follow the player's surface normal, transporting camera up around the
/// sphere instead of switching reference axes abruptly at the poles.
pub(super) fn follow_player(
    snakes: Query<&Snake>,
    dying: Query<&DyingSnake>,
    mut camera: Single<&mut Transform, (With<Camera3d>, Without<DirectionalLight>)>,
    mut light: Single<&mut Transform, (With<DirectionalLight>, Without<Camera3d>)>,
) {
    let player = snakes.iter().find(|s| s.bot.is_none()).or_else(|| {
        dying
            .iter()
            .find(|d| d.snake.bot.is_none())
            .map(|d| &d.snake)
    });
    let Some(last) = player.and_then(|s| s.elements.last()) else {
        return;
    };
    let (normal, _) = last.pos(last.length);
    let old_normal = camera.translation.normalize();
    let previous_up = camera.rotation * Vec3::Y;
    let transported = Quat::from_rotation_arc(old_normal, normal) * previous_up;
    let up = (transported - normal * transported.dot(normal)).normalize_or_zero();
    let up = if up.length_squared() > 0.5 {
        up
    } else {
        tangent(normal)
    };
    **camera = Transform::from_translation(normal * 9.0).looking_at(Vec3::ZERO, up);
    // Keep the playable hemisphere well lit rather than hiding half of it
    // behind a simulated night. The offset gives the globe visible depth.
    let right = up.cross(normal);
    **light = Transform::from_translation(normal * 7.0 + up * 4.0 - right * 3.0)
        .looking_at(Vec3::ZERO, up);
}

pub fn update_meshes(
    mut meshes: ResMut<Assets<Mesh>>,
    snakes: Query<&Snake>,
    mut transforms: Query<&mut Transform, Without<Snake>>,
) {
    for snake in &snakes {
        update_snake_visual(snake, snake.width, &mut meshes, &mut transforms);
    }
}

pub(super) fn update_snake_visual(
    snake: &Snake,
    radius: f32,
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
    let (tail, _) = first.pos(0.0);
    let (head, direction) = last.pos(last.length);
    let center_radius = GLOBE_RADIUS + radius + 0.006;
    if let Ok(mut tail_transform) = transforms.get_mut(snake.tail_visual) {
        *tail_transform =
            Transform::from_translation(tail * center_radius).with_scale(Vec3::splat(radius));
    }
    if let Ok(mut head_transform) = transforms.get_mut(snake.head_visual) {
        *head_transform = Transform::from_translation(head * center_radius)
            .with_rotation(orientation(head, direction))
            .with_scale(Vec3::new(1.26, 1.13, 1.08) * radius);
    }
    let tube = build_tube(&snake.elements, radius);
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
fn build_tube(elements: &[SnakeElement], radius: f32) -> Tube {
    let mut tube = Tube::default();
    let Some(first) = elements.first() else {
        return tube;
    };
    let mut ring = |(surface, direction): (Vec3, Vec3)| {
        let base = tube.positions.len() as u32;
        let center = surface * (GLOBE_RADIUS + radius + 0.006);
        let sideways = surface.cross(direction);
        for side in 0..RING_SIDES {
            let angle = TAU * side as f32 / RING_SIDES as f32;
            let normal = sideways * angle.cos() + surface * angle.sin();
            tube.positions.push((center + radius * normal).to_array());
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
    ring(first.pos(0.0));
    for element in elements {
        if element.length <= f32::EPSILON {
            continue;
        }
        let steps = (element.length / CURVE_STEP).ceil() as usize;
        for step in 1..=steps {
            ring(element.pos(element.length * step as f32 / steps as f32));
        }
    }
    tube
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn great_circle_tube_stays_above_surface_and_faces_outward() {
        let tube = build_tube(&[element(0.0)], 0.05);
        assert!(tube.positions.len() > 2 * RING_SIDES);
        assert!(tube
            .positions
            .iter()
            .all(|p| Vec3::from_array(*p).length() > GLOBE_RADIUS));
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
        let (head, _) = element.pos(element.length);
        let tube = build_tube(&[element], 0.05);
        let ring = &tube.positions[tube.positions.len() - RING_SIDES..];
        let center = ring.iter().copied().map(Vec3::from_array).sum::<Vec3>() / RING_SIDES as f32;
        assert!(center.distance(head * (GLOBE_RADIUS + 0.056)) < 0.00001);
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
