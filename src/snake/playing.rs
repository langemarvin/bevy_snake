use std::{
    f32::consts::PI,
    ops::{Add, Range},
};

use bevy::{
    core::Time,
    input::Input,
    math::{Vec2, Vec3Swizzles},
    pbr::{PbrBundle, StandardMaterial},
    prelude::{
        shape::Icosphere, Assets, BuildChildren, Color, Commands, Component, DespawnRecursiveExt,
        Entity, GlobalTransform, KeyCode, Mesh, Or, Query, Res, ResMut, State, Transform, With,
    },
    render::{mesh::{Indices, VertexAttributeValues}, render_resource::PrimitiveTopology},
};
use rand::Rng;

use super::{GameState, Scoreboard, Snake, SnakeElement};

#[derive(Debug, Clone, Component)]
pub struct Obstacle {
    radius: f32,
}

#[derive(Debug, Clone, Component)]
pub struct Growth {
    pub length: f32,
    pub width: f32,
}

#[derive(Debug, Clone, Component)]
pub struct Points(pub i32);

pub fn try_setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut scoreboard: ResMut<Scoreboard>,
    entity_query: Query<(), Or<(With<Snake>, With<Obstacle>)>>,
) {
    if entity_query.iter().next().is_some() {
        return;
    }
    // Reset scoreboard
    scoreboard.score = 0;

    // Snake
    let snake_mesh = meshes.add(Mesh::new(PrimitiveTopology::TriangleStrip));
    let snake_material = materials.add(StandardMaterial {
        base_color: Color::MIDNIGHT_BLUE,
        unlit: true,
        ..Default::default()
    });

    commands
        .spawn()
        .insert(Snake {
            elements: vec![SnakeElement {
                length: 1.,
                x: 0.,
                y: 0.,
                curvature: 0.,
                direction: 0.,
            }],
            body_mesh: snake_mesh.clone(),
            material: snake_material.clone(),
            speed: 2.,
            width: 0.05,
            change_length: 0.0,
        })
        .insert(Transform::from_xyz(0., 0., 0.))
        .insert(GlobalTransform::default())
        .with_children(|parent| {
            parent.spawn_bundle(PbrBundle {
                mesh: snake_mesh.clone_weak(),
                material: snake_material.clone_weak(),
                transform: Transform::from_xyz(0., 0., 0.),
                ..Default::default()
            });
        });
}

pub fn teardown(
    mut commands: Commands,
    entity_query: Query<Entity, Or<(With<Snake>, With<Obstacle>)>>,
) {
    for entity in entity_query.iter() {
        commands.entity(entity).despawn_recursive();
    }
}

pub fn move_snakes(
    time: Res<Time>,
    inputs: ResMut<Input<KeyCode>>,
    mut snakes_query: Query<&mut Snake>,
) {
    let mut curvature = 0f32;
    if inputs.any_pressed([KeyCode::A, KeyCode::Left]) {
        curvature -= 1.;
    }
    if inputs.any_pressed([KeyCode::D, KeyCode::Right]) {
        curvature += 1.;
    }
    for mut snake in snakes_query.iter_mut() {
        let movement = snake.speed * time.delta_seconds();
        // Adjust head
        if let Some(head) = snake.elements.last_mut() {
            if head.curvature == curvature {
                head.length += movement;
            } else {
                let (x, y, direction) = head.pos(head.length);
                snake.elements.push(SnakeElement {
                    length: movement,
                    x,
                    y,
                    curvature,
                    direction,
                })
            }
        }
        // Adjust snake length
        let additional_change = snake.change_length.min(movement / 2.).max(-movement / 2.);
        snake.change_length -= additional_change;
        // Adjust tale
        let mut pos = movement - additional_change;
        let mut dead_elements = 0;
        for tale in snake.elements.iter_mut() {
            if tale.length <= pos {
                dead_elements += 1;
                pos -= tale.length;
            } else {
                let (x, y, direction) = tale.pos(pos);
                tale.length -= pos;
                tale.x = x;
                tale.y = y;
                tale.direction = direction;
                break;
            }
        }
        let dead_elements = dead_elements.min(snake.elements.len() - 1);
        snake.elements.drain(0..dead_elements);
    }
}

pub fn update_meshes(mut meshes: ResMut<Assets<Mesh>>, snakes_query: Query<&Snake>) {
    for snake in snakes_query.iter() {
        let width = snake.width;
        let mesh = meshes.get_mut(&snake.body_mesh).unwrap();
        let previous_len = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            .map(VertexAttributeValues::len)
            .unwrap_or(100);
        let mut positions: Vec<[f32; 3]> = Vec::with_capacity(previous_len);
        // Tale
        {
            if let Some(tale) = snake.elements.first() {
                let (x, y, dir) = tale.pos(0.);
                for i in 0..6 {
                    let radians = (5 - i) as f32 * 0.1 * PI;
                    let dir1 = dir - radians;
                    let dir2 = dir + radians;
                    let (x1, y1, x2, y2) = (
                        x + width * (dir1 - PI * 0.5).cos(),
                        y + width * (dir1 - PI * 0.5).sin(),
                        x + width * (dir2 + PI * 0.5).cos(),
                        y + width * (dir2 + PI * 0.5).sin(),
                    );
                    positions.push([x1, y1, 0.]);
                    positions.push([x2, y2, 0.]);
                }
            }
        }
        // Body
        {
            let mut pos = 0f32;
            for elem in snake.elements.iter() {
                if elem.curvature == 0. {
                    pos = 0.;
                } else {
                    while pos < elem.length {
                        let (x, y, dir) = elem.pos(pos);
                        let (x1, y1, x2, y2) = (
                            x + width * (dir - PI * 0.5).cos(),
                            y + width * (dir - PI * 0.5).sin(),
                            x + width * (dir + PI * 0.5).cos(),
                            y + width * (dir + PI * 0.5).sin(),
                        );
                        positions.push([x1, y1, 0.]);
                        positions.push([x2, y2, 0.]);
                        pos += 0.05;
                    }
                    pos -= elem.length;
                }
            }
        }
        // Head
        {
            if let Some(head) = snake.elements.last() {
                let (x, y, dir) = head.pos(head.length);
                let dir = dir - PI;
                for i in 0..6 {
                    let radians = i as f32 * 0.1 * PI;
                    let dir1 = dir + radians;
                    let dir2 = dir - radians;
                    let (x1, y1, x2, y2) = (
                        x + width * (dir1 + PI * 0.5).cos(),
                        y + width * (dir1 + PI * 0.5).sin(),
                        x + width * (dir2 - PI * 0.5).cos(),
                        y + width * (dir2 - PI * 0.5).sin(),
                    );
                    positions.push([x1, y1, 0.]);
                    positions.push([x2, y2, 0.]);
                }
            }
        }
        // Generate normals, uvs and temporal indices
        let normals = vec![[0f32, 0f32, 1f32]; positions.len()];
        let uvs = vec![[1f32, 1f32]; positions.len()];
        let mut indices = Vec::with_capacity(positions.len());
        for i in 1..positions.len() as u32 {
            indices.push(i);
        }
        // Update mesh
        mesh.set_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.set_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        mesh.set_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        mesh.set_indices(Some(Indices::U32(indices)));
    }
}

pub fn check_obstacles(
    mut commands: Commands,
    mut state: ResMut<State<GameState>>,
    obstacle_query: Query<(
        Entity,
        &Transform,
        &Obstacle,
        Option<&Growth>,
        Option<&Points>,
    )>,
    mut snakes_query: Query<(&mut Snake, &Transform)>,
    mut scoreboard: ResMut<Scoreboard>,
) {
    let mut game_over = false;
    let (min_x, max_x, min_y, max_y) = (-6.0, 6.0, -4.0, 4.0);
    for (mut snake, snake_transform) in snakes_query.iter_mut() {
        if let Some(head) = snake.elements.last() {
            let (x, y, _) = head.pos(head.length);
            let pos = snake_transform.translation.xy().add(Vec2::new(x, y));
            if pos.x < min_x || pos.x > max_x || pos.y < min_y || pos.y > max_y {
                game_over = true;
            }
            for (entity, transform, obstacle, growth, points) in obstacle_query.iter() {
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
    if !matches!(*state.current(), GameState::Playing) {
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
            unlit: true,
            ..Default::default()
        });
        let length_growth = (strength - 0.2) * 2.0;
        let width_growth = (strength - 0.5) * 0.005;

        let mut entity = commands.spawn();
        entity.insert(Obstacle { radius });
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
        if strength > 0.5 {
            entity.insert(Points(if strength > 0.8 { 2 } else { 1 }));
        }
        break;
    }
}
