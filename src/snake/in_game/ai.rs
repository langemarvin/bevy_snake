use bevy::prelude::*;

use super::{
    collision::Body,
    planet::{direction_to, distance},
    SnakeElement,
};

/// Evaluate actual curves over the globe, avoiding other snakes.
pub(super) struct AiDecision {
    pub curvature: f32,
    pub boost_approach: bool,
}

pub(super) fn choose_action(body: &Body, bodies: &[Body], food: &[Vec3]) -> AiDecision {
    let target = food.iter().copied().min_by(|a, b| {
        target_cost(body.head, body.direction, *a).total_cmp(&target_cost(
            body.head,
            body.direction,
            *b,
        ))
    });
    let has_food = target.is_some();
    let target =
        target.unwrap_or_else(|| super::planet::advance(body.head, body.direction, 0.0, 0.9).0);

    let curvature = [-2.4_f32, -1.2, 0.0, 1.2, 2.4]
        .into_iter()
        .map(|curvature| {
            let path = SnakeElement {
                normal: body.head,
                direction: body.direction,
                curvature,
                length: 0.95,
            };
            let mut clearance_score = 0.0;
            let mut endpoint = body.head;
            let mut direction = body.direction;
            let mut closest = distance(body.head, target);
            for step in 1..=12 {
                let (n, dir) = path.pos(path.length * step as f32 / 12.0);
                endpoint = n;
                direction = dir;
                closest = closest.min(distance(endpoint, target));
                let blocked = bodies.iter().any(|other| {
                    other.hits(endpoint, body.radius + 0.04, other.entity == body.entity)
                });
                if blocked {
                    clearance_score -= 50.0 + (12 - step) as f32 * 12.0;
                    break;
                }
                clearance_score += 2.0;
            }
            let toward = direction_to(endpoint, target);
            let score = clearance_score - distance(endpoint, target) * 1.3 - closest * 3.0
                + direction.dot(toward) * 0.8
                - curvature.abs() * 0.03;
            (curvature, score)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(curve, _)| curve)
        .unwrap_or(0.0);
    let distance_to_food = distance(body.head, target);
    let boost_approach = has_food
        && (0.25..=0.95).contains(&distance_to_food)
        && body.direction.dot(direction_to(body.head, target)) > 0.75
        && curvature.abs() <= 1.2
        && boost_runway_clear(body, bodies, curvature, distance_to_food);
    AiDecision {
        curvature,
        boost_approach,
    }
}

// A short sprint needs more clearance than normal steering. Check the
// chosen curved route past the fruit, including predicted approaching heads.
pub(super) fn boost_runway_clear(
    body: &Body,
    bodies: &[Body],
    curvature: f32,
    fruit_distance: f32,
) -> bool {
    let runway = (fruit_distance + 0.35).max(0.85);
    let path = SnakeElement {
        normal: body.head,
        direction: body.direction,
        curvature,
        length: runway,
    };
    (1..=12).all(|step| {
        let (point, _) = path.pos(runway * step as f32 / 12.0);
        bodies.iter().all(|other| {
            let is_self = other.entity == body.entity;
            !other.hits(point, body.radius + 0.07, is_self)
                && (is_self || !other.spawn_danger(point, body.radius))
        })
    })
}

fn target_cost(head: Vec3, forward: Vec3, target: Vec3) -> f32 {
    distance(head, target) + (1.0 - forward.dot(direction_to(head, target))) * 0.65
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn similarly_close_fruit_in_front_is_preferred() {
        assert!(
            target_cost(Vec3::Z, Vec3::X, Vec3::new(0.2, 0.0, 1.0).normalize())
                < target_cost(Vec3::Z, Vec3::X, Vec3::new(-0.2, 0.0, 1.0).normalize())
        );
    }
}
