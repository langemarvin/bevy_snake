use bevy::{prelude::*, time::Virtual};

use crate::snake::GameState;

use super::{
    food::{spawn_apple, Food, FoodAssets, Heart, PendingFood, MAX_TOTAL_FOOD},
    planet::{distance, orientation, tangent, GLOBE_RADIUS},
    render::update_snake_visual,
    Snake,
};

pub(super) const DEATH_DURATION: f32 = 0.55;
const DROP_RADIUS: f32 = 0.075;
const DROP_SPACING: f32 = 0.32;
const MAX_DROPS_PER_SNAKE: usize = 24;

/// No longer participates in movement or collision detection, but its
/// old path and mesh remain until the shrunken body has become food.
#[derive(Component)]
pub(crate) struct DyingSnake {
    pub(super) snake: Snake,
    pub(super) elapsed: f32,
    pub(super) spawned_drops: bool,
}

impl DyingSnake {
    pub(super) fn with_progress(snake: Snake, elapsed: f32, spawned_drops: bool) -> Self {
        Self {
            snake,
            elapsed,
            spawned_drops,
        }
    }

    pub(super) fn new(snake: Snake) -> Self {
        Self {
            snake,
            elapsed: 0.0,
            spawned_drops: false,
        }
    }
}

pub(super) fn animate_deaths(
    mut commands: Commands,
    time: Res<Time<Virtual>>,
    mut next_state: ResMut<NextState<GameState>>,
    mut meshes: ResMut<Assets<Mesh>>,
    assets: Res<FoodAssets>,
    mut dying: Query<(Entity, &mut DyingSnake)>,
    mut params: ParamSet<(
        Query<&Transform, Or<(With<Food>, With<PendingFood>, With<Heart>)>>,
        Query<&mut Transform, Without<Snake>>,
    )>,
) {
    let mut occupied: Vec<Vec3> = params
        .p0()
        .iter()
        .map(|t| t.translation.normalize())
        .collect();
    let mut transforms = params.p1();
    for (entity, mut death) in &mut dying {
        if !death.spawned_drops {
            death.spawned_drops = true;
            let positions = drop_positions(&death.snake);
            let count = positions.len().max(1);
            for (i, pos) in positions.into_iter().enumerate() {
                if occupied.len() >= MAX_TOTAL_FOOD {
                    break;
                }
                if occupied
                    .iter()
                    .any(|existing| distance(*existing, pos) < 0.17)
                {
                    continue;
                }
                let angle = i as f32 * 1.7;
                let drop = spawn_apple(&mut commands, &assets, pos, DROP_RADIUS, i % 3, angle);
                commands.entity(drop).insert((
                    PendingFood {
                        food: Food {
                            radius: DROP_RADIUS,
                            growth: 0.25,
                        },
                        elapsed: 0.0,
                        delay: 0.12 * i as f32 / count as f32,
                        angle,
                    },
                    Transform::from_translation(pos * (GLOBE_RADIUS + 0.005))
                        .with_scale(Vec3::splat(0.00375))
                        .with_rotation(
                            orientation(pos, tangent(pos)) * Quat::from_rotation_z(angle),
                        ),
                ));
                occupied.push(pos);
            }
        }

        death.elapsed += time.delta_secs();
        let progress = (death.elapsed / DEATH_DURATION).clamp(0.0, 1.0);
        let radius = (death.snake.width * (1.0 - progress).powf(1.5)).max(0.001);
        update_snake_visual(&death.snake, radius, &mut meshes, &mut transforms);
        if progress >= 1.0 {
            commands.entity(entity).despawn();
            if death.snake.bot.is_none() {
                // Let the player see their own transformation before
                // displaying Game Over and pausing.
                next_state.set(GameState::GameOver);
            }
        }
    }
}

/// Sample evenly along the actual curved body (rather than a straight
/// line between head and tail). A longer snake leaves more food.
fn drop_positions(snake: &Snake) -> Vec<Vec3> {
    let length: f32 = snake.elements.iter().map(|e| e.length).sum();
    let count = ((length / DROP_SPACING).ceil() as usize).clamp(1, MAX_DROPS_PER_SNAKE);
    let mut positions = Vec::with_capacity(count);
    let mut index = 0;
    let mut start = 0.0;
    for i in 0..count {
        let distance = length * (i as f32 + 0.5) / count as f32;
        while index + 1 < snake.elements.len() && distance > start + snake.elements[index].length {
            start += snake.elements[index].length;
            index += 1;
        }
        if let Some(element) = snake.elements.get(index) {
            let (normal, _) = element.pos((distance - start).clamp(0.0, element.length));
            positions.push(normal);
        }
    }
    positions
}
