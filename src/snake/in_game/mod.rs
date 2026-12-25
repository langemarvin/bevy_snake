mod ai;
mod boost;
mod collision;
mod death;
mod digestion;
mod food;
mod movement;
pub(super) mod planet;
mod render;
mod rewind;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    mesh::PrimitiveTopology,
    prelude::*,
    time::{Fixed, Virtual},
};
use collision::check_collisions;
use death::{animate_deaths, DyingSnake};
use food::{
    animate_pending_food, setup_food_assets, spawn_food, spawn_rare_heart, Food, Heart, HeartClock,
    PendingFood,
};
use movement::move_snakes;
use render::update_meshes;
use rewind::{RewindHistory, SnakeState};

use self::collision::Body;
use planet::{advance, distance, random_normal, tangent};
use rand::Rng;

use super::{GameState, Scoreboard};

#[derive(Debug, Default)]
pub struct InGamePlugin;

impl Plugin for InGamePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RewindHistory>()
            .init_resource::<rewind::RecoveryRamp>()
            .init_resource::<HeartClock>()
            .init_resource::<planet::OrbitClock>()
            .init_resource::<planet::Terrain>()
            .init_resource::<render::CameraRig>();
        app.add_systems(
            OnEnter(GameState::InGame),
            (try_setup, unpause_time).chain(),
        );
        app.add_systems(OnExit(GameState::InGame), pause_time);
        app.add_systems(Startup, (render::spawn_planet, setup_food_assets));
        app.add_systems(
            FixedUpdate,
            (
                planet::advance_orbits,
                move_snakes,
                check_collisions,
                // Conditions on the individual systems are checked AFTER collision
                // detection, not just once at the beginning of the fixed tick.
                animate_deaths.run_if(rewind::simulation_running),
                animate_pending_food.run_if(rewind::simulation_running),
                spawn_bots.run_if(rewind::simulation_running),
                spawn_food.run_if(rewind::simulation_running),
                spawn_rare_heart.run_if(rewind::simulation_running),
                rewind::record_history.run_if(rewind::simulation_running),
            )
                .chain()
                .run_if(in_state(GameState::InGame))
                .run_if(|history: Res<RewindHistory>| !history.rewinding()),
        );
        app.add_systems(
            Update,
            (
                rewind::ease_back_into_game,
                update_meshes,
                rewind::render_dying_snapshots,
                render::update_celestial,
                boost::update_boost_fx,
                render::follow_player,
            )
                .chain()
                .run_if(in_state(GameState::InGame))
                .run_if(rewind::simulation_running),
        );
        app.add_systems(
            Update,
            (
                rewind::play_rewind,
                rewind::update_rewind_label,
                update_meshes,
                rewind::render_dying_snapshots,
                render::update_celestial,
                boost::update_boost_fx,
                render::follow_player,
            )
                .chain()
                .run_if(in_state(GameState::Rewinding)),
        );
        app.insert_resource(Time::<Fixed>::from_hz(60.0));
    }
}

#[derive(Debug, Clone, Component)]
#[require(Transform)]
pub struct Snake {
    pub(self) life_id: u64,
    pub(self) elements: Vec<SnakeElement>,
    /// None identifies the player; a slot identifies a computer-controlled snake.
    pub(self) bot: Option<usize>,
    pub(self) bot_curvature: f32,
    pub(self) bot_rethink: f32,
    pub(self) bot_boost_remaining: f32,
    pub(self) bot_boost_cooldown: f32,
    pub(self) body_mesh: Handle<Mesh>,
    pub(self) head_visual: Entity,
    pub(self) tail_visual: Entity,
    pub(self) speed: f32,
    pub(self) width: f32,
    pub(self) change_length: f32,
    pub(self) digesting: Vec<digestion::DigestingFruit>,
    pub(self) boost: f32,
}

#[derive(Debug, Clone)]
struct SnakeElement {
    pub length: f32,
    pub normal: Vec3,
    pub curvature: f32,
    pub direction: Vec3,
}

impl SnakeElement {
    #[inline]
    fn pos(&self, pos: f32) -> (Vec3, Vec3) {
        advance(self.normal, self.direction, self.curvature, pos)
    }
}

fn pause_time(mut time: ResMut<Time<Virtual>>) {
    time.pause();
}

fn unpause_time(mut time: ResMut<Time<Virtual>>, recovery: Res<rewind::RecoveryRamp>) {
    time.set_relative_speed(recovery.speed());
    time.unpause();
}

fn try_setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut scoreboard: ResMut<Scoreboard>,
    mut history: ResMut<RewindHistory>,
    mut recovery: ResMut<rewind::RecoveryRamp>,
    mut heart_clock: ResMut<HeartClock>,
    mut orbit: ResMut<planet::OrbitClock>,
    mut terrain: ResMut<planet::Terrain>,
    mut camera_rig: ResMut<render::CameraRig>,
    terrain_meshes: Query<(&render::TerrainMesh, &Mesh3d)>,
    entity_query: Query<(), Or<(With<Snake>, With<DyingSnake>)>>,
) {
    if entity_query.iter().next().is_some() {
        return;
    }
    // Reset scoreboard
    scoreboard.score = 0;
    scoreboard.hearts = 0;
    history.reset();
    recovery.reset();
    *heart_clock = HeartClock::default();
    *orbit = planet::OrbitClock::default();
    *terrain = planet::Terrain::from_seed(rand::thread_rng().gen());
    *camera_rig = render::CameraRig::default();
    render::regenerate_terrain(&terrain, &mut meshes, &terrain_meshes);

    spawn_snake(
        &mut commands,
        &mut meshes,
        &mut materials,
        None,
        Vec3::Z,
        Vec3::X,
    );
}

// Game objects remain readable on the dark side without illuminating
// the planet: this is material emission, not a second light source.
fn object_glow(color: Color) -> LinearRgba {
    let c = color.to_linear();
    LinearRgba::new(c.red * 0.035, c.green * 0.035, c.blue * 0.035, 1.0)
}

const INITIAL_BOT_COUNT: usize = 3;
const MAX_BOT_COUNT: usize = 10;
const BOT_ADDITION_INTERVAL: f32 = 30.0;

fn bot_target(elapsed: f32) -> usize {
    INITIAL_BOT_COUNT
        + ((elapsed / BOT_ADDITION_INTERVAL) as usize).min(MAX_BOT_COUNT - INITIAL_BOT_COUNT)
}
const BOT_LENGTH: f32 = 0.75;
const BOT_WIDTH: f32 = 0.05;

fn spawn_bots(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    snakes: Query<(Entity, &Snake)>,
    orbit: Res<planet::OrbitClock>,
    food: Query<&Transform, Or<(With<Food>, With<PendingFood>, With<Heart>)>>,
    dying: Query<&DyingSnake>,
) {
    // At most one spawn per simulation update: deferred spawns cannot overlap.
    let Some(slot) = (0..bot_target(orbit.elapsed)).find(|slot| {
        !snakes.iter().any(|(_, s)| s.bot == Some(*slot))
            && !dying.iter().any(|d| d.snake.bot == Some(*slot))
    }) else {
        return;
    };
    let bodies: Vec<_> = snakes.iter().map(|(e, s)| Body::new(e, s)).collect();
    let mut rng = rand::thread_rng();
    for _ in 0..64 {
        let head = random_normal(&mut rng);
        let angle = rng.gen_range(0.0..std::f32::consts::TAU);
        let direction = Quat::from_axis_angle(head, angle) * tangent(head);
        // Check the entire new body and a short runway ahead before respawning.
        // Also exclude the projected path of *each* live head. Even if the
        // new head itself is safe, its tail must not cross an approaching snake.
        let safe = (-5..=6).all(|step| {
            let (at, _) = advance(head, direction, 0.0, step as f32 * 0.15);
            bodies
                .iter()
                .all(|body| !body.hits(at, 0.28, false) && !body.spawn_danger(at, BOT_WIDTH))
                && food
                    .iter()
                    .all(|f| distance(f.translation.normalize(), at) > 0.20)
        });
        if safe {
            spawn_snake(
                &mut commands,
                &mut meshes,
                &mut materials,
                Some(slot),
                head,
                direction,
            );
            return;
        }
    }
    // A crowded planet may have no safe position; retry on the next tick.
}

fn spawn_snake(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    bot: Option<usize>,
    head: Vec3,
    direction: Vec3,
) {
    let state = SnakeState::initial(bot, head, direction);
    spawn_snake_snapshot(commands, meshes, materials, &state);
}

fn spawn_snake_snapshot(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    state: &SnakeState,
) {
    let bot = state.bot;
    let (body_color, head_color) = match bot {
        None => (Color::srgb(0.07, 0.79, 0.63), Color::srgb(0.42, 1.0, 0.73)),
        Some(0) => (Color::srgb(0.13, 0.40, 0.92), Color::srgb(0.30, 0.68, 1.0)),
        Some(1) => (Color::srgb(0.77, 0.25, 0.82), Color::srgb(0.98, 0.52, 1.0)),
        Some(slot) => {
            let hue = (slot as f32 * 137.508 + 25.0).rem_euclid(360.0);
            (Color::hsl(hue, 0.78, 0.45), Color::hsl(hue, 0.90, 0.70))
        }
    };
    let snake_mesh = meshes.add(Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::all(),
    ));
    let snake_material = materials.add(StandardMaterial {
        base_color: body_color,
        emissive: object_glow(body_color),
        perceptual_roughness: 0.36,
        ..default()
    });
    let head_material = materials.add(StandardMaterial {
        base_color: head_color,
        emissive: object_glow(head_color),
        perceptual_roughness: 0.36,
        ..default()
    });
    let eye_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.97, 0.97, 0.87),
        ..default()
    });
    let pupil_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.025, 0.053, 0.048),
        ..default()
    });
    let sphere = meshes.add(Sphere::new(1.0));
    let head_visual = commands
        .spawn((
            Mesh3d(sphere.clone()),
            MeshMaterial3d(head_material),
            Transform::from_scale(Vec3::splat(0.05)),
        ))
        .with_children(|head| {
            for side in [-1.0, 1.0] {
                head.spawn((
                    Mesh3d(sphere.clone()),
                    MeshMaterial3d(eye_material.clone()),
                    Transform::from_xyz(0.35, side * 0.53, 0.71).with_scale(Vec3::splat(0.29)),
                ));
                head.spawn((
                    Mesh3d(sphere.clone()),
                    MeshMaterial3d(pupil_material.clone()),
                    Transform::from_xyz(0.43, side * 0.53, 0.93).with_scale(Vec3::splat(0.14)),
                ));
            }
        })
        .id();
    let tail_visual = commands
        .spawn((
            Mesh3d(sphere),
            MeshMaterial3d(snake_material.clone()),
            Transform::from_scale(Vec3::splat(0.05)),
        ))
        .id();
    let mut entity = commands.spawn((
        Mesh3d(snake_mesh.clone()),
        MeshMaterial3d(snake_material),
        NoFrustumCulling,
        Transform::default(),
    ));
    let snake = Snake {
        life_id: if state.life_id == 0 {
            entity.id().to_bits()
        } else {
            state.life_id
        },
        elements: state.elements.clone(),
        bot,
        bot_curvature: state.bot_curvature,
        bot_rethink: state.bot_rethink,
        bot_boost_remaining: state.bot_boost_remaining,
        bot_boost_cooldown: state.bot_boost_cooldown,
        body_mesh: snake_mesh,
        head_visual,
        tail_visual,
        speed: state.speed,
        width: state.width,
        change_length: state.change_length,
        digesting: state.digesting.clone(),
        boost: state.boost,
    };
    if let Some((elapsed, spawned_drops)) = state.death {
        entity.insert(DyingSnake::with_progress(snake, elapsed, spawned_drops));
    } else {
        entity.insert(snake);
    }
    entity.add_children(&[head_visual, tail_visual]);
    let owner = entity.id();
    boost::spawn_speed_trail(
        commands,
        meshes,
        materials,
        owner,
        body_color,
        bot.is_none(),
    );
}

pub fn teardown(
    mut commands: Commands,
    entity_query: Query<
        Entity,
        Or<(
            With<Snake>,
            With<Food>,
            With<DyingSnake>,
            With<PendingFood>,
            With<Heart>,
        )>,
    >,
) {
    for entity in entity_query.iter() {
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn difficulty_increases_with_rewindable_time_and_caps_at_ten() {
        assert_eq!(bot_target(0.0), 3);
        assert_eq!(bot_target(29.99), 3);
        assert_eq!(bot_target(30.0), 4);
        assert_eq!(bot_target(120.0), 7);
        assert_eq!(bot_target(210.0), 10);
        assert_eq!(bot_target(900.0), 10);
        assert_eq!(bot_target(26.0), 3);
    }

    #[test]
    fn actual_game_schedule_survives_collision_rewind_and_resumes_once() {
        use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy, window::PrimaryWindow};
        use std::time::Duration;
        // Real game schedule and ECS components, without opening a native window.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, InGamePlugin))
            .init_state::<GameState>()
            .init_resource::<Scoreboard>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Touches>()
            .add_message::<crate::snake::hud::PickupCollected>()
            .add_systems(Startup, crate::snake::setup)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::InGame);
        for _ in 0..6 {
            app.update();
        }
        let round_seed = app.world().resource::<planet::Terrain>().seed;
        let player = {
            let world = app.world_mut();
            let mut query = world.query::<(Entity, &Snake)>();
            query
                .iter(world)
                .find(|(_, s)| s.bot.is_none())
                .expect("player spawn")
                .0
        };
        // Every AI has the same native trail renderer, tinted in its own color.
        {
            use bevy::ecs::system::RunSystemOnce;
            let world = app.world_mut();
            let mut query = world.query::<(Entity, &Snake)>();
            let bot = query.iter(world).find(|(_, s)| s.bot.is_some()).unwrap().0;
            world.get_mut::<Snake>(bot).unwrap().boost = 0.8;
            world.run_system_once(boost::update_boost_fx).unwrap();
            let mut trails = world.query::<(&boost::BoostTrail, &Visibility, &Mesh3d)>();
            let (_, visible, mesh) = trails.iter(world).find(|(t, _, _)| t.owner == bot).unwrap();
            assert_eq!(*visible, Visibility::Visible);
            assert!(
                world
                    .resource::<Assets<Mesh>>()
                    .get(&mesh.0)
                    .unwrap()
                    .count_vertices()
                    > 3
            );
            world.get_mut::<Snake>(bot).unwrap().boost = 0.0;
        }
        // W triggers the effect through the actual fixed movement schedule,
        // and releasing it fades the glow and ribbons without changing physics.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        for _ in 0..4 {
            app.update();
        }
        let boosted = app.world().get::<Snake>(player).unwrap().boost;
        assert!(boosted > 0.4);
        {
            let world = app.world_mut();
            let mut trails = world.query::<(&boost::BoostTrail, &Visibility, &Mesh3d)>();
            let (_, visibility, mesh) = trails
                .iter(world)
                .find(|(t, _, _)| t.owner == player)
                .unwrap();
            assert_eq!(*visibility, Visibility::Visible);
            let assets = world.resource::<Assets<Mesh>>();
            assert!(assets.get(&mesh.0).unwrap().count_vertices() > 3);
        }
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyW);
        app.update();
        assert!(app.world().get::<Snake>(player).unwrap().boost < boosted);
        let before = app.world().resource::<planet::OrbitClock>().elapsed;
        app.world_mut().resource_mut::<Scoreboard>().hearts = 1;
        app.world_mut().get_mut::<Snake>(player).unwrap().elements = vec![SnakeElement {
            normal: Vec3::Z,
            direction: Vec3::X,
            curvature: 0.0,
            length: std::f32::consts::TAU * planet::GLOBE_RADIUS,
        }];
        // The fatal tick does not record an unsafe frame or consume a second heart.
        for _ in 0..3 {
            app.update();
            if *app.world().resource::<State<GameState>>().get() == GameState::Rewinding {
                break;
            }
        }
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Rewinding
        );
        assert!(app.world().resource::<Time<Virtual>>().is_paused());
        assert_eq!(app.world().resource::<Scoreboard>().hearts, 0);
        let mut frozen_frames = 0;
        let mut frozen_time = None;
        let mut frozen_camera = None;
        for _ in 0..60 {
            app.update();
            if *app.world().resource::<State<GameState>>().get() == GameState::InGame {
                break;
            }
            if app.world().resource::<RewindHistory>().settling() {
                let elapsed = app.world().resource::<planet::OrbitClock>().elapsed;
                assert_eq!(*frozen_time.get_or_insert(elapsed), elapsed);
                let world = app.world_mut();
                let mut cameras = world.query_filtered::<&Transform, With<Camera3d>>();
                let camera = *cameras.single(world).unwrap();
                assert_eq!(*frozen_camera.get_or_insert(camera), camera);
                frozen_frames += 1;
            }
        }
        assert!(
            frozen_frames >= 29,
            "the world must stay frozen about half a second"
        );
        {
            let world = app.world_mut();
            let mut cameras = world.query_filtered::<&Transform, With<Camera3d>>();
            let resumed = cameras.single(world).unwrap();
            assert!(
                resumed
                    .translation
                    .distance(frozen_camera.unwrap().translation)
                    < 0.12
            );
        }
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::InGame
        );
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
        assert!(!app.world().resource::<RewindHistory>().rewinding());
        assert!(app.world().resource::<planet::OrbitClock>().elapsed <= before);
        assert_eq!(app.world().resource::<planet::Terrain>().seed, round_seed);
        assert!(app.world().get::<Snake>(player).is_some());
        // The world starts slowly and reaches full speed only after the ramp.
        assert!(app.world().resource::<Time<Virtual>>().relative_speed() < 0.10);
        let restored = app.world().resource::<planet::OrbitClock>().elapsed;
        for _ in 0..12 {
            app.update();
        }
        let halfway = app.world().resource::<Time<Virtual>>().relative_speed();
        assert!((0.25..0.85).contains(&halfway));
        for _ in 0..15 {
            app.update();
        }
        assert!(app.world().resource::<planet::OrbitClock>().elapsed > restored);
        assert_eq!(
            app.world().resource::<Time<Virtual>>().relative_speed(),
            1.0
        );
        assert!(app.world().get::<Snake>(player).is_some());
        // Pause/resume uses the same generation. Only a genuinely new round
        // regenerates the mesh and chooses a new terrain seed.
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Pause);
        app.update();
        assert_eq!(app.world().resource::<planet::Terrain>().seed, round_seed);
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::InGame);
        app.update();
        assert_eq!(app.world().resource::<planet::Terrain>().seed, round_seed);
        assert!(app.world().get::<Snake>(player).is_some());

        use bevy::ecs::system::RunSystemOnce;
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Pause);
        app.update();
        app.world_mut().run_system_once(teardown).unwrap();
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::InGame);
        app.update();
        assert_ne!(app.world().resource::<planet::Terrain>().seed, round_seed);
    }

    fn test_snake(bot: Option<usize>, head: Vec3, direction: Vec3) -> Snake {
        let (tail, tail_direction) = advance(head, direction, 0.0, -BOT_LENGTH);
        Snake {
            life_id: if bot.is_some() {
                42 + bot.unwrap() as u64
            } else {
                1
            },
            bot,
            bot_curvature: 0.0,
            bot_rethink: 0.0,
            bot_boost_remaining: 0.0,
            bot_boost_cooldown: 0.0,
            elements: vec![SnakeElement {
                length: BOT_LENGTH,
                normal: tail,
                curvature: 0.0,
                direction: tail_direction,
            }],
            body_mesh: Handle::default(),
            head_visual: Entity::PLACEHOLDER,
            tail_visual: Entity::PLACEHOLDER,
            speed: 1.25,
            width: BOT_WIDTH,
            change_length: 0.0,
            digesting: Vec::new(),
            boost: 0.0,
        }
    }

    fn collision_app() -> App {
        let mut app = App::new();
        app.init_resource::<Scoreboard>()
            .init_resource::<RewindHistory>()
            .add_message::<crate::snake::hud::PickupCollected>()
            .init_resource::<NextState<GameState>>()
            .add_systems(Update, check_collisions);
        app
    }

    #[test]
    fn bot_sprints_only_toward_nearby_food_with_clear_runway() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Touches>()
            .init_resource::<Time<Fixed>>()
            .add_systems(Update, move_snakes);
        app.world_mut()
            .spawn((Window::default(), bevy::window::PrimaryWindow));
        let bot = app
            .world_mut()
            .spawn(test_snake(Some(0), Vec3::Z, Vec3::X))
            .id();
        let fruit_pos = advance(Vec3::Z, Vec3::X, 0.0, 0.65).0;
        app.world_mut().spawn((
            Food {
                radius: 0.09,
                growth: 0.65,
            },
            Transform::from_translation(fruit_pos * planet::GLOBE_RADIUS),
        ));
        let dt = 1.0 / 60.0;
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(std::time::Duration::from_secs_f32(dt));
        app.update();
        let snake = app.world().get::<Snake>(bot).unwrap();
        assert!(snake.bot_boost_remaining > 0.0 && snake.bot_boost_cooldown > 1.0);
        assert!(snake.boost > 0.0);
        let last = snake.elements.last().unwrap();
        assert!((distance(last.pos(last.length).0, Vec3::Z) - 2.5 * dt).abs() < 0.001);

        // A competing body in the approach corridor forbids a sprint.
        let obstacle = test_snake(Some(1), fruit_pos, tangent(fruit_pos));
        let obstacle_entity = app.world_mut().spawn(obstacle).id();
        let bodies: Vec<_> = [bot, obstacle_entity]
            .iter()
            .map(|&e| Body::new(e, app.world().get::<Snake>(e).unwrap()))
            .collect();
        assert!(!ai::boost_runway_clear(&bodies[0], &bodies, 0.0, 0.65));
        app.world_mut().get_mut::<Snake>(bot).unwrap().bot_rethink = 0.0;
        app.update();
        assert_eq!(
            app.world().get::<Snake>(bot).unwrap().bot_boost_remaining,
            0.0
        );
    }

    #[test]
    fn swallowed_food_only_becomes_growth_at_tail() {
        let mut snake = test_snake(None, Vec3::Z, Vec3::X);
        let fruit = Food {
            radius: 0.09,
            growth: 0.65,
        };
        snake.swallow(fruit);
        snake.advance_digestion(0.20);
        assert_eq!(snake.change_length, 0.0);
        assert!(snake.digesting[0].distance_from_head > 0.0);
        snake.swallow(Food {
            growth: 0.25,
            ..fruit
        });
        snake.advance_digestion(0.30);
        assert_eq!(snake.change_length, 0.65);
        assert_eq!(snake.digesting.len(), 1);
        snake.advance_digestion(0.20);
        assert!((snake.change_length - 0.90).abs() < 0.0001);
        assert!(snake.digesting.is_empty());
    }

    #[test]
    fn bot_eats_and_grows_without_increasing_player_score() {
        let mut app = collision_app();
        let bot = app
            .world_mut()
            .spawn(test_snake(Some(0), Vec3::Z, Vec3::X))
            .id();
        let apple = app
            .world_mut()
            .spawn((
                Food {
                    radius: 0.09,
                    growth: 0.65,
                },
                Transform::from_translation(Vec3::Z * planet::GLOBE_RADIUS),
            ))
            .id();
        app.update();
        assert!(app.world().get_entity(apple).is_err());
        let snake = app.world().get::<Snake>(bot).unwrap();
        assert_eq!(snake.change_length, 0.0);
        assert_eq!(snake.digesting[0].growth, 0.65);
        assert_eq!(app.world().resource::<Scoreboard>().score, 0);
    }

    #[test]
    fn player_food_increases_score() {
        let mut app = collision_app();
        let player = app
            .world_mut()
            .spawn(test_snake(None, Vec3::Z, Vec3::X))
            .id();
        app.world_mut().spawn((
            Food {
                radius: 0.09,
                growth: 0.65,
            },
            Transform::from_translation(Vec3::Z * planet::GLOBE_RADIUS),
        ));
        app.update();
        assert_eq!(app.world().resource::<Scoreboard>().score, 1);
        assert_eq!(
            app.world().get::<Snake>(player).unwrap().digesting[0].growth,
            0.65
        );
    }

    #[test]
    fn enemy_hit_awards_ten_apples_and_one_heart_not_repeatable_by_rewind() {
        let mut app = collision_app();
        let player = app
            .world_mut()
            .spawn(test_snake(None, Vec3::Z, Vec3::X))
            .id();
        let (head, _) = advance(Vec3::Z, Vec3::X, 0.0, -0.5);
        let enemy = test_snake(Some(0), head, tangent(head));
        let bot = app.world_mut().spawn(enemy.clone()).id();
        app.update();
        assert!(app.world().get::<Snake>(player).is_some());
        assert!(app.world().get::<DyingSnake>(bot).is_some());
        assert_eq!(app.world().resource::<Scoreboard>().score, 10);
        assert_eq!(app.world().resource::<Scoreboard>().hearts, 1);
        // Replay the same life after restoring the old score. Score can be
        // earned again, but the previously awarded heart cannot.
        app.world_mut().entity_mut(bot).despawn();
        app.world_mut().resource_mut::<Scoreboard>().score = 0;
        app.world_mut().spawn(enemy);
        app.update();
        assert_eq!(app.world().resource::<Scoreboard>().score, 10);
        assert_eq!(app.world().resource::<Scoreboard>().hearts, 1);
    }

    #[test]
    fn dead_bot_respawns_small_without_resetting_player() {
        let mut app = App::new();
        app.init_resource::<Scoreboard>()
            .init_resource::<RewindHistory>()
            .add_message::<crate::snake::hud::PickupCollected>()
            .init_resource::<NextState<GameState>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Time<Fixed>>()
            .init_resource::<planet::OrbitClock>()
            .init_resource::<planet::Terrain>()
            .add_systems(Startup, setup_food_assets)
            .add_systems(
                Update,
                (
                    check_collisions,
                    animate_deaths,
                    animate_pending_food,
                    spawn_bots,
                )
                    .chain(),
            );
        let player = app
            .world_mut()
            .spawn(test_snake(None, Vec3::Z, Vec3::X))
            .id();
        let (head, _) = advance(Vec3::Z, Vec3::X, 0.0, -0.5);
        let dir = tangent(head);
        let mut old = test_snake(Some(0), head, dir);
        old.width = 0.10;
        old.change_length = 1.0;
        let old_id = app.world_mut().spawn(old).id();
        app.world_mut().resource_mut::<Scoreboard>().score = 7;
        app.update();
        assert!(app.world().get::<DyingSnake>(old_id).is_some());
        assert!(app.world().get::<Snake>(old_id).is_none());
        let world = app.world_mut();
        let mut pending = world.query::<&PendingFood>();
        assert!(pending.iter(world).count() >= 1);
        let mut snakes = world.query::<&Snake>();
        assert!(!snakes.iter(world).any(|s| s.bot == Some(0)));
        world
            .resource_mut::<Time<Fixed>>()
            .advance_by(std::time::Duration::from_secs_f32(
                death::DEATH_DURATION + 0.05,
            ));
        app.update();
        assert!(app.world().get_entity(old_id).is_err());
        assert!(app.world().get_entity(player).is_ok());
        assert_eq!(app.world().resource::<Scoreboard>().score, 17);
        assert_eq!(app.world().resource::<Scoreboard>().hearts, 1);
        let world = app.world_mut();
        let mut drops = world.query::<&Food>();
        assert!(drops.iter(world).any(|food| food.growth == 0.25));
        let mut query = world.query::<&Snake>();
        let bot = query
            .iter(world)
            .find(|s| s.bot == Some(0))
            .expect("respawn");
        assert_eq!(bot.width, BOT_WIDTH);
        assert_eq!(bot.elements[0].length, BOT_LENGTH);
        assert_eq!(bot.change_length, 0.0);
        assert!(bot.digesting.is_empty());
    }

    #[test]
    fn crossing_own_trail_kills_player() {
        let mut app = collision_app();
        let mut snake = test_snake(None, Vec3::Z, Vec3::X);
        snake.elements = vec![SnakeElement {
            normal: Vec3::Z,
            direction: Vec3::X,
            curvature: 0.0,
            length: std::f32::consts::TAU * planet::GLOBE_RADIUS,
        }];
        let player = app.world_mut().spawn(snake).id();
        app.update();
        assert!(app.world().get::<Snake>(player).is_none());
        assert!(app.world().get::<DyingSnake>(player).is_some());
    }

    #[test]
    fn touching_the_connected_neck_is_not_a_self_collision() {
        let mut app = collision_app();
        let mut snake = test_snake(None, Vec3::Z, Vec3::X);
        snake.elements = vec![SnakeElement {
            normal: Vec3::Z,
            direction: Vec3::X,
            curvature: 1.5,
            length: 0.75,
        }];
        let player = app.world_mut().spawn(snake).id();
        app.update();
        assert!(app.world().get::<Snake>(player).is_some());
        assert!(app.world().get::<DyingSnake>(player).is_none());
    }

    #[test]
    fn one_apple_between_two_heads_is_only_consumed_once() {
        let mut app = collision_app();
        let a = app
            .world_mut()
            .spawn(test_snake(
                None,
                advance(Vec3::Z, Vec3::X, 0.0, -0.11).0,
                advance(Vec3::Z, Vec3::X, 0.0, -0.11).1,
            ))
            .id();
        let b = app
            .world_mut()
            .spawn(test_snake(
                Some(0),
                advance(Vec3::Z, -Vec3::X, 0.0, -0.11).0,
                advance(Vec3::Z, -Vec3::X, 0.0, -0.11).1,
            ))
            .id();
        app.world_mut().spawn((
            Food {
                radius: 0.09,
                growth: 0.65,
            },
            Transform::from_translation(Vec3::Z * planet::GLOBE_RADIUS),
        ));
        app.update();
        let combined: f32 = [a, b]
            .iter()
            .flat_map(|e| app.world().get::<Snake>(*e).unwrap().digesting.iter())
            .map(|f| f.growth)
            .sum();
        assert_eq!(combined, 0.65);
    }
}
