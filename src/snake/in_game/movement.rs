use bevy::{
    input::ButtonInput,
    prelude::{KeyCode, Query, Res},
    time::{Time, Virtual},
};

use super::{Snake, SnakeElement};

pub fn move_snakes(
    inputs: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Virtual>>,
    mut snakes_query: Query<&mut Snake>,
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
    }
}
