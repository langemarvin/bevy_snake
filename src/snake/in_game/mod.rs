mod collision;
mod movement;
mod render;

use std::{
    f32::consts::PI,
    ops::{Add, Range},
};

use bevy::{
    core::{FixedTimestep, Time},
    input::Input,
    math::{Vec2, Vec3Swizzles},
    pbr::{PbrBundle, StandardMaterial},
    prelude::{
        shape::Icosphere, App, Assets, BuildChildren, Color, Commands, Component, CoreStage,
        DespawnRecursiveExt, Entity, GlobalTransform, Handle, KeyCode, Mesh, Or,
        ParallelSystemDescriptorCoercion, Plugin, Query, Res, ResMut, State, SystemLabel,
        SystemSet, Transform, With,
    },
    render::{
        mesh::{Indices, VertexAttributeValues},
        render_resource::PrimitiveTopology,
    },
};
use rand::Rng;

use self::{collision::Obstacle, movement::MoveSnakesLabel};

use super::{GameState, Scoreboard};

#[derive(Debug, Default)]
pub struct InGamePlugin;

impl Plugin for InGamePlugin {
    fn build(&self, app: &mut App) {
        app.add_system_set(SystemSet::on_enter(GameState::InGame).with_system(try_setup))
            .add_system_to_stage(
                CoreStage::PreUpdate,
                collision::spawn_obstacle.with_run_criteria(FixedTimestep::step(3.0)),
            )
            .add_system_set(
                SystemSet::on_update(GameState::InGame)
                    .with_system(movement::move_snakes.label(MoveSnakesLabel))
                    .with_system(collision::check_obstacles.after(MoveSnakesLabel))
                    .with_system(render::update_meshes.after(MoveSnakesLabel)),
            );
    }
}

#[derive(Debug, Component)]
pub struct Snake {
    pub(self) elements: Vec<SnakeElement>,
    pub(self) body_mesh: Handle<Mesh>,
    pub(self) material: Handle<StandardMaterial>,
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

fn try_setup(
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
