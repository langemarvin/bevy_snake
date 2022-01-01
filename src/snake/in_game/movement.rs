use bevy::{
    core::Time,
    input::Input,
    prelude::{KeyCode, Query, Res, SystemLabel},
};

use super::{Snake, SnakeElement};

#[derive(SystemLabel, PartialEq, Eq, Hash, Debug, Clone)]
pub struct MoveSnakesLabel;

pub fn move_snakes(
    time: Res<Time>,
    inputs: Res<Input<KeyCode>>,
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
