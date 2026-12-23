use bevy::{prelude::*, time::Virtual};
use rand::Rng;

use super::{
    collision::Body,
    object_glow,
    planet::{distance, orientation, random_normal, tangent, GLOBE_RADIUS},
    Snake,
};

const FOOD_COUNT: usize = 22;
pub(super) const MAX_TOTAL_FOOD: usize = 80;

#[derive(Debug, Clone, Copy, Component)]
pub(crate) struct Food {
    pub radius: f32,
    pub growth: f32,
}

/// A corpse fragment pops up and settles into a smaller apple. It cannot
/// be collected until the animation finishes.
#[derive(Debug, Component)]
pub(crate) struct PendingFood {
    pub food: Food,
    pub elapsed: f32,
    pub delay: f32,
    pub angle: f32,
}

#[derive(Resource)]
pub(super) struct FoodAssets {
    sphere: Handle<Mesh>,
    stalk: Handle<Mesh>,
    fruit: [Handle<StandardMaterial>; 3],
    stem: Handle<StandardMaterial>,
    leaf: Handle<StandardMaterial>,
}

pub(super) fn setup_food_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // All apples (including corpse drops) share geometry and materials.
    let fruit = [
        Color::srgb(0.91, 0.075, 0.10),
        Color::srgb(0.46, 0.85, 0.13),
        Color::srgb(1.0, 0.66, 0.08),
    ]
    .map(|color| {
        materials.add(StandardMaterial {
            base_color: color,
            emissive: object_glow(color),
            perceptual_roughness: 0.28,
            ..default()
        })
    });
    commands.insert_resource(FoodAssets {
        sphere: meshes.add(Sphere::new(1.0)),
        stalk: meshes.add(Cylinder::new(0.11, 0.52)),
        fruit,
        stem: materials.add(StandardMaterial {
            base_color: Color::srgb(0.31, 0.17, 0.07),
            ..default()
        }),
        leaf: materials.add(StandardMaterial {
            base_color: Color::srgb(0.12, 0.59, 0.20),
            ..default()
        }),
    });
}

pub(super) fn spawn_apple(
    commands: &mut Commands,
    assets: &FoodAssets,
    pos: Vec3,
    radius: f32,
    variant: usize,
    angle: f32,
) -> Entity {
    commands
        .spawn((
            Transform::from_translation(pos * (GLOBE_RADIUS + radius * 0.83))
                .with_scale(Vec3::splat(radius))
                .with_rotation(orientation(pos, tangent(pos)) * Quat::from_rotation_z(angle)),
            Visibility::default(),
        ))
        .with_children(|apple| {
            // Squat, two-lobed apple with brown stem and tilted green leaf.
            for x in [-0.24, 0.24] {
                apple.spawn((
                    Mesh3d(assets.sphere.clone()),
                    MeshMaterial3d(assets.fruit[variant].clone()),
                    Transform::from_xyz(x, 0.0, 0.0).with_scale(Vec3::new(0.76, 0.93, 0.83)),
                ));
            }
            apple.spawn((
                Mesh3d(assets.stalk.clone()),
                MeshMaterial3d(assets.stem.clone()),
                Transform::from_xyz(0.0, 0.0, 0.95)
                    .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
            ));
            apple.spawn((
                Mesh3d(assets.sphere.clone()),
                MeshMaterial3d(assets.leaf.clone()),
                Transform::from_xyz(0.34, 0.02, 1.0)
                    .with_rotation(Quat::from_rotation_y(-0.25))
                    .with_scale(Vec3::new(0.42, 0.16, 0.07)),
            ));
        })
        .id()
}

pub(super) fn spawn_food(
    mut commands: Commands,
    assets: Res<FoodAssets>,
    snakes: Query<(Entity, &Snake)>,
    food: Query<&Transform, Or<(With<Food>, With<PendingFood>)>>,
) {
    if food.iter().count() >= FOOD_COUNT {
        return;
    }
    let bodies: Vec<_> = snakes.iter().map(|(e, s)| Body::new(e, s)).collect();
    let mut rng = rand::thread_rng();
    for _ in 0..32 {
        let pos = random_normal(&mut rng);
        let radius = rng.gen_range(0.075..0.105);
        if bodies.iter().any(|b| b.hits(pos, radius + 0.12, false))
            || food
                .iter()
                .any(|f| distance(f.translation.normalize(), pos) < 0.32)
        {
            continue;
        }
        let entity = spawn_apple(
            &mut commands,
            &assets,
            pos,
            radius,
            rng.gen_range(0..3),
            rng.gen_range(0.0..std::f32::consts::TAU),
        );
        commands.entity(entity).insert(Food {
            radius,
            growth: 0.65,
        });
        return;
    }
}

pub(super) fn animate_pending_food(
    mut commands: Commands,
    time: Res<Time<Virtual>>,
    mut drops: Query<(Entity, &mut PendingFood, &mut Transform)>,
) {
    for (entity, mut drop, mut transform) in &mut drops {
        drop.elapsed += time.delta_secs();
        let t = ((drop.elapsed - drop.delay) / 0.38).clamp(0.0, 1.0);
        let radius = drop.food.radius;
        let grow = 0.05 + 0.95 * (1.0 - (1.0 - t).powi(3));
        transform.scale = Vec3::splat(radius * grow);
        let normal = transform.translation.normalize();
        transform.translation = normal
            * (GLOBE_RADIUS + radius * 0.83 * grow + (std::f32::consts::PI * t).sin() * 0.20);
        transform.rotation = orientation(normal, tangent(normal))
            * Quat::from_rotation_z(drop.angle + t * std::f32::consts::TAU);
        if t >= 1.0 {
            commands
                .entity(entity)
                .remove::<PendingFood>()
                .insert(drop.food);
        }
    }
}
