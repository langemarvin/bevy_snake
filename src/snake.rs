use std::f32::consts::PI;

use bevy::{prelude::{Component, SystemLabel, KeyCode, Res, Query, Handle, Mesh, ResMut, Assets, Commands, OrthographicCameraBundle, FromWorld, Transform, GlobalTransform, BuildChildren, Color, OrthographicProjection}, input::Input, render::{render_resource::PrimitiveTopology, mesh::Indices}, pbr::{PbrBundle, StandardMaterial}, math::Vec3};


#[derive(Component)]
pub struct Snake {
    pub(self) elements: Vec<SnakeElement>,
    pub(self) body_mesh: Handle<Mesh>,
    pub(self) material: Handle<StandardMaterial>,
    pub(self) width: f32,
}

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
                self.direction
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
                    self.direction - a
                )
            } else {
                let x1 = self.x + r * (self.direction + PI * 0.5).cos();
                let y1 = self.y + r * (self.direction + PI * 0.5).sin();
                (
                    x1 + r * (self.direction - PI * 0.5 + a).cos(),
                    y1 + r * (self.direction - PI * 0.5 + a).sin(),
                    self.direction + a
                )
            }
        }
    }
}

#[derive(SystemLabel, PartialEq, Eq, Hash, Debug, Clone)]
pub struct MoveSnakesLabel;

pub fn move_snakes(inputs: Res<Input<KeyCode>>, mut snakes: Query<&mut Snake>) {
    let movement = 0.05f32;
    let mut curvature = 0f32;
    if inputs.any_pressed([KeyCode::A, KeyCode::Left]) {
        curvature -= 0.8;
    }
    if inputs.any_pressed([KeyCode::D, KeyCode::Right]) {
        curvature += 0.8;
    }
    for mut snake in snakes.iter_mut() {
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
                    direction
                })
            }
        }
        let mut pos = movement * 0.5;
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
        snake.elements.drain(0..dead_elements);
    }
}

pub fn update_snake_color(mut materials: ResMut<Assets<StandardMaterial>>, snakes: Query<&Snake>) {
    for snake in snakes.iter() {

    }
}

pub fn update_snake_meshes(mut meshes: ResMut<Assets<Mesh>>, snakes: Query<&Snake>) {
    for snake in snakes.iter() {
        let width = snake.width;
        let mut positions: Vec<[f32; 3]> = Vec::new();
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
        for i in 1 .. positions.len() as u32 {
            indices.push(i);
        }
        // Generate mesh
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleStrip);
        mesh.set_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.set_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        mesh.set_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        mesh.set_indices(Some(Indices::U32(indices)));
        // Update mesh
        meshes.set_untracked(&snake.body_mesh, mesh);
    }
}

pub fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let snake_mesh = meshes.add(Mesh::new(PrimitiveTopology::TriangleStrip));
    let snake_material = materials.add(StandardMaterial {
        base_color: Color::MIDNIGHT_BLUE,
        unlit: true,
        ..Default::default()
    });
    commands.spawn_bundle(OrthographicCameraBundle {
        transform: Transform::from_xyz(0.0, 0.0, 8.0)
            .looking_at(Vec3::ZERO, Vec3::Y),
        orthographic_projection: OrthographicProjection {
            scale: 0.01,
            ..Default::default()
        },
        ..OrthographicCameraBundle::new_3d()
    });
    commands
        .spawn()
        .insert(Snake {
            elements: vec![
                SnakeElement {
                    length: 1.,
                    x: 0.,
                    y: 0.,
                    curvature: 0.,
                    direction: 0.,
                }
            ],
            body_mesh: snake_mesh.clone(),
            material: snake_material.clone(),
            width: 0.05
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