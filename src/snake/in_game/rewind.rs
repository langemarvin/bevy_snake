use std::collections::{HashMap, HashSet, VecDeque};

use bevy::{
    prelude::*,
    time::{Real, Virtual},
};

use crate::snake::{hud::PickupKind, GameState, Scoreboard};

use super::{
    death::DyingSnake,
    digestion::DigestingFruit,
    food::{
        spawn_fruit, spawn_heart, Food, FoodAssets, Heart, HeartClock, PendingFood, PickupId,
        PickupVisual,
    },
    planet::{OrbitClock, Terrain},
    render::update_snake_visual,
    spawn_snake_snapshot, Snake, SnakeElement, BOT_LENGTH, BOT_WIDTH,
};

// Keep three rewinds' worth of history at the actual physics rate.
const SAMPLE_RATE: f32 = 60.0;
const REWIND_TICKS: usize = 180; // 3 seconds.
const FRAME_COUNT: usize = 3 * REWIND_TICKS + 1;
pub(super) const PLAYBACK_SPEED: f32 = 5.0;
const SETTLE_SECONDS: f32 = 0.5;
// Keep full reverse speed initially, then ease to zero over the final portion.
const BRAKE_TAIL: f32 = 0.30;
const RESTART_SECONDS: f32 = 0.40;

fn playback_duration(ticks: usize) -> f32 {
    ticks as f32 / (SAMPLE_RATE * PLAYBACK_SPEED * (1.0 - BRAKE_TAIL * 0.5))
}

fn rewind_progress(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let cutoff = 1.0 - BRAKE_TAIL;
    let area = 1.0 - BRAKE_TAIL * 0.5;
    if t <= cutoff {
        t / area
    } else {
        let u = (t - cutoff) / BRAKE_TAIL;
        (cutoff + BRAKE_TAIL * (u - 0.5 * u * u)) / area
    }
}

#[derive(Resource, Default)]
pub(super) struct RecoveryRamp {
    elapsed: Option<f32>,
}
impl RecoveryRamp {
    pub fn reset(&mut self) {
        self.elapsed = None;
    }
    pub fn start(&mut self) {
        self.elapsed = Some(0.0);
    }
    pub fn speed(&self) -> f32 {
        self.elapsed.map_or(1.0, |elapsed| {
            let t = (elapsed / RESTART_SECONDS).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        })
    }
    fn advance(&mut self, dt: f32) {
        if let Some(elapsed) = self.elapsed.as_mut() {
            *elapsed += dt;
            if *elapsed >= RESTART_SECONDS {
                self.reset();
            }
        }
    }
}

pub(super) fn ease_back_into_game(
    real: Res<Time<Real>>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut recovery: ResMut<RecoveryRamp>,
) {
    if recovery.elapsed.is_some() {
        recovery.advance(real.delta_secs());
        virtual_time.set_relative_speed(recovery.speed());
    }
}

#[derive(Clone, Debug)]
pub(super) struct SnakeState {
    pub life_id: u64,
    pub bot: Option<usize>,
    pub elements: Vec<SnakeElement>,
    pub speed: f32,
    pub width: f32,
    pub change_length: f32,
    pub digesting: Vec<DigestingFruit>,
    pub boost: f32,
    pub bot_curvature: f32,
    pub bot_rethink: f32,
    pub bot_boost_remaining: f32,
    pub bot_boost_cooldown: f32,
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
            digesting: Vec::new(),
            boost: 0.0,
            bot_curvature: 0.0,
            bot_rethink: 0.0,
            bot_boost_remaining: 0.0,
            bot_boost_cooldown: bot.map_or(0.0, |slot| 0.5 + (slot % 3) as f32 * 0.25),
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
            digesting: snake.digesting.clone(),
            boost: snake.boost,
            bot_curvature: snake.bot_curvature,
            bot_rethink: snake.bot_rethink,
            bot_boost_remaining: snake.bot_boost_remaining,
            bot_boost_cooldown: snake.bot_boost_cooldown,
            death,
        }
    }

    pub fn apply(&self, snake: &mut Snake) {
        snake.life_id = self.life_id;
        snake.elements.clone_from(&self.elements);
        snake.speed = self.speed;
        snake.width = self.width;
        snake.change_length = self.change_length;
        snake.digesting.clone_from(&self.digesting);
        snake.boost = self.boost;
        snake.bot_curvature = self.bot_curvature;
        snake.bot_rethink = self.bot_rethink;
        snake.bot_boost_remaining = self.bot_boost_remaining;
        snake.bot_boost_cooldown = self.bot_boost_cooldown;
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
    orbit_elapsed: f32,
    heart_remaining: f32,
    snakes: Vec<SnakeState>,
    pickups: Vec<PickupState>,
}

struct Playback {
    start: usize,
    elapsed: f32,
    duration: f32,
    last_index: Option<usize>,
    target: usize,
    settle_remaining: Option<f32>,
}

#[derive(Resource, Default)]
pub(super) struct RewindHistory {
    frames: VecDeque<Frame>,
    playback: Option<Playback>,
    pub claimed_hearts: HashSet<u64>,
    pub rewarded_kills: HashSet<u64>,
}

impl RewindHistory {
    pub fn begin(&mut self) -> bool {
        if self.frames.is_empty() || self.playback.is_some() {
            return false;
        }
        let start = self.frames.len() - 1;
        let target = start.saturating_sub(REWIND_TICKS);
        self.playback = Some(Playback {
            start,
            elapsed: 0.0,
            duration: playback_duration(start - target),
            last_index: None,
            target,
            settle_remaining: None,
        });
        true
    }
    pub fn rewinding(&self) -> bool {
        self.playback.is_some()
    }
    pub fn settling(&self) -> bool {
        self.playback
            .as_ref()
            .is_some_and(|p| p.settle_remaining.is_some())
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

pub(super) fn simulation_running(history: Res<RewindHistory>) -> bool {
    !history.rewinding()
}

type SnakeQuery<'w, 's> = Query<
    'w,
    's,
    (Entity, Option<&'static Snake>, Option<&'static DyingSnake>),
    Or<(With<Snake>, With<DyingSnake>)>,
>;
type MutableSnakeQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        Option<&'static mut Snake>,
        Option<&'static mut DyingSnake>,
    ),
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
    orbit: Res<OrbitClock>,
    clock: Res<HeartClock>,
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
    let frame = Frame {
        score: scoreboard.score,
        orbit_elapsed: orbit.elapsed,
        heart_remaining: clock.remaining,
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
    mut recovery: ResMut<RecoveryRamp>,
    mut scoreboard: ResMut<Scoreboard>,
    mut orbit: ResMut<OrbitClock>,
    mut clock: ResMut<HeartClock>,
    mut next_state: ResMut<NextState<GameState>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    assets: Res<FoodAssets>,
    terrain: Res<Terrain>,
    mut snakes: MutableSnakeQuery,
    pickups: PickupQuery,
) {
    let Some(playback) = history.playback.as_mut() else {
        return;
    };
    // The safe frame has already been applied. Do not advance any simulation
    // or re-apply history during the half-second orientation pause.
    if let Some(remaining) = playback.settle_remaining.as_mut() {
        *remaining -= time.delta_secs();
        if *remaining <= 0.00001 {
            history.playback = None;
            recovery.start();
            next_state.set(GameState::InGame);
        }
        return;
    }
    let target = playback.target;
    // Playback is driven by real time while Bevy's virtual gameplay time
    // remains paused; no bots move, food spawns or collisions occur.
    if playback.last_index.is_some() {
        playback.elapsed += time.delta_secs().min(0.25);
    }
    let finished = playback.elapsed >= playback.duration;
    let progress = if finished || playback.duration == 0.0 {
        1.0
    } else {
        rewind_progress(playback.elapsed / playback.duration)
    };
    let cursor = playback.start as f32 - (playback.start - target) as f32 * progress;
    let index = (cursor.round() as usize).clamp(target, playback.start);
    if playback.last_index == Some(index) && !finished {
        return;
    }
    playback.last_index = Some(index);
    let frame = &history.frames[index];

    // Update existing paths in place. Change components only when a snake
    // transitions between living and dying, or when a slot is resurrected.
    let mut existing = HashSet::new();
    for (entity, snake, dying) in &mut snakes {
        let role = snake
            .as_deref()
            .or_else(|| dying.as_deref().map(|d| &d.snake))
            .expect("snake state")
            .bot;
        existing.insert(role);
        let Some(snapshot) = frame.snakes.iter().find(|s| s.bot == role) else {
            commands.entity(entity).despawn();
            continue;
        };
        match (snake, dying, snapshot.death) {
            (Some(mut active), _, None) => snapshot.apply(&mut active),
            (_, Some(mut d), Some((elapsed, spawned_drops))) => {
                snapshot.apply(&mut d.snake);
                d.elapsed = elapsed;
                d.spawned_drops = spawned_drops;
            }
            (Some(active), _, Some((elapsed, spawned_drops))) => {
                let mut restored = (*active).clone();
                snapshot.apply(&mut restored);
                commands
                    .entity(entity)
                    .remove::<Snake>()
                    .insert(DyingSnake::with_progress(restored, elapsed, spawned_drops));
            }
            (_, Some(d), None) => {
                let mut restored = d.snake.clone();
                snapshot.apply(&mut restored);
                commands
                    .entity(entity)
                    .remove::<DyingSnake>()
                    .insert(restored);
            }
            _ => {}
        }
    }
    for snapshot in &frame.snakes {
        if !existing.contains(&snapshot.bot) {
            spawn_snake_snapshot(&mut commands, &mut meshes, &mut materials, snapshot);
        }
    }

    // Most pickups are unchanged across adjacent frames. Reconcile by ID
    // and update transforms/components only if their values changed.
    let allowed = |p: &PickupState| {
        p.visual.kind != PickupKind::Heart || !history.claimed_hearts.contains(&p.id)
    };
    let desired: HashMap<u64, &PickupState> = frame
        .pickups
        .iter()
        .filter(|p| allowed(p))
        .map(|p| (p.id, p))
        .collect();
    let current: HashMap<u64, _> = pickups
        .iter()
        .map(|(e, id, visual, t, food, pending, heart)| {
            (id.0, (e, visual, t, food, pending, heart))
        })
        .collect();

    for (&id, &(entity, _, _, _, _, _)) in &current {
        if !desired.contains_key(&id) {
            commands.entity(entity).despawn();
        }
    }
    for (&id, pickup) in &desired {
        if let Some(&(entity, visual, transform, food, pending, heart)) = current.get(&id) {
            let mut entity = commands.entity(entity);
            if *visual != pickup.visual {
                entity.insert(pickup.visual);
            }
            if *transform != pickup.transform {
                entity.insert(pickup.transform);
            }
            if food.copied() != pickup.food {
                if let Some(food) = pickup.food {
                    entity.insert(food);
                } else {
                    entity.remove::<Food>();
                }
            }
            if pending.copied() != pickup.pending {
                if let Some(pending) = pickup.pending {
                    entity.insert(pending);
                } else {
                    entity.remove::<PendingFood>();
                }
            }
            if heart.copied() != pickup.heart {
                if let Some(heart) = pickup.heart {
                    entity.insert(heart);
                } else {
                    entity.remove::<Heart>();
                }
            }
        } else {
            let n = pickup.transform.translation.normalize();
            let entity = match pickup.visual.kind {
                PickupKind::Apple => spawn_fruit(
                    &mut commands,
                    &assets,
                    &terrain,
                    n,
                    pickup.visual.radius,
                    pickup.visual.variant,
                    pickup.visual.angle,
                ),
                PickupKind::Heart => spawn_heart(
                    &mut commands,
                    &assets,
                    &terrain,
                    n,
                    pickup.visual.radius,
                    pickup.visual.angle,
                ),
            };
            let mut entity = commands.entity(entity);
            entity.insert((PickupId(pickup.id), pickup.visual, pickup.transform));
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
    }

    // Only the points earned AFTER the restored moment are lost; the
    // spent heart is deliberately not restored.
    scoreboard.score = frame.score;
    orbit.elapsed = frame.orbit_elapsed;
    clock.remaining = frame.heart_remaining;

    if finished {
        // Retain the restored snapshot as the beginning of the new timeline.
        // Never preserve pickups that were deliberately consumed forever.
        let mut frame = frame.clone();
        let before = frame.pickups.len();
        frame.pickups.retain(|p| allowed(p));
        if frame.pickups.len() != before {
            clock.remaining = clock.remaining.max(12.0);
        }
        frame.heart_remaining = clock.remaining;
        history.frames.truncate(target + 1);
        *history.frames.back_mut().expect("rewind target retained") = frame;
        history
            .playback
            .as_mut()
            .expect("playback active")
            .settle_remaining = Some(SETTLE_SECONDS);
    }
}

pub(super) fn update_rewind_label(
    history: Res<RewindHistory>,
    labels: Query<&Children, With<crate::snake::hud::RewindLabel>>,
    mut texts: Query<&mut Text>,
) {
    if !history.settling() {
        return;
    }
    for children in &labels {
        for child in children.iter() {
            if let Ok(mut text) = texts.get_mut(child) {
                if text.0 != "READY" {
                    text.0 = "READY".into();
                }
            }
        }
    }
}

// Render dying shells at their stored progress, without advancing the
// death animation or generating additional food during rewind.
pub(super) fn render_dying_snapshots(
    dying: Query<&DyingSnake>,
    terrain: Res<Terrain>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut transforms: Query<&mut Transform, Without<Snake>>,
) {
    for death in &dying {
        let progress = (death.elapsed / super::death::DEATH_DURATION).clamp(0.0, 1.0);
        let radius = (death.snake.width * (1.0 - progress).powf(1.5)).max(0.001);
        update_snake_visual(&death.snake, radius, &terrain, &mut meshes, &mut transforms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rewind_brakes_to_zero_and_recovery_eases_to_full_speed() {
        assert_eq!(rewind_progress(0.0), 0.0);
        assert!((rewind_progress(1.0) - 1.0).abs() < 0.00001);
        let early = rewind_progress(0.2) - rewind_progress(0.1);
        let late = rewind_progress(1.0) - rewind_progress(0.9);
        assert!(late < early * 0.20);
        let mut ramp = RecoveryRamp::default();
        ramp.start();
        assert_eq!(ramp.speed(), 0.0);
        ramp.advance(0.1);
        assert!(ramp.speed() > 0.0 && ramp.speed() < 0.25);
        ramp.advance(0.1);
        assert!((ramp.speed() - 0.5).abs() < 0.00001);
        ramp.advance(0.2);
        assert_eq!(ramp.speed(), 1.0);
    }

    #[test]
    fn history_has_three_seconds_at_sixty_hertz() {
        assert_eq!(REWIND_TICKS as f32 / SAMPLE_RATE, 3.0);
        assert_eq!(3.0 / PLAYBACK_SPEED, 0.6);
        assert!((playback_duration(REWIND_TICKS) - 0.706).abs() < 0.002);
    }

    #[test]
    fn second_rewind_preserves_earlier_history_and_discards_the_future() {
        use super::super::food::setup_food_assets;
        let mut app = App::new();
        app.init_resource::<Scoreboard>()
            .init_resource::<RewindHistory>()
            .init_resource::<RecoveryRamp>()
            .init_resource::<HeartClock>()
            .init_resource::<OrbitClock>()
            .init_resource::<Terrain>()
            .init_resource::<NextState<GameState>>()
            .init_resource::<Time<Real>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_systems(Startup, setup_food_assets)
            .add_systems(Update, play_rewind);
        {
            let mut h = app.world_mut().resource_mut::<RewindHistory>();
            for tick in 0..FRAME_COUNT {
                let score = tick as u32;
                h.frames.push_back(Frame {
                    score,
                    orbit_elapsed: tick as f32 / SAMPLE_RATE,
                    heart_remaining: 18.0,
                    snakes: vec![],
                    pickups: vec![],
                });
            }
        }
        let rewind = |app: &mut App| {
            assert!(app.world_mut().resource_mut::<RewindHistory>().begin());
            // Rendering can have very uneven frame times. Advance real time,
            // not the paused virtual game clock.
            app.update();
            for dt in [0.09, 0.21, 0.12, 0.19, 0.10] {
                app.world_mut()
                    .resource_mut::<Time<Real>>()
                    .advance_by(std::time::Duration::from_secs_f32(dt));
                app.update();
            }
            assert!(app.world().resource::<RewindHistory>().settling());
            let frozen_score = app.world().resource::<Scoreboard>().score;
            let frozen_time = app.world().resource::<OrbitClock>().elapsed;
            for dt in [0.12, 0.18, 0.19] {
                app.world_mut()
                    .resource_mut::<Time<Real>>()
                    .advance_by(std::time::Duration::from_secs_f32(dt));
                app.update();
                assert!(app.world().resource::<RewindHistory>().settling());
                assert_eq!(app.world().resource::<Scoreboard>().score, frozen_score);
                assert_eq!(app.world().resource::<OrbitClock>().elapsed, frozen_time);
            }
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(std::time::Duration::from_secs_f32(0.011));
            app.update();
            assert!(!app.world().resource::<RewindHistory>().rewinding());
        };
        rewind(&mut app);
        let first = FRAME_COUNT - 1 - REWIND_TICKS;
        assert_eq!(app.world().resource::<Scoreboard>().score, first as u32);
        assert_eq!(
            app.world().resource::<RewindHistory>().frames.len(),
            first + 1
        );
        assert_eq!(app.world().resource::<OrbitClock>().elapsed, 6.0);
        rewind(&mut app);
        let second = first - REWIND_TICKS;
        assert_eq!(app.world().resource::<Scoreboard>().score, second as u32);
        assert_eq!(
            app.world().resource::<RewindHistory>().frames.len(),
            second + 1
        );
        assert_eq!(app.world().resource::<OrbitClock>().elapsed, 3.0);
    }

    #[test]
    fn rewind_does_not_restore_claimed_heart_or_kill_reward() {
        let mut h = RewindHistory::default();
        assert!(h.claimed_hearts.insert(42));
        assert!(h.rewarded_kills.insert(91));
        let frame = Frame {
            score: 12,
            orbit_elapsed: 20.0,
            heart_remaining: 18.0,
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
        #[derive(Resource, Default)]
        struct PostCollisionTicks(u32);
        fn count_tick(mut ticks: ResMut<PostCollisionTicks>) {
            ticks.0 += 1;
        }
        app.init_resource::<Scoreboard>()
            .init_resource::<RewindHistory>()
            .init_resource::<RecoveryRamp>()
            .init_resource::<HeartClock>()
            .init_resource::<OrbitClock>()
            .init_resource::<Terrain>()
            .init_resource::<NextState<GameState>>()
            .init_resource::<Time<Real>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<PostCollisionTicks>()
            .add_message::<PickupCollected>()
            .add_systems(Startup, setup_food_assets)
            .add_systems(
                Update,
                (
                    check_collisions.run_if(simulation_running),
                    count_tick.run_if(simulation_running),
                    play_rewind,
                )
                    .chain(),
            );

        let mut old = SnakeState::initial(None, Vec3::Z, Vec3::X);
        old.life_id = 55;
        old.boost = 0.62;
        old.digesting.push(DigestingFruit {
            distance_from_head: 0.31,
            radius: 0.09,
            growth: 0.65,
        });
        let mut late_bot = SnakeState::initial(Some(3), Vec3::NEG_Z, Vec3::X);
        late_bot.life_id = 12345;
        late_bot.boost = 0.7;
        late_bot.bot_boost_remaining = 0.25;
        late_bot.bot_boost_cooldown = 1.5;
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
            digesting: Vec::new(),
            boost: 0.0,
            bot_curvature: 0.0,
            bot_rethink: 0.0,
            bot_boost_remaining: 0.0,
            bot_boost_cooldown: 0.0,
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
        let pending_apple = PickupState {
            id: 101,
            visual: apple.visual,
            transform: Transform::from_translation(Vec3::NEG_Y * GLOBE_RADIUS),
            food: None,
            pending: Some(PendingFood {
                food: apple.food.unwrap(),
                elapsed: 0.12,
                delay: 0.05,
                angle: 0.3,
            }),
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
                orbit_elapsed: 20.0,
                heart_remaining: 18.0,
                snakes: vec![old.clone()],
                pickups: vec![apple, pending_apple, claimed],
            });
            h.frames.push_back(Frame {
                score: 22,
                orbit_elapsed: 25.0,
                heart_remaining: 18.0,
                snakes: vec![old, late_bot],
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
        assert_eq!(app.world().resource::<PostCollisionTicks>().0, 0);
        assert!(app.world().get::<Snake>(player).is_some());
        {
            let world = app.world_mut();
            let mut snakes = world.query::<&Snake>();
            let bot = snakes
                .iter(world)
                .find(|s| s.bot == Some(3))
                .expect("restored bot");
            assert_eq!(bot.boost, 0.7);
            assert_eq!(bot.bot_boost_remaining, 0.25);
            assert_eq!(bot.bot_boost_cooldown, 1.5);
        }
        // Advance the animation by enough real time to reach the oldest frame.
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_secs_f32(0.1));
        app.update();
        assert_eq!(app.world().resource::<Scoreboard>().score, 12);
        assert_eq!(app.world().resource::<OrbitClock>().elapsed, 20.0);
        let restored = app.world().get::<Snake>(player).unwrap();
        assert_eq!(restored.digesting.len(), 1);
        assert_eq!(restored.digesting[0].distance_from_head, 0.31);
        assert_eq!(restored.boost, 0.62);
        assert_eq!(app.world().resource::<Scoreboard>().hearts, 0);
        assert_eq!(app.world().resource::<HeartClock>().remaining, 18.0);
        assert!(app.world().resource::<RewindHistory>().settling());
        let world = app.world_mut();
        let mut snakes = world.query::<&Snake>();
        assert!(!snakes.iter(world).any(|s| s.bot == Some(3)));
        let mut apples = world.query::<(&PickupId, &Food)>();
        assert!(apples.iter(world).any(|(id, _)| id.0 == 99));
        let mut pending = world.query::<(&PickupId, &PendingFood, Option<&Food>)>();
        let drop = pending
            .iter(world)
            .find(|(id, _, _)| id.0 == 101)
            .expect("pending apple restored");
        assert_eq!(drop.1.elapsed, 0.12);
        assert!(drop.2.is_none());
        let mut hearts = world.query::<&Heart>();
        assert_eq!(hearts.iter(world).count(), 0);
    }
}
