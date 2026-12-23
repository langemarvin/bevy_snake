use bevy::prelude::*;

use crate::snake::{
    hud::{PickupCollected, PickupKind},
    GameState, Scoreboard,
};

use super::{
    death::DyingSnake,
    food::{Food, Heart, PickupId},
    planet::{direction_to, distance, GLOBE_RADIUS},
    rewind::RewindHistory,
    Snake,
};

/// Immutable world-space body snapshot. Arc segments are sampled finely
/// in 3D, so the globe has no coordinate seam or special pole collision.
pub(super) struct Body {
    pub entity: Entity,
    pub head: Vec3,
    pub direction: Vec3,
    pub radius: f32,
    max_speed: f32,
    segments: Vec<(Vec3, Vec3, f32)>,
}

impl Body {
    pub fn new(entity: Entity, snake: &Snake) -> Self {
        let last = snake.elements.last().expect("snake always has a path");
        let (head, direction) = last.pos(last.length);
        let mut segments = Vec::new();
        let mut distance_to_head = 0.0;
        for elem in snake.elements.iter().rev() {
            let steps = (elem.length / 0.05).ceil().max(1.0) as usize;
            for step in (0..steps).rev() {
                let start = elem.length * step as f32 / steps as f32;
                let end = elem.length * (step + 1) as f32 / steps as f32;
                let (a, _) = elem.pos(start);
                let (b, _) = elem.pos(end);
                segments.push((a * GLOBE_RADIUS, b * GLOBE_RADIUS, distance_to_head));
                distance_to_head += end - start;
            }
        }
        Self {
            entity,
            head,
            direction,
            radius: snake.width,
            max_speed: snake.speed * if snake.bot.is_none() { 2.0 } else { 1.0 },
            segments,
        }
    }

    pub fn spawn_danger(&self, point: Vec3, spawn_radius: f32) -> bool {
        head_spawn_danger(
            self.head,
            self.direction,
            self.radius,
            self.max_speed,
            point,
            spawn_radius,
        )
    }

    pub fn hits(&self, point: Vec3, radius: f32, own_body: bool) -> bool {
        let clearance = self.radius + radius;
        let world_pos = point * GLOBE_RADIUS;
        self.segments.iter().any(|&(a, b, d)| {
            (!own_body || d > clearance * 2.0 + 0.10)
                && segment_distance_squared(world_pos, a, b) < clearance * clearance
        })
    }
}

/// Keep spawns outside the head's nearby ring and likely forward
/// approach over the sphere; no wrapping artefacts at the poles.
fn head_spawn_danger(
    head: Vec3,
    direction: Vec3,
    head_radius: f32,
    max_speed: f32,
    point: Vec3,
    spawn_radius: f32,
) -> bool {
    let distance = distance(head, point);
    let combined = head_radius + spawn_radius;
    if distance < combined + 0.65 {
        return true;
    }
    if distance > max_speed * 0.75 + combined + 0.9 {
        return false;
    }
    let offset = direction_to(head, point) * distance;
    let along = offset.dot(direction);
    let sideways = offset.dot(head.cross(direction)).abs();
    along >= 0.0 && along < max_speed * 0.75 + combined && sideways < 0.30 + combined + along * 0.45
}

fn segment_distance_squared(point: Vec3, a: Vec3, b: Vec3) -> f32 {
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
    food: Query<(Entity, &Transform, &Food)>,
    hearts: Query<(Entity, &Transform, &Heart, &PickupId)>,
    mut snakes: Query<(Entity, &mut Snake)>,
    mut scoreboard: ResMut<Scoreboard>,
    mut history: ResMut<RewindHistory>,
    mut next_state: ResMut<NextState<GameState>>,
    mut collected: MessageWriter<PickupCollected>,
) {
    let bodies: Vec<_> = snakes.iter().map(|(e, s)| Body::new(e, &s)).collect();
    let dead: Vec<_> = bodies
        .iter()
        .filter(|body| {
            // There is no blocked terrain or outer border, but both another
            // snake and a non-adjacent part of one's own body are lethal.
            bodies
                .iter()
                .any(|other| other.hits(body.head, body.radius, other.entity == body.entity))
        })
        .map(|body| body.entity)
        .collect();

    // A heart protects the player once. Switch state before destroying
    // any world entities or awarding points on this fatal simulation tick.
    if scoreboard.hearts > 0
        && dead
            .iter()
            .any(|e| snakes.get(*e).is_ok_and(|(_, s)| s.bot.is_none()))
        && history.begin()
    {
        scoreboard.hearts -= 1;
        next_state.set(GameState::Rewinding);
        return;
    }

    // Surviving players earn ten score apples and a heart when an enemy
    // head hits their body. Replaying a bot life after a rewind can earn
    // its score again, but its heart is only awarded once.
    if let Some(player) = bodies.iter().find(|b| {
        !dead.contains(&b.entity) && snakes.get(b.entity).is_ok_and(|(_, s)| s.bot.is_none())
    }) {
        for enemy in bodies
            .iter()
            .filter(|b| dead.contains(&b.entity) && player.hits(b.head, b.radius, false))
        {
            let Ok((_, s)) = snakes.get(enemy.entity) else {
                continue;
            };
            if s.bot.is_none() {
                continue;
            }
            scoreboard.score = scoreboard.score.saturating_add(10);
            collected.write(PickupCollected {
                world_position: enemy.head * GLOBE_RADIUS,
                kind: PickupKind::Apple,
            });
            if history.rewarded_kills.insert(s.life_id) {
                scoreboard.hearts = scoreboard.hearts.saturating_add(1);
                collected.write(PickupCollected {
                    world_position: enemy.head * GLOBE_RADIUS,
                    kind: PickupKind::Heart,
                });
            }
        }
        // Bots cannot take a player's rare heart pickup.
        for (entity, transform, heart, id) in &hearts {
            if distance(player.head, transform.translation.normalize())
                < player.radius + heart.radius
            {
                commands.entity(entity).despawn();
                if history.claimed_hearts.insert(id.0) {
                    scoreboard.hearts = scoreboard.hearts.saturating_add(1);
                    collected.write(PickupCollected {
                        world_position: transform.translation,
                        kind: PickupKind::Heart,
                    });
                }
            }
        }
    }

    for entity in &dead {
        let Ok((_, snake)) = snakes.get(*entity) else {
            continue;
        };
        commands
            .entity(*entity)
            .remove::<Snake>()
            .insert(DyingSnake::new(snake.clone()));
    }

    // One claim per apple. Only living snakes can consume the food.
    for (entity, transform, fruit) in &food {
        let pos = transform.translation.normalize();
        let winner = bodies
            .iter()
            .filter(|b| {
                !dead.contains(&b.entity) && distance(b.head, pos) < b.radius + fruit.radius
            })
            .min_by(|a, b| {
                distance(a.head, pos)
                    .total_cmp(&distance(b.head, pos))
                    .then_with(|| a.entity.to_bits().cmp(&b.entity.to_bits()))
            });
        if let Some(winner) = winner {
            if let Ok((_, mut snake)) = snakes.get_mut(winner.entity) {
                commands.entity(entity).despawn();
                snake.change_length += fruit.growth;
                snake.width = (snake.width + 0.00025).min(0.15);
                if snake.bot.is_none() {
                    scoreboard.score = scoreboard.score.saturating_add(1);
                    collected.write(PickupCollected {
                        world_position: transform.translation,
                        kind: PickupKind::Apple,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::planet::advance;
    use super::*;

    #[test]
    fn spawn_excludes_nearby_heads_and_their_forward_path() {
        let at = |arc| advance(Vec3::Z, Vec3::X, 0.0, arc).0;
        let danger = |p| head_spawn_danger(Vec3::Z, Vec3::X, 0.05, 3.0, p, 0.05);
        assert!(danger(at(2.0)));
        assert!(danger(advance(Vec3::Z, Vec3::Y, 0.0, 0.6).0));
        assert!(!danger(at(-1.5)));
        assert!(!danger(-Vec3::Z));
    }

    #[test]
    fn segment_distance_works_at_arbitrary_orientation() {
        assert!(
            (segment_distance_squared(Vec3::new(0.5, 0.1, 0.0), Vec3::ZERO, Vec3::X) - 0.01).abs()
                < 0.00001
        );
        assert_eq!(
            segment_distance_squared(Vec3::X, Vec3::ZERO, Vec3::ZERO),
            1.0
        );
    }
}
