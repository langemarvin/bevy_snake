use std::collections::{HashSet, VecDeque};

use bevy::{prelude::*, time::Real};

use crate::snake::{hud::PickupKind, GameState, Scoreboard};

use super::{
    death::DyingSnake,
    food::{
        spawn_apple, spawn_heart, Food, FoodAssets, Heart, HeartClock, PendingFood, PickupId,
        PickupVisual,
    },
    render::update_snake_visual,
    spawn_snake_snapshot, Snake, SnakeElement, BOT_LENGTH, BOT_WIDTH,
};

const SAMPLE_TICKS: usize = 3; // 60 Hz simulation -> 20 Hz snapshots.
const SAMPLE_RATE: f32 = 20.0;
const FRAME_COUNT: usize = 101; // 100 intervals = 5 seconds.
const PLAYBACK_SPEED: f32 = 2.5;

#[derive(Clone, Debug)]
pub(super) struct SnakeState {
    pub life_id: u64,
    pub bot: Option<usize>,
    pub elements: Vec<SnakeElement>,
    pub speed: f32,
    pub width: f32,
    pub change_length: f32,
    pub bot_curvature: f32,
    pub bot_rethink: f32,
    pub death: Option<(f32, bool)>,
}

impl SnakeState {
    pub fn initial(bot: Option<usize>, head: Vec3, direction: Vec3) -> Self {
        let length = if bot.is_some() { BOT_LENGTH } else { 1.0 };
        let (tail, tail_direction) = super::planet::advance(head, direction, 0.0, -length);
        Self {
            life_id: 0,
            bot,
            elements: vec![SnakeElement {
                length,
                normal: tail,
                curvature: 0.0,
                direction: tail_direction,
            }],
            speed: if bot.is_some() { 1.25 } else { 1.5 },
            width: BOT_WIDTH,
            change_length: 0.0,
            bot_curvature: 0.0,
            bot_rethink: 0.0,
            death: None,
        }
    }

    fn from_snake(snake: &Snake, death: Option<(f32, bool)>) -> Self {
        Self {
            life_id: snake.life_id,
            bot: snake.bot,
            elements: snake.elements.clone(),
            speed: snake.speed,
            width: snake.width,
            change_length: snake.change_length,
            bot_curvature: snake.bot_curvature,
            bot_rethink: snake.bot_rethink,
            death,
        }
    }

    pub fn apply(&self, snake: &mut Snake) {
        snake.life_id = self.life_id;
        snake.elements.clone_from(&self.elements);
        snake.speed = self.speed;
        snake.width = self.width;
        snake.change_length = self.change_length;
        snake.bot_curvature = self.bot_curvature;
        snake.bot_rethink = self.bot_rethink;
    }
}

#[derive(Clone)]
struct PickupState {
    id: u64,
    visual: PickupVisual,
    transform: Transform,
    food: Option<Food>,
    pending: Option<PendingFood>,
    heart: Option<Heart>,
}

#[derive(Clone)]
struct Frame {
    score: u32,
    snakes: Vec<SnakeState>,
    pickups: Vec<PickupState>,
}

struct Playback {
    cursor: f32,
    last_index: Option<usize>,
}

#[derive(Resource, Default)]
pub(super) struct RewindHistory {
    frames: VecDeque<Frame>,
    ticks: usize,
    playback: Option<Playback>,
    pub claimed_hearts: HashSet<u64>,
    pub rewarded_kills: HashSet<u64>,
}

impl RewindHistory {
    pub fn begin(&mut self) -> bool {
        if self.frames.is_empty() || self.playback.is_some() {
            return false;
        }
        self.playback = Some(Playback {
            cursor: (self.frames.len() - 1) as f32,
            last_index: None,
        });
        true
    }
    pub fn rewinding(&self) -> bool {
        self.playback.is_some()
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

type SnakeQuery<'w, 's> = Query<
    'w,
    's,
    (Entity, Option<&'static Snake>, Option<&'static DyingSnake>),
    Or<(With<Snake>, With<DyingSnake>)>,
>;
type PickupQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static PickupId,
        &'static PickupVisual,
        &'static Transform,
        Option<&'static Food>,
        Option<&'static PendingFood>,
        Option<&'static Heart>,
    ),
>;

pub(super) fn record_history(
    mut history: ResMut<RewindHistory>,
    scoreboard: Res<Scoreboard>,
    snakes: SnakeQuery,
    pickups: PickupQuery,
) {
    if history.rewinding()
        || !snakes
            .iter()
            .any(|(_, snake, _)| snake.is_some_and(|s| s.bot.is_none()))
    {
        return;
    }
    history.ticks += 1;
    if !history.frames.is_empty() && history.ticks < SAMPLE_TICKS {
        return;
    }
    history.ticks = 0;
    let frame = Frame {
        score: scoreboard.score,
        snakes: snakes
            .iter()
            .filter_map(|(_, snake, dying)| {
                if let Some(s) = snake {
                    Some(SnakeState::from_snake(s, None))
                } else {
                    dying.map(|d| {
                        SnakeState::from_snake(&d.snake, Some((d.elapsed, d.spawned_drops)))
                    })
                }
            })
            .collect(),
        pickups: pickups
            .iter()
            .map(
                |(_, id, visual, transform, food, pending, heart)| PickupState {
                    id: id.0,
                    visual: *visual,
                    transform: *transform,
                    food: food.copied(),
                    pending: pending.copied(),
                    heart: heart.copied(),
                },
            )
            .collect(),
    };
    history.frames.push_back(frame);
    while history.frames.len() > FRAME_COUNT {
        history.frames.pop_front();
    }
}

pub(super) fn play_rewind(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut history: ResMut<RewindHistory>,
    mut scoreboard: ResMut<Scoreboard>,
    mut clock: ResMut<HeartClock>,
    mut next_state: ResMut<NextState<GameState>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    assets: Res<FoodAssets>,
    snakes: SnakeQuery,
    pickups: PickupQuery,
) {
    let Some(playback) = history.playback.as_mut() else {
        return;
    };
    // Playback is driven by real time while Bevy's virtual gameplay time
    // remains paused; no bots move, food spawns or collisions occur.
    if playback.last_index.is_some() {
        playback.cursor =
            (playback.cursor - time.delta_secs().min(0.1) * SAMPLE_RATE * PLAYBACK_SPEED).max(0.0);
    }
    let index = playback.cursor.floor() as usize;
    let finished = playback.cursor <= 0.0;
    if playback.last_index == Some(index) && !finished {
        return;
    }
    playback.last_index = Some(index);
    let frame = history.frames[index].clone();

    // Reconcile snakes by slot. Reuse existing visual meshes/eyes when
    // possible; resurrect a respawned or missing slot when necessary.
    for (entity, snake, dying) in &snakes {
        let current = snake
            .or_else(|| dying.map(|d| &d.snake))
            .expect("snake state");
        if let Some(snapshot) = frame.snakes.iter().find(|s| s.bot == current.bot) {
            let mut restored = current.clone();
            snapshot.apply(&mut restored);
            let mut entity = commands.entity(entity);
            if let Some((elapsed, spawned_drops)) = snapshot.death {
                entity.remove::<Snake>().insert(DyingSnake::with_progress(
                    restored,
                    elapsed,
                    spawned_drops,
                ));
            } else {
                entity.remove::<DyingSnake>().insert(restored);
            }
        } else {
            commands.entity(entity).despawn();
        }
    }
    for snapshot in &frame.snakes {
        let exists = snakes.iter().any(|(_, s, d)| {
            s.or_else(|| d.map(|d| &d.snake))
                .is_some_and(|s| s.bot == snapshot.bot)
        });
        if !exists {
            spawn_snake_snapshot(&mut commands, &mut meshes, &mut materials, snapshot);
        }
    }

    // Apples reappear or disappear as time runs backward. Consumed hearts
    // stay consumed, so a rewind never manufactures another chance.
    let allowed = |p: &PickupState| {
        p.visual.kind != PickupKind::Heart || !history.claimed_hearts.contains(&p.id)
    };
    for (entity, id, _, _, _, _, _) in &pickups {
        if !frame.pickups.iter().any(|p| p.id == id.0 && allowed(p)) {
            commands.entity(entity).despawn();
        }
    }
    for pickup in frame.pickups.iter().filter(|p| allowed(p)) {
        let current = pickups
            .iter()
            .find(|(_, id, _, _, _, _, _)| id.0 == pickup.id)
            .map(|p| p.0);
        let entity = current.unwrap_or_else(|| {
            let n = pickup.transform.translation.normalize();
            match pickup.visual.kind {
                PickupKind::Apple => spawn_apple(
                    &mut commands,
                    &assets,
                    n,
                    pickup.visual.radius,
                    pickup.visual.variant,
                    pickup.visual.angle,
                ),
                PickupKind::Heart => spawn_heart(
                    &mut commands,
                    &assets,
                    n,
                    pickup.visual.radius,
                    pickup.visual.angle,
                ),
            }
        });
        let mut entity = commands.entity(entity);
        entity
            .insert((PickupId(pickup.id), pickup.visual, pickup.transform))
            .remove::<(Food, PendingFood, Heart)>();
        if let Some(food) = pickup.food {
            entity.insert(food);
        }
        if let Some(pending) = pickup.pending {
            entity.insert(pending);
        }
        if let Some(heart) = pickup.heart {
            entity.insert(heart);
        }
    }

    // Only the points earned AFTER the restored moment are lost; the
    // spent heart is deliberately not restored.
    scoreboard.score = frame.score;

    if finished {
        history.frames.clear();
        history.frames.push_back(frame);
        history.ticks = 0;
        history.playback = None;
        clock.remaining = clock.remaining.max(12.0);
        next_state.set(GameState::InGame);
    }
}

// Render dying shells at their stored progress, without advancing the
// death animation or generating additional food during rewind.
pub(super) fn render_dying_snapshots(
    dying: Query<&DyingSnake>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut transforms: Query<&mut Transform, Without<Snake>>,
) {
    for death in &dying {
        let progress = (death.elapsed / super::death::DEATH_DURATION).clamp(0.0, 1.0);
        let radius = (death.snake.width * (1.0 - progress).powf(1.5)).max(0.001);
        update_snake_visual(&death.snake, radius, &mut meshes, &mut transforms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_has_five_seconds_at_twenty_hertz() {
        assert_eq!((FRAME_COUNT - 1) as f32 / SAMPLE_RATE, 5.0);
    }

    #[test]
    fn rewind_does_not_restore_claimed_heart_or_kill_reward() {
        let mut h = RewindHistory::default();
        assert!(h.claimed_hearts.insert(42));
        assert!(h.rewarded_kills.insert(91));
        let frame = Frame {
            score: 12,
            snakes: vec![],
            pickups: vec![],
        };
        h.frames.push_back(frame);
        assert!(h.begin());
        assert!(!h.begin());
        assert!(!h.claimed_hearts.insert(42));
        assert!(!h.rewarded_kills.insert(91));
        assert_eq!(h.frames[0].score, 12);
    }
    #[test]
    fn heart_protects_a_fatal_collision_and_rewind_restores_only_recent_score() {
        use super::super::{
            collision::check_collisions, food::setup_food_assets, planet::GLOBE_RADIUS,
        };
        use crate::snake::hud::PickupCollected;
        let mut app = App::new();
        app.init_resource::<Scoreboard>()
            .init_resource::<RewindHistory>()
            .init_resource::<HeartClock>()
            .init_resource::<NextState<GameState>>()
            .init_resource::<Time<Real>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_message::<PickupCollected>()
            .add_systems(Startup, setup_food_assets)
            .add_systems(Update, (check_collisions, play_rewind).chain());

        let mut old = SnakeState::initial(None, Vec3::Z, Vec3::X);
        old.life_id = 55;
        let mut fatal = old.clone();
        fatal.elements = vec![SnakeElement {
            normal: Vec3::Z,
            direction: Vec3::X,
            curvature: 0.0,
            length: std::f32::consts::TAU * GLOBE_RADIUS,
        }];
        let mut safe = Snake {
            life_id: 55,
            bot: None,
            elements: fatal.elements.clone(),
            speed: 1.5,
            width: 0.05,
            change_length: 0.0,
            bot_curvature: 0.0,
            bot_rethink: 0.0,
            body_mesh: Handle::default(),
            head_visual: Entity::PLACEHOLDER,
            tail_visual: Entity::PLACEHOLDER,
        };
        let player = app.world_mut().spawn(safe.clone()).id();
        old.apply(&mut safe);
        let apple = PickupState {
            id: 99,
            visual: PickupVisual {
                kind: PickupKind::Apple,
                radius: 0.09,
                variant: 0,
                angle: 0.0,
            },
            transform: Transform::from_translation(Vec3::Y * GLOBE_RADIUS),
            food: Some(Food {
                radius: 0.09,
                growth: 0.65,
            }),
            pending: None,
            heart: None,
        };
        let claimed = PickupState {
            id: 100,
            visual: PickupVisual {
                kind: PickupKind::Heart,
                radius: 0.13,
                variant: 0,
                angle: 0.0,
            },
            transform: Transform::from_translation(Vec3::X * GLOBE_RADIUS),
            food: None,
            pending: None,
            heart: Some(Heart { radius: 0.13 }),
        };
        {
            let mut h = app.world_mut().resource_mut::<RewindHistory>();
            h.claimed_hearts.insert(100);
            h.frames.push_back(Frame {
                score: 12,
                snakes: vec![old.clone()],
                pickups: vec![apple, claimed],
            });
            h.frames.push_back(Frame {
                score: 22,
                snakes: vec![old],
                pickups: vec![],
            });
        }
        {
            let mut score = app.world_mut().resource_mut::<Scoreboard>();
            score.score = 22;
            score.hearts = 1;
        }
        app.update();
        assert_eq!(app.world().resource::<Scoreboard>().hearts, 0);
        assert!(app.world().resource::<RewindHistory>().rewinding());
        assert!(app.world().get::<Snake>(player).is_some());
        // Advance the animation by enough real time to reach the oldest frame.
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_secs_f32(0.1));
        app.update();
        assert_eq!(app.world().resource::<Scoreboard>().score, 12);
        assert_eq!(app.world().resource::<Scoreboard>().hearts, 0);
        assert!(!app.world().resource::<RewindHistory>().rewinding());
        let world = app.world_mut();
        let mut apples = world.query::<(&PickupId, &Food)>();
        assert!(apples.iter(world).any(|(id, _)| id.0 == 99));
        let mut hearts = world.query::<&Heart>();
        assert_eq!(hearts.iter(world).count(), 0);
    }
}
