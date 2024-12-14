pub mod game_over;
pub mod in_game;
pub mod pause;

use bevy::{
    app::AppExit, input::{keyboard::KeyboardInput, ButtonState}, prelude::{
        AssetServer, BuildChildren, Camera, Camera2d, Camera3d, Color, Commands, Component, EventReader, EventWriter, KeyCode, NextState, OrthographicProjection, Projection, Res, ResMut, Resource, Single, State, States, SystemSet, Text, With
    }, render::camera::ScalingMode, text::{TextColor, TextFont, TextSpan}, ui::{IsDefaultUiCamera, Node, PositionType, Val}, utils::default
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
    // Ui
    commands.spawn((Camera { order: 1, ..Default::default()}, Camera2d, IsDefaultUiCamera));
    // Camera
    //let mut camera = OrthographicCameraBundle::new_3d();
    //let mut camera = PerspectiveCameraBundle::new_3d();
    //camera.orthographic_projection.scale = 1.8;
    //camera.perspective_projection.aspect_ratio = 0.5;
    //camera.transform = Transform::from_xyz(0.0, 0.0, 2.0).looking_at(Vec3::ZERO, Vec3::Y);
    commands.spawn((
        Camera3d::default(),
        Projection::Orthographic(OrthographicProjection {
            scale: 1.8,
            scaling_mode: ScalingMode::FixedVertical { viewport_height: 5. },
            ..OrthographicProjection::default_3d()
        }),
    ));
    // Scoreboard
    let font = TextFont {
        font: asset_server.load("fonts/FiraSans-Bold.ttf"),
        font_size: 30.0,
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

/// Sends the AppExit event whenever the "esc" key is pressed.
pub fn handle_core_input(
    current_state: Res<State<GameState>>,
    mut next_state: ResMut<NextState<GameState>>,
    mut keyboard_input_events: EventReader<KeyboardInput>,
    mut app_exit_events: EventWriter<AppExit>,
) {
    for event in keyboard_input_events.read() {
        let key_code = event.key_code;
        if event.state == ButtonState::Pressed {
            match *current_state.get() {
                GameState::InGame => {
                    if key_code == KeyCode::Escape {
                        let _ = next_state.set(GameState::Pause);
                        return;
                    }
                }
                _ => {
                    if key_code == KeyCode::Escape {
                        #[cfg(not(target_arch = "wasm32"))]
                        app_exit_events.send(AppExit::Success);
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
