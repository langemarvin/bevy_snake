use bevy::{
    math::Rect,
    prelude::{
        App, AssetServer, BuildChildren, Color, Commands, Component, DespawnRecursiveExt, Entity,
        NodeBundle, Plugin, Query, Res, SystemSet, TextBundle, With,
    },
    text::{HorizontalAlign, Text, TextAlignment, TextSection, TextStyle, VerticalAlign},
    ui::{AlignItems, JustifyContent, Style, Val},
};

use super::{in_game, GameState, Scoreboard};

#[derive(Debug, Default)]
pub struct GameOverPlugin;

impl Plugin for GameOverPlugin {
    fn build(&self, app: &mut App) {
        app.add_system_set(SystemSet::on_enter(GameState::GameOver).with_system(setup))
            .add_system_set(
                SystemSet::on_exit(GameState::GameOver)
                    .with_system(teardown)
                    .with_system(in_game::teardown),
            );
    }
}

#[derive(Debug, Component, Clone, Default)]
struct GameOverStateBound;

fn setup(mut commands: Commands, scoreboard: Res<Scoreboard>, asset_server: Res<AssetServer>) {
    // Text
    let font = asset_server.load("fonts/FiraSans-Bold.ttf");
    commands
        .spawn_bundle(NodeBundle {
            style: Style {
                // center node
                margin: Rect::all(Val::Auto),
                // horizontally center child text
                justify_content: JustifyContent::Center,
                // vertically center child text
                align_items: AlignItems::Center,
                ..Default::default()
            },
            color: Color::NONE.into(),
            ..Default::default()
        })
        .insert(GameOverStateBound::default())
        .with_children(|parent| {
            parent.spawn_bundle(TextBundle {
                text: Text {
                    sections: vec![
                        TextSection {
                            value: "Game Over\n".to_string(),
                            style: TextStyle {
                                font: font.clone(),
                                font_size: 70.0,
                                color: Color::rgb(0.9, 0.8, 0.9),
                            },
                        },
                        TextSection {
                            value: format!("{}\n", scoreboard.score),
                            style: TextStyle {
                                font: font.clone(),
                                font_size: 70.0,
                                color: Color::rgb(0.9, 0.8, 0.9),
                            },
                        },
                        TextSection {
                            value: "Press SPACE to restart..".to_string(),
                            style: TextStyle {
                                font: font.clone(),
                                font_size: 22.0,
                                color: Color::rgb(0.9, 0.8, 0.9),
                            },
                        },
                    ],
                    alignment: TextAlignment {
                        horizontal: HorizontalAlign::Center,
                        vertical: VerticalAlign::Center,
                    },
                },
                ..Default::default()
            });
        });
}

fn teardown(mut commands: Commands, entity_query: Query<Entity, With<GameOverStateBound>>) {
    for entity in entity_query.iter() {
        commands.entity(entity).despawn_recursive();
    }
}
