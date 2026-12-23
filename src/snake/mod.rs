pub mod game_over;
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
}

#[derive(Debug, Default, Clone, Resource)]
pub struct Scoreboard {
    score: u32,
}
#[derive(Debug, Default, Clone, Component)]
pub struct Score;

pub fn update_scoreboard_text(
    scoreboard: Res<Scoreboard>,
    mut score_text: Single<&mut TextSpan, With<Score>>,
) {
    ***score_text = format!("{}", scoreboard.score);
}

pub fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    // Close overhead view; the camera follows the head and gradually
    // rotates with the snake's heading during gameplay.
    commands.insert_resource(ClearColor(Color::srgb(0.018, 0.028, 0.060)));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.79, 0.88, 1.0),
        brightness: 8.0,
        ..default()
    });
    spawn_game_camera(&mut commands);
    commands.spawn((
        DirectionalLight {
            illuminance: 12_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_translation(in_game::planet::sun_direction() * 8.0)
            .looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // A weak cool directional moonlight illuminates the opposite hemisphere.
    // No camera-relative light or extra point lights: the moon stays fixed
    // in the world and the sun remains the sole strong light source.
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(0.68, 0.80, 1.0),
            illuminance: 520.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(-in_game::planet::sun_direction() * 8.0)
            .looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // Scoreboard
    let font = TextFont {
        font: asset_server.load::<Font>("fonts/FiraSans-Bold.ttf").into(),
        font_size: FontSize::Px(30.0),
        ..default()
    };
    let color = TextColor(Color::srgb(0.9, 0.8, 0.9));

    commands
        .spawn((
            Text::new("Score: "),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(5.0),
                left: Val::Px(5.0),
                ..default()
            },
            font.clone(),
            color.clone(),
        ))
        .with_child((TextSpan::default(), Score, font, color));
}

/// Sends the AppExit message whenever the "esc" key is pressed.
pub fn handle_core_input(
    current_state: Res<State<GameState>>,
    mut next_state: ResMut<NextState<GameState>>,
    mut keyboard_input: MessageReader<KeyboardInput>,
    #[cfg(not(target_arch = "wasm32"))] mut app_exit: MessageWriter<AppExit>,
) {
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
