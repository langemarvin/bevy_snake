use bevy::prelude::*;
use rand::Rng;

use super::{
    collision::{inside_arena, Body},
    Snake,
};

const FOOD_COUNT: usize = 22;

#[derive(Debug, Component)]
pub(crate) struct Food {
    pub radius: f32,
    pub growth: f32,
}

pub(super) fn spawn_food(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    snakes: Query<(Entity, &Snake)>,
    food: Query<&Transform, With<Food>>,
) {
    if food.iter().count() >= FOOD_COUNT {
        return;
    }
    let bodies: Vec<_> = snakes.iter().map(|(e, s)| Body::new(e, s)).collect();
    let mut rng = rand::thread_rng();
    for _ in 0..32 {
        let pos = Vec2::new(rng.gen_range(-3.7..3.7), rng.gen_range(-3.2..3.2));
        let radius = rng.gen_range(0.075..0.105);
        if !inside_arena(pos, radius)
            || bodies.iter().any(|b| b.hits(pos, radius + 0.12, false))
            || food
                .iter()
                .any(|f| f.translation.truncate().distance(pos) < 0.32)
        {
            continue;
        }
        let color = match rng.gen_range(0..3) {
            0 => Color::srgb(0.91, 0.075, 0.10),
            1 => Color::srgb(0.46, 0.85, 0.13),
            _ => Color::srgb(1.0, 0.66, 0.08),
        };
        let fruit = materials.add(StandardMaterial {
            base_color: color,
            perceptual_roughness: 0.28,
            ..default()
        });
        let stem = materials.add(StandardMaterial {
            base_color: Color::srgb(0.31, 0.17, 0.07),
            ..default()
        });
        let leaf = materials.add(StandardMaterial {
            base_color: Color::srgb(0.12, 0.59, 0.20),
            ..default()
        });
        let sphere = meshes.add(Sphere::new(1.0));
        let stalk = meshes.add(Cylinder::new(0.11, 0.52));
        // A squat, two-lobed apple with a brown stem and tilted green
        // leaf, all genuine 3D meshes. The parent supplies its world radius.
        commands
            .spawn((
                Food {
                    radius,
                    growth: 0.65,
                },
                Transform::from_xyz(pos.x, pos.y, radius * 0.83)
                    .with_scale(Vec3::splat(radius))
                    .with_rotation(Quat::from_rotation_z(
                        rng.gen_range(0.0..std::f32::consts::TAU),
                    )),
                Visibility::default(),
            ))
            .with_children(|apple| {
                for x in [-0.24, 0.24] {
                    apple.spawn((
                        Mesh3d(sphere.clone()),
                        MeshMaterial3d(fruit.clone()),
                        Transform::from_xyz(x, 0.0, 0.0).with_scale(Vec3::new(0.76, 0.93, 0.83)),
                    ));
                }
                apple.spawn((
                    Mesh3d(stalk),
                    MeshMaterial3d(stem),
                    Transform::from_xyz(0.0, 0.0, 0.95)
                        .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                ));
                apple.spawn((
                    Mesh3d(sphere),
                    MeshMaterial3d(leaf),
                    Transform::from_xyz(0.34, 0.02, 1.0)
                        .with_rotation(Quat::from_rotation_y(-0.25))
                        .with_scale(Vec3::new(0.42, 0.16, 0.07)),
                ));
            });
        return;
    }
}
