pub mod game_over;
pub mod in_game;
pub mod pause;

use std::f32::consts::PI;

use bevy::{
    app::AppExit,
    input::{keyboard::KeyboardInput, ElementState},
    math::{Rect, Vec3},
    pbr::StandardMaterial,
    prelude::{
        AssetServer, Color, Commands, Component, EventReader, EventWriter, Handle, KeyCode, Mesh,
        OrthographicCameraBundle, OrthographicProjection, Query, Res, ResMut, State, SystemLabel,
        TextBundle, Transform, UiCameraBundle, With,
    },
    text::{Text, TextSection, TextStyle},
    ui::{PositionType, Style, Val},
};

#[derive(Clone, Eq, PartialEq, Debug, Hash)]
pub enum GameState {
    InGame,
    Pause,
    GameOver,
}

#[derive(Debug, Default, Clone)]
pub struct Scoreboard {
    score: u32,
}
#[derive(Debug, Default, Clone, Component)]
pub struct Score;

pub fn update_scoreboard_text(
    scoreboard: Res<Scoreboard>,
    mut text_query: Query<&mut Text, With<Score>>,
) {
    for mut text in text_query.iter_mut() {
        text.sections[1].value = format!("{}", scoreboard.score);
    }
}

pub fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    // Ui
    commands.spawn_bundle(UiCameraBundle::default());
    // Camera
    commands.spawn_bundle(OrthographicCameraBundle {
        transform: Transform::from_xyz(0.0, 0.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
        orthographic_projection: OrthographicProjection {
            scale: 0.01,
            ..Default::default()
        },
        ..OrthographicCameraBundle::new_3d()
    });
    // Scoreboard
    let font = asset_server.load("fonts/FiraSans-Bold.ttf");
    commands
        .spawn_bundle(TextBundle {
            text: Text {
                sections: vec![
                    TextSection {
                        value: "Score: ".to_string(),
                        style: TextStyle {
                            font: font.clone(),
                            font_size: 30.0,
                            color: Color::rgb(0.9, 0.8, 0.9),
                        },
                    },
                    TextSection {
                        value: "".to_string(),
                        style: TextStyle {
                            font,
                            font_size: 30.0,
                            color: Color::rgb(0.9, 0.8, 0.9),
                        },
                    },
                ],
                ..Default::default()
            },
            style: Style {
                position_type: PositionType::Absolute,
                position: Rect {
                    top: Val::Px(5.0),
                    left: Val::Px(5.0),
                    ..Default::default()
                },
                ..Default::default()
            },
            ..Default::default()
        })
        .insert(Score::default());
}

/// Sends the AppExit event whenever the "esc" key is pressed.
pub fn handle_core_input(
    mut state: ResMut<State<GameState>>,
    mut keyboard_input_events: EventReader<KeyboardInput>,
    mut app_exit_events: EventWriter<AppExit>,
) {
    for event in keyboard_input_events.iter() {
        if let Some(key_code) = event.key_code {
            if event.state == ElementState::Pressed {
                match *state.current() {
                    GameState::InGame => {
                        if key_code == KeyCode::Escape {
                            let _ = state.set(GameState::Pause);
                            return;
                        }
                    }
                    _ => {
                        if key_code == KeyCode::Escape {
                            app_exit_events.send(AppExit);
                            return;
                        } else if key_code == KeyCode::Space {
                            state.set(GameState::InGame).expect("Unable to start game");
                            return;
                        }
                    }
                }
            }
        }
    }
}
