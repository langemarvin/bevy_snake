pub mod collision;
pub mod playing;
pub mod pause;
pub mod game_over;

use std::{
    f32::consts::PI,
    ops::{Add, Range},
};

use bevy::{
    core::{Time, Timer},
    input::{Input, keyboard::KeyboardInput, ElementState},
    math::{Rect, Vec2, Vec3, Vec3Swizzles},
    pbr::{PbrBundle, StandardMaterial},
    prelude::{
        shape::{self, Icosphere},
        Added, AssetServer, Assets, BuildChildren, Changed, Color, Commands, Component,
        DespawnRecursiveExt, Entity, FromWorld, GlobalTransform, Handle, KeyCode, Mesh,
        OrthographicCameraBundle, OrthographicProjection, Query, Res, ResMut, SystemLabel,
        TextBundle, Transform, UiCameraBundle, Visibility, With, EventReader, EventWriter, State,
    },
    render::{mesh::Indices, render_resource::PrimitiveTopology},
    text::{Text, TextSection, TextStyle},
    ui::{PositionType, Style, Val},
    utils::Instant, app::AppExit,
};
use rand::Rng;

#[derive(Clone, Eq, PartialEq, Debug, Hash)]
pub enum GameState {
    Playing,
    Pause,
    GameOver,
}

#[derive(Debug, Component)]
pub struct Snake {
    pub(self) elements: Vec<SnakeElement>,
    pub(self) body_mesh: Handle<Mesh>,
    pub(self) material: Handle<StandardMaterial>,
    pub(self) speed: f32,
    pub(self) width: f32,
    pub(self) change_length: f32,
}

#[derive(Debug)]
struct SnakeElement {
    pub length: f32,
    pub x: f32,
    pub y: f32,
    pub curvature: f32,
    pub direction: f32,
}

impl SnakeElement {
    #[inline]
    fn pos(&self, pos: f32) -> (f32, f32, f32) {
        if self.curvature == 0. {
            (
                self.x + pos * self.direction.cos(),
                self.y + pos * self.direction.sin(),
                self.direction,
            )
        } else {
            let r = 1f32 / self.curvature.abs();
            let a = (pos / (2. * PI * r)) * 2. * PI;
            if self.curvature > 0. {
                let x1 = self.x + r * (self.direction - PI * 0.5).cos();
                let y1 = self.y + r * (self.direction - PI * 0.5).sin();
                (
                    x1 + r * (self.direction + PI * 0.5 - a).cos(),
                    y1 + r * (self.direction + PI * 0.5 - a).sin(),
                    self.direction - a,
                )
            } else {
                let x1 = self.x + r * (self.direction + PI * 0.5).cos();
                let y1 = self.y + r * (self.direction + PI * 0.5).sin();
                (
                    x1 + r * (self.direction - PI * 0.5 + a).cos(),
                    y1 + r * (self.direction - PI * 0.5 + a).sin(),
                    self.direction + a,
                )
            }
        }
    }
}

#[derive(SystemLabel, PartialEq, Eq, Hash, Debug, Clone)]
pub struct MoveSnakesLabel;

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
                            color: Color::rgb(0.4, 0.8, 0.8),
                        },
                    },
                    TextSection {
                        value: "".to_string(),
                        style: TextStyle {
                            font,
                            font_size: 35.0,
                            color: Color::rgb(0.4, 0.8, 0.8),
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
                    GameState::Playing => {
                        if key_code == KeyCode::Escape {
                            let _ = state.set(GameState::Pause);
                            return;
                        }
                    }
                    _ => {
                        if key_code == KeyCode::Escape {
                            app_exit_events.send(AppExit) 
                        } else {
                            state.set(GameState::Playing).expect("Unable to start game");
                        }
                        return;
                    }
                }
            }
        }
    }
}
