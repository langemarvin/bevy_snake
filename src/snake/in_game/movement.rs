use std::f32::consts::PI;

use bevy::{
    core::Time,
    input::Input,
    prelude::{KeyCode, Query, Res, SystemLabel, Transform, With, Local, Or, Without}, math::{Quat, Vec3}, render::{camera::Camera3d}, pbr::PointLight,
};

use super::{Snake, SnakeElement};

#[derive(SystemLabel, PartialEq, Eq, Hash, Debug, Clone)]
pub struct MoveSnakesLabel;

pub fn move_snakes(
    time: Res<Time>,
    inputs: Res<Input<KeyCode>>,
    mut snakes_query: Query<&mut Snake>,
    mut camera_query: Query<&mut Transform, (With<Camera3d>, Without<PointLight>)>,
    mut light_query: Query<&mut Transform, (With<PointLight>, Without<Camera3d>)>,
    mut camera_direction: Local<f32>
) {
    if time.delta_seconds() > 0.5 {
        return;
    }
    let mut curvature = 0f32;
    let speed_multiplier = if inputs.any_pressed([KeyCode::W, KeyCode::Up]) { 2. } else {  1. };
    if inputs.any_pressed([KeyCode::A, KeyCode::Left]) {
        curvature -= 1.;
    }
    if inputs.any_pressed([KeyCode::D, KeyCode::Right]) {
        curvature += 1.;
    }
    for mut snake in snakes_query.iter_mut() {
        let movement = speed_multiplier * snake.speed * time.delta_seconds();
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
        // Update camera
        if let Some(head) = snake.elements.last_mut() {
            let (x, y, direction) = head.pos(head.length);
            let mut camera_transform = camera_query.single_mut(); 
            let target_direction = direction - 0.5 * PI;
            let speed = ((target_direction - *camera_direction) * 0.2).abs().min(0.2).max(0.01);
            let new_rotation = *camera_direction + (target_direction - *camera_direction) * speed;
            camera_transform.rotation = Quat::from_euler(bevy::math::EulerRot::XYZ, 0., 0., new_rotation);
            camera_transform.translation = Vec3::new(x, y, 1.0);
            *camera_direction = new_rotation;
            for mut light_transform in light_query.iter_mut() {
                light_transform.translation = Vec3::new(x, y, 1.0);
            }
        }
    }
}
