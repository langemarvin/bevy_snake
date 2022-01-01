use bevy::{
    math::Rect,
    prelude::{
        App, AssetServer, BuildChildren, Color, Commands, Component, DespawnRecursiveExt, Entity,
        NodeBundle, Plugin, Query, Res, SystemSet, TextBundle, With,
    },
    text::{HorizontalAlign, Text, TextAlignment, TextSection, TextStyle, VerticalAlign},
    ui::{AlignItems, JustifyContent, Style, Val},
};

use super::GameState;

#[derive(Debug, Default)]
pub struct PausePlugin;

impl Plugin for PausePlugin {
    fn build(&self, app: &mut App) {
        app.add_system_set(SystemSet::on_enter(GameState::Pause).with_system(setup))
            .add_system_set(SystemSet::on_exit(GameState::Pause).with_system(teardown));
    }
}

#[derive(Debug, Component, Clone, Default)]
struct PauseStateBound;

fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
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
        .insert(PauseStateBound::default())
        .with_children(|parent| {
            parent.spawn_bundle(TextBundle {
                text: Text {
                    sections: vec![
                        TextSection {
                            value: "Paused\n".to_string(),
                            style: TextStyle {
                                font: font.clone(),
                                font_size: 50.0,
                                color: Color::rgb(0.9, 0.8, 0.9),
                            },
                        },
                        TextSection {
                            value: "Press SPACE to resume..".to_string(),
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

fn teardown(mut commands: Commands, entity_query: Query<Entity, With<PauseStateBound>>) {
    for entity in entity_query.iter() {
        commands.entity(entity).despawn_recursive();
    }
}
