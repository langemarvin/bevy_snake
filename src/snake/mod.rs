pub mod game_over;
pub mod hud;
pub mod in_game;
pub mod pause;

#[cfg(not(target_arch = "wasm32"))]
use bevy::app::AppExit;
use bevy::{
    camera::ScalingMode,
    core_pipeline::tonemapping::Tonemapping,
    input::{keyboard::KeyboardInput, ButtonState},
    post_process::bloom::{Bloom, BloomPrefilter},
    prelude::*,
    ui::IsDefaultUiCamera,
};

#[derive(Clone, Default, Eq, PartialEq, Debug, Hash, States, SystemSet)]
pub enum GameState {
    InGame,
    #[default]
    Pause,
    GameOver,
    Rewinding,
}

#[derive(Debug, Default, Clone, Resource)]
pub struct Scoreboard {
    pub(crate) score: u32,
    pub(crate) hearts: u32,
}
impl Scoreboard {
    pub(crate) fn final_score(&self) -> u32 {
        self.score
    }
}

pub fn setup(mut commands: Commands) {
    // Close overhead view; the camera follows the head and gradually
    // rotates with the snake's heading during gameplay.
    commands.insert_resource(ClearColor(Color::srgb(0.018, 0.028, 0.060)));
    commands.insert_resource(GlobalAmbientLight {
        // Faint night-sky fill means even a new moon never makes the ground black.
        color: Color::srgb(0.56, 0.71, 1.0),
        brightness: 55.0,
        ..default()
    });
    spawn_game_camera(&mut commands);
    commands.spawn((
        in_game::planet::CelestialRole::SunLight,
        DirectionalLight {
            illuminance: 12_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_translation(in_game::planet::OrbitClock::default().sun_position())
            .looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // WebGL2 supports only one DirectionalLight. The moon carries a
    // weak cool PointLight along its actual orbit instead.
    commands.spawn((
        in_game::planet::CelestialRole::MoonLight,
        PointLight {
            color: Color::srgb(0.68, 0.80, 1.0),
            intensity: 160_000.0,
            range: 16.0,
            radius: 0.3,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(in_game::planet::OrbitClock::default().moon_position()),
    ));
}

/// Sends the AppExit message whenever the "esc" key is pressed.
pub fn handle_core_input(
    current_state: Res<State<GameState>>,
    mut next_state: ResMut<NextState<GameState>>,
    mut keyboard_input: MessageReader<KeyboardInput>,
    #[cfg(not(target_arch = "wasm32"))] mut app_exit: MessageWriter<AppExit>,
) {
    // A fatal fixed tick can request a transition before the state schedule runs.
    // Do not let Escape overwrite it and strand the rewind in Pause.
    if matches!(
        *next_state,
        NextState::Pending(GameState::Rewinding | GameState::GameOver)
    ) {
        keyboard_input.clear();
        return;
    }
    for event in keyboard_input.read() {
        let key_code = event.key_code;
        if event.state == ButtonState::Pressed {
            match *current_state.get() {
                GameState::InGame => {
                    if key_code == KeyCode::Escape {
                        next_state.set(GameState::Pause);
                        return;
                    }
                }
                GameState::Rewinding => {}
                _ => {
                    if key_code == KeyCode::Escape {
                        #[cfg(not(target_arch = "wasm32"))]
                        app_exit.write(AppExit::Success);
                        return;
                    } else if key_code == KeyCode::Space {
                        next_state.set(GameState::InGame);
                        return;
                    }
                }
            }
        }
    }
}

fn spawn_game_camera(commands: &mut Commands) {
    commands.spawn((
        Camera3d::default(),
        // Render HUD and 3D scene via one native HDR camera. A second,
        // non-HDR UI camera sharing the window can overwrite the bloom
        // render target with a black frame.
        IsDefaultUiCamera,
        // Built-in HDR post-processing: only highlights contribute to
        // bloom, so terrain and the HUD stay crisp.
        Tonemapping::TonyMcMapface,
        Bloom {
            intensity: 0.18,
            low_frequency_boost: 0.55,
            max_mip_dimension: 256,
            prefilter: BloomPrefilter {
                threshold: 1.0,
                threshold_softness: 0.35,
            },
            ..Bloom::OLD_SCHOOL
        },
        Transform::from_translation(
            Vec3::Z * (in_game::planet::GLOBE_RADIUS + 3.1) - Vec3::X * 1.8,
        )
        .looking_at(
            Vec3::Z * in_game::planet::GLOBE_RADIUS + Vec3::X * 0.18,
            Vec3::X,
        ),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin {
                min_width: 3.45,
                min_height: 3.45,
            },
            ..OrthographicProjection::default_3d()
        }),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn final_score_counts_only_apples() {
        let mut score = Scoreboard {
            score: 23,
            hearts: 2,
        };
        assert_eq!(score.final_score(), 23);
        score.hearts -= 1;
        assert_eq!(score.final_score(), 23);
        score.hearts = 0;
        assert_eq!(score.final_score(), 23);
    }

    #[test]
    fn hud_and_bloom_share_one_native_camera() {
        let mut app = App::new();
        app.add_systems(Startup, |mut commands: Commands| {
            spawn_game_camera(&mut commands)
        });
        app.update();
        let world = app.world_mut();
        let mut camera = world.query_filtered::<Entity, With<Camera>>();
        assert_eq!(camera.iter(world).count(), 1);
        let mut hdr_ui_camera = world
            .query_filtered::<Entity, (With<Camera3d>, With<Bloom>, With<IsDefaultUiCamera>)>();
        assert_eq!(hdr_ui_camera.iter(world).count(), 1);
    }
}
