use bevy::{prelude::{Res, Commands, AssetServer, Component, TextBundle, Color, NodeBundle, BuildChildren, Entity, Query, With, DespawnRecursiveExt}, text::{Text, TextSection, TextStyle, TextAlignment, HorizontalAlign, VerticalAlign}, ui::{Style, Val, AlignItems, JustifyContent}, math::Rect};

use super::GameState;

#[derive(Debug, Component, Clone, Default)]
pub struct PauseStateBound;

pub fn setup(
    mut commands: Commands, 
    asset_server: Res<AssetServer>
) {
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
                            value: "Paused!\n".to_string(),
                            style: TextStyle {
                                font: font.clone(),
                                font_size: 50.0,
                                color: Color::rgb(0.9, 0.8, 0.9),
                            },
                        },
                        TextSection {
                            value: "Press any key other than ESC to resume..".to_string(),
                            style: TextStyle {
                                font: font.clone(),
                                font_size: 30.0,
                                color: Color::rgb(0.9, 0.8, 0.9),
                            },
                        }
                    ],
                    alignment: TextAlignment {
                        horizontal: HorizontalAlign::Center,
                        vertical: VerticalAlign::Center,
                    }
                },
                ..Default::default()
            });
        });
}

pub fn teardown(
    mut commands: Commands,
    entity_query: Query<Entity, With<PauseStateBound>> 
) {
    for entity in entity_query.iter() {
        commands.entity(entity).despawn_recursive();
    }
}
