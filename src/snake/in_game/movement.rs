use bevy::{
    input::ButtonInput,
    prelude::{Entity, KeyCode, Query, Res, Single, Touches, Transform, Vec3, Window, With},
    time::{Fixed, Time},
    window::PrimaryWindow,
};

use super::{ai::choose_action, collision::Body, food::Food, Snake, SnakeElement};

// Curvature is inverse turn radius in world units. The player can now
// turn 1.5 times as sharply without changing forward speed.
const PLAYER_TURN_CURVATURE: f32 = 1.5;

pub fn move_snakes(
    inputs: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Fixed>>,
    mut snakes_query: Query<(Entity, &mut Snake)>,
    food: Query<&Transform, With<Food>>,
    touches: Res<Touches>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    let mut curvature = 0f32;
    let speed_multiplier = if inputs.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) {
        2.
    } else {
        1.
    };
    if inputs.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) {
        curvature -= PLAYER_TURN_CURVATURE;
    }
    if inputs.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) {
        curvature += PLAYER_TURN_CURVATURE;
    }
    if let Some(touch) = touches.iter().next() {
        curvature = if touch.position().x < window.width() * 0.5 {
            -PLAYER_TURN_CURVATURE
        } else {
            PLAYER_TURN_CURVATURE
        };
    }
    // A tenth of a second between decisions is responsive but avoids
    // evaluating dozens of candidate trajectories at every physics tick.
    let dt = time.delta_secs();
    let rethink = snakes_query
        .iter()
        .any(|(_, s)| s.bot.is_some() && s.bot_rethink <= dt);
    let bodies: Vec<_> = if rethink {
        snakes_query.iter().map(|(e, s)| Body::new(e, &s)).collect()
    } else {
        Vec::new()
    };
    let fruit: Vec<Vec3> = if rethink {
        food.iter().map(|f| f.translation.normalize()).collect()
    } else {
        Vec::new()
    };
    for (entity, mut snake) in snakes_query.iter_mut() {
        let (curvature, speed_multiplier) = if snake.bot.is_some() {
            snake.bot_rethink -= dt;
            snake.bot_boost_remaining = (snake.bot_boost_remaining - dt).max(0.0);
            snake.bot_boost_cooldown = (snake.bot_boost_cooldown - dt).max(0.0);
            if snake.bot_rethink <= 0.0 {
                let body = bodies
                    .iter()
                    .find(|body| body.entity == entity)
                    .expect("snapshot for each snake");
                let decision = choose_action(body, &bodies, &fruit);
                snake.bot_curvature = decision.curvature;
                // At most occasional short sprints, never blindly rush a
                // distant fruit or drive into a blocked runway.
                if !decision.boost_approach {
                    snake.bot_boost_remaining = 0.0;
                } else if snake.bot_boost_remaining <= 0.0 && snake.bot_boost_cooldown <= 0.0 {
                    snake.bot_boost_remaining = 0.40;
                    snake.bot_boost_cooldown = 2.0 + (snake.bot.unwrap_or(0) % 4) as f32 * 0.20;
                }
                snake.bot_rethink = 0.10;
            }
            (
                snake.bot_curvature,
                if snake.bot_boost_remaining > 0.0 {
                    2.0
                } else {
                    1.0
                },
            )
        } else {
            (curvature, speed_multiplier)
        };
        let movement = speed_multiplier * snake.speed * time.delta_secs();
        snake.boost = super::boost::blend_boost(snake.boost, speed_multiplier > 1.0, dt);
        snake.advance_digestion(dt);
        // Adjust head
        if let Some(head) = snake.elements.last_mut() {
            if head.curvature == curvature {
                head.length += movement;
            } else {
                let (normal, direction) = head.pos(head.length);
                snake.elements.push(SnakeElement {
                    length: movement,
                    normal,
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
                let (normal, direction) = tale.pos(pos);
                tale.length -= pos;
                tale.normal = normal;
                tale.direction = direction;
                break;
            }
        }
        let dead_elements = dead_elements.min(snake.elements.len() - 1);
        snake.elements.drain(0..dead_elements);
    }
}
