mod collision;
mod movement;
mod render;

use std::f32::consts::PI;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    mesh::PrimitiveTopology,
    prelude::*,
    time::{Fixed, Virtual},
};
use collision::{check_obstacles, spawn_obstacle};
use movement::move_snakes;
use render::update_meshes;

use self::collision::RoundObstacle;

use super::{GameState, Scoreboard};

#[derive(Debug, Default)]
pub struct InGamePlugin;

impl Plugin for InGamePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::InGame), (try_setup, unpause_time));
        app.add_systems(OnExit(GameState::InGame), pause_time);
        app.add_systems(Startup, render::spawn_arena);
        app.add_systems(FixedUpdate, spawn_obstacle);
        app.add_systems(
            Update,
            (
                move_snakes,
                check_obstacles.after(move_snakes),
                update_meshes.after(move_snakes),
            )
                .run_if(in_state(GameState::InGame)),
        );
        app.insert_resource(Time::<Fixed>::from_seconds(1.));
    }
}

#[derive(Debug, Component)]
#[require(Transform)]
pub struct Snake {
    pub(self) elements: Vec<SnakeElement>,
    pub(self) body_mesh: Handle<Mesh>,
    pub(self) head_visual: Entity,
    pub(self) tail_visual: Entity,
    pub(self) speed: f32,
    pub(self) width: f32,
    pub(self) change_length: f32,
}

#[derive(Debug)]
struct SnakeElement {
    pub length: f32,
    pub x: f32,
    pub y: f32,
    pub curvature: f32,
    pub direction: f32,
}

impl SnakeElement {
    #[inline]
    fn pos(&self, pos: f32) -> (f32, f32, f32) {
        if self.curvature == 0. {
            (
                self.x + pos * self.direction.cos(),
                self.y + pos * self.direction.sin(),
                self.direction,
            )
        } else {
            let r = 1f32 / self.curvature.abs();
            let a = (pos / (2. * PI * r)) * 2. * PI;
            if self.curvature > 0. {
                let x1 = self.x + r * (self.direction - PI * 0.5).cos();
                let y1 = self.y + r * (self.direction - PI * 0.5).sin();
                (
                    x1 + r * (self.direction + PI * 0.5 - a).cos(),
                    y1 + r * (self.direction + PI * 0.5 - a).sin(),
                    self.direction - a,
                )
            } else {
                let x1 = self.x + r * (self.direction + PI * 0.5).cos();
                let y1 = self.y + r * (self.direction + PI * 0.5).sin();
                (
                    x1 + r * (self.direction - PI * 0.5 + a).cos(),
                    y1 + r * (self.direction - PI * 0.5 + a).sin(),
                    self.direction + a,
                )
            }
        }
    }
}

fn pause_time(mut time: ResMut<Time<Virtual>>) {
    time.pause();
}

fn unpause_time(mut time: ResMut<Time<Virtual>>) {
    time.unpause();
}

fn try_setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut scoreboard: ResMut<Scoreboard>,
    entity_query: Query<(), Or<(With<Snake>, With<RoundObstacle>)>>,
) {
    if entity_query.iter().next().is_some() {
        return;
    }
    // Reset scoreboard
    scoreboard.score = 0;

    // Snake
    let snake_mesh = meshes.add(Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::all(),
    ));
    let snake_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.09, 0.72, 0.44),
        perceptual_roughness: 0.36,
        ..default()
    });
    let head_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.33, 0.92, 0.55),
        perceptual_roughness: 0.36,
        ..default()
    });
    let eye_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.97, 0.97, 0.87),
        ..default()
    });
    let pupil_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.025, 0.053, 0.048),
        ..default()
    });
    let sphere = meshes.add(Sphere::new(1.0));
    let head_visual = commands
        .spawn((
            Mesh3d(sphere.clone()),
            MeshMaterial3d(head_material),
            Transform::from_scale(Vec3::splat(0.05)),
        ))
        .with_children(|head| {
            for side in [-1.0, 1.0] {
                head.spawn((
                    Mesh3d(sphere.clone()),
                    MeshMaterial3d(eye_material.clone()),
                    Transform::from_xyz(0.35, side * 0.53, 0.71).with_scale(Vec3::splat(0.29)),
                ));
                head.spawn((
                    Mesh3d(sphere.clone()),
                    MeshMaterial3d(pupil_material.clone()),
                    Transform::from_xyz(0.43, side * 0.53, 0.93).with_scale(Vec3::splat(0.14)),
                ));
            }
        })
        .id();
    let tail_visual = commands
        .spawn((
            Mesh3d(sphere),
            MeshMaterial3d(snake_material.clone()),
            Transform::from_scale(Vec3::splat(0.05)),
        ))
        .id();
    commands
        .spawn((
            Snake {
                elements: vec![SnakeElement {
                    length: 1.0,
                    x: 0.0,
                    y: 0.0,
                    curvature: 0.0,
                    direction: PI,
                }],
                body_mesh: snake_mesh.clone(),
                head_visual,
                tail_visual,
                speed: 1.5,
                width: 0.05,
                change_length: 0.0,
            },
            Mesh3d(snake_mesh),
            MeshMaterial3d(snake_material),
            NoFrustumCulling,
        ))
        .add_children(&[head_visual, tail_visual]);
}

pub fn teardown(
    mut commands: Commands,
    entity_query: Query<Entity, Or<(With<Snake>, With<RoundObstacle>)>>,
) {
    for entity in entity_query.iter() {
        commands.entity(entity).despawn();
    }
}
