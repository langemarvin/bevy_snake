use std::f32::consts::PI;

use bevy::{
    input::ButtonInput,
    math::{Quat, Vec3},
    prelude::{
        Camera3d, KeyCode, Local, ParamSet, PointLight, Query, Res, Transform, With, Without,
    },
    time::{Time, Virtual},
};

use super::{Snake, SnakeElement};

pub fn move_snakes(
    inputs: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Virtual>>,
    mut snakes_query: Query<&mut Snake>,
    mut param_set: ParamSet<(
        Query<&mut Transform, (With<Camera3d>, Without<PointLight>)>,
        Query<&mut Transform, (With<PointLight>, Without<Camera3d>)>,
    )>,
    mut camera_direction: Local<f32>,
) {
    let mut curvature = 0f32;
    let speed_multiplier = if inputs.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) {
        2.
    } else {
        1.
    };
    if inputs.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) {
        curvature -= 1.;
    }
    if inputs.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) {
        curvature += 1.;
    }
    for mut snake in snakes_query.iter_mut() {
        let movement = speed_multiplier * snake.speed * time.delta_secs();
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
            {
                let mut camera_query = param_set.p0();
                let Ok(mut camera_transform) = camera_query.single_mut() else {
                    continue;
                };
                let target_direction = direction - 0.5 * PI;
                let speed = ((target_direction - *camera_direction) * 0.2)
                    .abs()
                    .min(0.2)
                    .max(0.01);
                let new_rotation =
                    *camera_direction + (target_direction - *camera_direction) * speed;
                camera_transform.rotation =
                    Quat::from_euler(bevy::math::EulerRot::XYZ, 0., 0., new_rotation);
                camera_transform.translation = Vec3::new(x, y, 1.0);
                *camera_direction = new_rotation;
            }
            for mut light_transform in param_set.p1().iter_mut() {
                light_transform.translation = Vec3::new(x, y, 1.0);
            }
        }
    }
}
