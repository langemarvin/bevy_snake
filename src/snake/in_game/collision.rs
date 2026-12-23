use bevy::prelude::*;

use crate::snake::{GameState, Scoreboard};

use super::{food::Food, Snake};

/// The visible rail centres remain at +/-4 and +/-3.5. Collision uses
/// their inner edges so fitting the camera never changes the playfield.
pub(super) fn inside_arena(point: Vec2, radius: f32) -> bool {
    point.x.abs() + radius < 3.95 && point.y.abs() + radius < 3.45
}

/// Immutable geometry of one snake at the start of a simulation step.
/// Taking snapshots makes comparisons independent of ECS iteration order.
pub(super) struct Body {
    pub entity: Entity,
    pub head: Vec2,
    pub direction: f32,
    pub radius: f32,
    max_speed: f32,
    segments: Vec<(Vec2, Vec2, f32)>,
}

impl Body {
    pub fn new(entity: Entity, snake: &Snake) -> Self {
        let last = snake.elements.last().expect("snake always has a path");
        let (x, y, direction) = last.pos(last.length);
        let mut segments = Vec::new();
        let mut distance_to_head = 0.0;
        for elem in snake.elements.iter().rev() {
            let steps = (elem.length / 0.05).ceil().max(1.0) as usize;
            for step in (0..steps).rev() {
                let start = elem.length * step as f32 / steps as f32;
                let end = elem.length * (step + 1) as f32 / steps as f32;
                let (ax, ay, _) = elem.pos(start);
                let (bx, by, _) = elem.pos(end);
                segments.push((Vec2::new(ax, ay), Vec2::new(bx, by), distance_to_head));
                distance_to_head += end - start;
            }
        }
        Self {
            entity,
            head: Vec2::new(x, y),
            direction,
            radius: snake.width,
            max_speed: snake.speed * if snake.bot.is_none() { 2.0 } else { 1.0 },
            segments,
        }
    }

    /// Spawn exclusion includes a close ring in every direction and an
    /// expanding forward corridor. The latter accounts for reaction time
    /// at maximum speed, including the player's boost, not just current
    /// body geometry.
    pub fn spawn_danger(&self, point: Vec2, spawn_radius: f32) -> bool {
        head_spawn_danger(
            self.head,
            self.direction,
            self.radius,
            self.max_speed,
            point,
            spawn_radius,
        )
    }

    pub fn hits(&self, point: Vec2, radius: f32, own_body: bool) -> bool {
        let clearance = self.radius + radius;
        self.segments.iter().any(|&(a, b, distance)| {
            // The head is naturally connected to its own neck; don't
            // mistake that connection for a collision with its tail.
            (!own_body || distance > clearance * 2.0 + 0.10)
                && segment_distance_squared(point, a, b) < clearance * clearance
        })
    }
}

fn head_spawn_danger(
    head: Vec2,
    direction: f32,
    head_radius: f32,
    max_speed: f32,
    point: Vec2,
    spawn_radius: f32,
) -> bool {
    let offset = point - head;
    let combined_radius = head_radius + spawn_radius;
    // Protect immediate turns in either direction.
    let near = combined_radius + 0.65;
    if offset.length_squared() < near * near {
        return true;
    }
    let forward = Vec2::new(direction.cos(), direction.sin());
    let along = offset.dot(forward);
    let sideways = offset.dot(Vec2::new(-forward.y, forward.x)).abs();
    // About 0.75 s to react; widen the corridor for steering instead of
    // assuming the head continues on a perfectly straight line.
    along >= 0.0
        && along < max_speed * 0.75 + combined_radius
        && sideways < 0.30 + combined_radius + along * 0.45
}

fn segment_distance_squared(point: Vec2, a: Vec2, b: Vec2) -> f32 {
    let delta = b - a;
    let t = if delta.length_squared() > f32::EPSILON {
        ((point - a).dot(delta) / delta.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    point.distance_squared(a + delta * t)
}

pub fn check_collisions(
    mut commands: Commands,
    mut next_state: ResMut<NextState<GameState>>,
    food: Query<(Entity, &Transform, &Food)>,
    mut snakes: Query<(Entity, &mut Snake)>,
    mut scoreboard: ResMut<Scoreboard>,
) {
    let bodies: Vec<_> = snakes.iter().map(|(e, s)| Body::new(e, &s)).collect();
    let dead: Vec<_> = bodies
        .iter()
        .filter(|body| {
            !inside_arena(body.head, body.radius)
                || bodies
                    .iter()
                    .any(|other| other.hits(body.head, body.radius, other.entity == body.entity))
        })
        .map(|body| body.entity)
        .collect();

    for entity in &dead {
        let Ok((_, snake)) = snakes.get(*entity) else {
            continue;
        };
        if snake.bot.is_some() {
            // Child head and tail meshes are removed with the snake.
            // The missing bot slot will respawn with an entirely fresh path.
            commands.entity(*entity).despawn();
        } else {
            next_state.set(GameState::GameOver);
        }
    }

    // One apple can only be claimed once, even if several heads reach it
    // during the same fixed tick. The closest surviving head wins.
    for (entity, transform, fruit) in &food {
        let pos = transform.translation.truncate();
        let winner = bodies
            .iter()
            .filter(|b| !dead.contains(&b.entity) && b.head.distance(pos) < b.radius + fruit.radius)
            .min_by(|a, b| {
                a.head
                    .distance_squared(pos)
                    .total_cmp(&b.head.distance_squared(pos))
                    .then_with(|| a.entity.to_bits().cmp(&b.entity.to_bits()))
            });
        if let Some(winner) = winner {
            if let Ok((_, mut snake)) = snakes.get_mut(winner.entity) {
                commands.entity(entity).despawn();
                snake.change_length += fruit.growth;
                snake.width = (snake.width + 0.00025).min(0.15);
                if snake.bot.is_none() {
                    scoreboard.score = scoreboard.score.saturating_add(1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_excludes_nearby_heads_and_their_forward_path() {
        let danger = |point| head_spawn_danger(Vec2::ZERO, 0.0, 0.05, 3.0, point, 0.05);
        assert!(danger(Vec2::new(0.0, 0.6))); // near a turning head
        assert!(danger(Vec2::new(2.0, 0.0))); // boosted player approaching
        assert!(danger(Vec2::new(1.5, 0.6))); // likely turn
        assert!(!danger(Vec2::new(-1.5, 0.0))); // behind the head
        assert!(!danger(Vec2::new(0.0, 2.0))); // well off its path
        assert!(head_spawn_danger(
            Vec2::ZERO,
            std::f32::consts::FRAC_PI_2,
            0.05,
            1.25,
            Vec2::new(0.0, 0.9),
            0.05
        ));
    }

    #[test]
    fn wall_uses_visible_inner_edge() {
        assert!(inside_arena(Vec2::new(3.8, 0.0), 0.05));
        assert!(!inside_arena(Vec2::new(3.94, 0.0), 0.05));
        assert!(!inside_arena(Vec2::new(0.0, -3.44), 0.05));
    }

    #[test]
    fn distance_detects_between_samples_and_degenerate_segments() {
        assert!(
            (segment_distance_squared(Vec2::new(0.5, 0.1), Vec2::ZERO, Vec2::X) - 0.01).abs()
                < 0.00001
        );
        assert_eq!(
            segment_distance_squared(Vec2::X, Vec2::ZERO, Vec2::ZERO),
            1.0
        );
    }
}
