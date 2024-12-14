mod collision;
mod movement;
mod render;

use std::f32::consts::PI;

use bevy::{
    app::{FixedUpdate, Update},
    asset::RenderAssetUsages,
    color::Srgba,
    math::Vec3,
    pbr::{
        MeshMaterial3d, PointLight,
        StandardMaterial,
    },
    prelude::{
        default, in_state, AlphaMode, App, Assets, Color, Commands, Component,
        DespawnRecursiveExt, Entity, Handle, IntoSystemConfigs,
        Mesh, Mesh3d, OnEnter, OnExit, Or, Plugin, Query, Rectangle, ResMut, Transform, With,
    },
    render::{
        render_resource::{Face, PrimitiveTopology},
        view::NoFrustumCulling,
    },
    time::{Fixed, Time, Virtual},
};
use collision::{check_obstacles, spawn_obstacle};
use movement::move_snakes;
use render::update_meshes;

use self::collision::{Border, RoundObstacle};

use super::{GameState, Scoreboard};

#[derive(Debug, Default)]
pub struct InGamePlugin;

impl Plugin for InGamePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::InGame), (try_setup, unpause_time));
        app.add_systems(OnExit(GameState::InGame), pause_time);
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
        PrimitiveTopology::TriangleStrip,
        RenderAssetUsages::all(),
    ));
    let snake_material = materials.add(StandardMaterial {
        base_color: Color::Srgba(Srgba::BLUE),
        unlit: true,
        cull_mode: Some(Face::Back),
        alpha_mode: AlphaMode::Blend,
        ..Default::default()
    });
    commands
        .spawn((Snake {
            elements: vec![SnakeElement {
                length: 1.,
                x: 0.,
                y: 0.,
                curvature: 0.,
                direction: PI,
            }],
            body_mesh: snake_mesh.clone(),
            material: snake_material.clone(),
            speed: 1.5,
            width: 0.05,
            change_length: 0.0,
        },
        Mesh3d(snake_mesh.clone_weak()),
        MeshMaterial3d(snake_material.clone_weak()),
        NoFrustumCulling
    ));
    commands.spawn(PointLight::default());

    // Borders
    let border_mesh = meshes.add(Rectangle::new(1.0, 1.0));
    let border_material = materials.add(StandardMaterial {
        base_color: Color::Srgba(Srgba::BLUE),
        unlit: true,
        ..Default::default()
    });
    commands.spawn((
        Mesh3d(border_mesh.clone()),
        MeshMaterial3d(border_material.clone()),
        Transform {
            translation: Vec3::new(-4., 0., 0.),
            scale: Vec3::new(0.1, 7.0, 1.),
            ..default()
        },
        Border,
    ));
    commands.spawn((
        Mesh3d(border_mesh.clone()),
        MeshMaterial3d(border_material.clone()),
        Transform {
            translation: Vec3::new(4., 0., 0.),
            scale: Vec3::new(0.1, 7.0, 1.),
            ..default()
        },
        Border,
    ));
    commands.spawn((
        Mesh3d(border_mesh.clone()),
        MeshMaterial3d(border_material.clone()),
        Transform {
            translation: Vec3::new(0., -3.5, 0.),
            scale: Vec3::new(8.0, 0.1, 1.),
            ..default()
        },
        Border,
    ));
    commands.spawn((
        Mesh3d(border_mesh.clone()),
        MeshMaterial3d(border_material.clone()),
        Transform {
            translation: Vec3::new(0., 3.5, 0.),
            scale: Vec3::new(8.0, 0.1, 1.),
            ..default()
        },
        Border,
    ));
}

pub fn teardown(
    mut commands: Commands,
    entity_query: Query<Entity, Or<(With<Snake>, With<RoundObstacle>, With<Border>)>>,
) {
    for entity in entity_query.iter() {
        commands.entity(entity).despawn_recursive();
    }
}
