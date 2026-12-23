use bevy::prelude::*;

use super::collision::{inside_arena, Body};
use super::SnakeElement;

/// Evaluate short curved paths against the walls and all snake bodies.
/// Prefer paths approaching a reachable apple, but safety wins.
pub(super) fn choose_curvature(body: &Body, bodies: &[Body], food: &[Vec2]) -> f32 {
    let forward = Vec2::new(body.direction.cos(), body.direction.sin());
    // Penalise targets far behind the current heading. This prevents
    // orbiting a nearby fruit that needs a large U-turn.
    let target = food
        .iter()
        .copied()
        .min_by(|a, b| {
            target_cost(body.head, forward, *a).total_cmp(&target_cost(body.head, forward, *b))
        })
        .unwrap_or(Vec2::ZERO);

    [-2.4_f32, -1.2, 0.0, 1.2, 2.4]
        .into_iter()
        .map(|curvature| {
            let path = SnakeElement {
                x: body.head.x,
                y: body.head.y,
                direction: body.direction,
                curvature,
                length: 0.95,
            };
            let mut clearance_score = 0.0;
            let mut endpoint = body.head;
            let mut direction = body.direction;
            let mut closest = body.head.distance(target);
            for step in 1..=12 {
                let distance = path.length * step as f32 / 12.0;
                let (x, y, dir) = path.pos(distance);
                endpoint = Vec2::new(x, y);
                direction = dir;
                closest = closest.min(endpoint.distance(target));
                let blocked = !inside_arena(endpoint, body.radius + 0.08)
                    || bodies.iter().any(|other| {
                        other.hits(endpoint, body.radius + 0.04, other.entity == body.entity)
                    });
                if blocked {
                    // Crashing soon is much worse than a distant risk.
                    clearance_score -= 50.0 + (12 - step) as f32 * 12.0;
                    break;
                }
                clearance_score += 2.0;
            }
            let heading = Vec2::new(direction.cos(), direction.sin());
            let toward = (target - endpoint).normalize_or_zero();
            let score = clearance_score - endpoint.distance(target) * 1.3 - closest * 3.0
                + heading.dot(toward) * 0.8
                - curvature.abs() * 0.03;
            (curvature, score)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(curve, _)| curve)
        .unwrap_or(0.0)
}

fn target_cost(head: Vec2, forward: Vec2, target: Vec2) -> f32 {
    let offset = target - head;
    offset.length() + (1.0 - forward.dot(offset.normalize_or_zero())) * 0.65
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn similarly_close_fruit_in_front_is_preferred() {
        assert!(
            target_cost(Vec2::ZERO, Vec2::X, Vec2::X) < target_cost(Vec2::ZERO, Vec2::X, -Vec2::X)
        );
    }
}
