use std::ops::{Add, Range};

use bevy::{
    sprite::collide_aabb::{collide, Collision},
    math::{Vec2, Vec3Swizzles, Vec3},
    pbr::{PbrBundle, StandardMaterial},
    prelude::{
        shape::Icosphere, Assets, Color, Commands, Component, Entity, Mesh, Query, Res, ResMut,
        State, Transform, info, AnyOf,
    },
};
use rand::Rng;

use crate::snake::{GameState, Scoreboard};

use super::Snake;

#[derive(Debug, Clone, Component)]
pub struct RoundObstacle {
    radius: f32,
}

#[derive(Debug, Clone, Component)]
pub struct Border;

#[derive(Debug, Clone, Component)]
pub struct Growth {
    pub length: f32,
    pub width: f32,
}

#[derive(Debug, Clone, Component)]
pub struct Points(pub i32);

pub fn check_obstacles(
    mut commands: Commands,
    mut state: ResMut<State<GameState>>,
    obstacle_query: Query<(
        Entity,
        &Transform,
        AnyOf<(&RoundObstacle, &Border)>,
        Option<&Growth>,
        Option<&Points>,
    )>,
    mut snakes_query: Query<(&mut Snake, &Transform)>,
    mut scoreboard: ResMut<Scoreboard>,
) {
    let mut game_over = false;
    for (mut snake, snake_transform) in snakes_query.iter_mut() {
        if let Some(head) = snake.elements.last() {
            let (x, y, _) = head.pos(head.length);
            let pos = snake_transform.translation.xy().add(Vec2::new(x, y));
            // Check tale
            {
                let mut pos = 0.;
                let mut collision = None;
                let head_pos = Vec2::new(x, y);
                for elem in snake.elements.iter() {
                    while pos < elem.length {
                        let (x, y, _) = elem.pos(pos);
                        if head_pos.distance(Vec2::new(x, y)) < snake.width * 2. && collision == None {
                            collision = Some(0.);
                        }
                        if let Some(distance_to_head) = collision.as_mut() {
                            *distance_to_head += 0.1;
                        }
                        pos += 0.1;
                    } 
                    pos -= elem.length;
                }
                if let Some(distance_to_head) = collision {
                    if distance_to_head > snake.width * 2. + 2. {
                        game_over = true;
                    }
                }
            }
            // Check other obstacles
            for (entity, transform, (round_obstacle, border), growth, points) in obstacle_query.iter() {
                if border.is_some() {
                    let collision = collide(
                        Vec3::new(pos.x, pos.y, 0.),
                        Vec2::new(snake.width, snake.width),
                        transform.translation,
                        transform.scale.truncate(),
                    );
                    if collision.is_some() {
                        game_over = true;
                    }
                } else if let Some(obstacle) = round_obstacle {
                    let distance = pos.distance(transform.translation.xy());
                    if distance < snake.width + obstacle.radius {
                        // Despawn obstacle
                        commands.entity(entity).despawn();
                        // Update snake
                        if let Some(growth) = growth {
                            snake.change_length += growth.length;
                            snake.width = (snake.width + growth.width).max(0.02);
                        }
                        // Update scoreboard
                        if let Some(points) = points {
                            scoreboard.score = (scoreboard.score as i32 + points.0).max(0) as u32;
                        }
                    }
                }
            }
        }
    }
    if game_over {
        state
            .overwrite_set(GameState::GameOver)
            .expect("Game already over");
    }
}

pub fn spawn_obstacle(
    state: Res<State<GameState>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    snakes_query: Query<(&Snake, &Transform)>,
) {
    if !matches!(*state.current(), GameState::InGame) {
        return;
    }
    const RANGE: Range<f32> = -3.0..3.0;
    let mut rng = rand::thread_rng();
    'attempt: for _ in 0..10 {
        let x: f32 = rng.gen_range(RANGE);
        let y: f32 = rng.gen_range(RANGE);
        let obstacle_pos = Vec2::new(x, y);
        for (snake, snake_transform) in snakes_query.iter() {
            if let Some(head) = snake.elements.last() {
                let (x, y, _) = head.pos(head.length);
                let pos = snake_transform.translation.xy().add(Vec2::new(x, y));
                if obstacle_pos.distance(pos) < 0.5 {
                    continue 'attempt;
                }
            }
        }
        let strength: f32 = rng.gen_range(0.0..1.0);

        let radius = (1.5 - strength) * 0.05;
        let mesh = meshes.add(Mesh::from(Icosphere {
            radius,
            subdivisions: 5,
        }));
        let material = materials.add(StandardMaterial {
            base_color: Color::rgb(1.0 - strength, 0., strength),
            ..Default::default()
        });
        let length_growth = strength * 2.0;
        let width_growth = (strength - 0.5) * 0.0005;

        let mut entity = commands.spawn();
        entity.insert(RoundObstacle { radius });
        entity.insert_bundle(PbrBundle {
            mesh,
            material,
            transform: Transform::from_xyz(x, y, 0.),
            ..Default::default()
        });
        entity.insert(Growth {
            length: length_growth,
            width: width_growth,
        });
        entity.insert(Points(if strength > 0.8 { 2 } else { 1 }));
        break;
    }
}
