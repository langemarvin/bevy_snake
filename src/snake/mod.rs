pub mod game_over;
pub mod in_game;
pub mod pause;

#[cfg(not(target_arch = "wasm32"))]
use bevy::app::AppExit;
use bevy::{
    camera::ScalingMode,
    input::{keyboard::KeyboardInput, ButtonState},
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
    // Ui
    commands.spawn((
        Camera {
            order: 1,
            ..Default::default()
        },
        Camera2d,
        IsDefaultUiCamera,
    ));
    // Camera
    commands.spawn((
        Camera3d::default(),
        Projection::Orthographic(OrthographicProjection {
            scale: 1.8,
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: 5.,
            },
            ..OrthographicProjection::default_3d()
        }),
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
