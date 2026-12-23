use std::f32::consts::TAU;

use bevy::{mesh::Indices, prelude::*};

use super::{Snake, SnakeElement};

const RING_SIDES: usize = 12;
const CURVE_STEP: f32 = 0.04;

pub fn spawn_arena(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let block = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let floor = materials.add(StandardMaterial {
        base_color: Color::srgb(0.085, 0.16, 0.21),
        perceptual_roughness: 0.87,
        ..default()
    });
    let grid = materials.add(StandardMaterial {
        base_color: Color::srgb(0.107, 0.188, 0.234),
        perceptual_roughness: 0.87,
        ..default()
    });
    let rail = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.38, 0.46),
        perceptual_roughness: 0.56,
        ..default()
    });

    commands.spawn((
        Mesh3d(block.clone()),
        MeshMaterial3d(floor),
        Transform::from_xyz(0.0, 0.0, -0.13).with_scale(Vec3::new(8.22, 7.22, 0.26)),
    ));
    // Surface markings, not movement cells: the snake can still arc freely.
    for (count, vertical) in [(7, true), (6, false)] {
        for i in 0..count {
            let at = i as f32 - (count - 1) as f32 / 2.0;
            let (x, y, width, length) = if vertical {
                (at, 0.0, 0.014, 7.0)
            } else {
                (0.0, at, 8.0, 0.014)
            };
            commands.spawn((
                Mesh3d(block.clone()),
                MeshMaterial3d(grid.clone()),
                Transform::from_xyz(x, y, 0.001).with_scale(Vec3::new(width, length, 0.002)),
                bevy::light::NotShadowCaster,
            ));
        }
    }

    for (x, y, width, length) in [
        (-4.0, 0.0, 0.1, 7.0),
        (4.0, 0.0, 0.1, 7.0),
        (0.0, -3.5, 8.0, 0.1),
        (0.0, 3.5, 8.0, 0.1),
    ] {
        commands.spawn((
            Mesh3d(block.clone()),
            MeshMaterial3d(rail.clone()),
            Transform::from_xyz(x, y, 0.10).with_scale(Vec3::new(width, length, 0.20)),
        ));
    }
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
    let (tail_x, tail_y, _) = first.pos(0.0);
    let (head_x, head_y, direction) = last.pos(last.length);
    let z = radius + 0.006;
    if let Ok(mut tail) = transforms.get_mut(snake.tail_visual) {
        *tail = Transform::from_xyz(tail_x, tail_y, z).with_scale(Vec3::splat(radius));
    }
    if let Ok(mut head) = transforms.get_mut(snake.head_visual) {
        *head = Transform::from_xyz(head_x, head_y, z)
            .with_rotation(Quat::from_rotation_z(direction))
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

/// Sweep an indexed, lit 3D tube along the existing planar path. Straight
/// sections need only endpoints; turns are sampled to keep the curve smooth.
/// The sphere at each endpoint closes the tube without a hard seam.
fn build_tube(elements: &[SnakeElement], radius: f32) -> Tube {
    let mut tube = Tube::default();
    let Some(first) = elements.first() else {
        return tube;
    };
    let mut ring = |(x, y, direction): (f32, f32, f32)| {
        let base = tube.positions.len() as u32;
        let center = Vec3::new(x, y, radius + 0.006);
        let sideways = Vec3::new(-direction.sin(), direction.cos(), 0.0);
        for side in 0..RING_SIDES {
            let angle = TAU * side as f32 / RING_SIDES as f32;
            let normal = sideways * angle.cos() + Vec3::Z * angle.sin();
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
        let steps = if element.curvature == 0.0 {
            1
        } else {
            (element.length / CURVE_STEP).ceil() as usize
        };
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
    fn straight_tube_has_depth_and_faces_outward() {
        let tube = build_tube(&[element(0.0)], 0.05);
        assert_eq!(tube.positions.len(), 2 * RING_SIDES);
        assert_eq!(tube.indices.len(), 6 * RING_SIDES);
        assert!(tube.positions.iter().any(|point| point[2] > 0.10));
        assert!(tube.positions.iter().all(|point| point[2] > 0.0));
        for triangle in tube.indices.chunks_exact(3) {
            let [a, b, c] = [triangle[0], triangle[1], triangle[2]]
                .map(|index| Vec3::from_array(tube.positions[index as usize]));
            let normal = Vec3::from_array(tube.normals[triangle[0] as usize]);
            assert!((b - a).cross(c - a).dot(normal) > 0.0);
        }
    }

    #[test]
    fn curved_tube_reaches_the_gameplay_head() {
        let element = element(1.0);
        let (x, y, _) = element.pos(element.length);
        let tube = build_tube(&[element], 0.05);
        assert!(tube.positions.len() > 2 * RING_SIDES);
        let ring = &tube.positions[tube.positions.len() - RING_SIDES..];
        let center = ring.iter().copied().map(Vec3::from_array).sum::<Vec3>() / RING_SIDES as f32;
        assert!(center.truncate().distance(Vec2::new(x, y)) < 0.00001);
    }

    fn element(curvature: f32) -> SnakeElement {
        SnakeElement {
            x: 0.0,
            y: 0.0,
            length: 1.0,
            curvature,
            direction: 0.0,
        }
    }
}
