use bevy::{
    app::Update,
    prelude::{
        App, AssetServer, BuildChildren, ChildBuild, Color, Commands, Component,
        DespawnRecursiveExt, Entity, NodeBundle, OnEnter, OnExit, Plugin, Query, Res, SystemSet,
        Text, TextBundle, With,
    },
    text::{TextColor, TextFont, TextSpan},
    ui::{AlignItems, JustifyContent, Node, UiRect, Val},
    utils::default,
};

use super::GameState;

#[derive(Debug, Default)]
pub struct PausePlugin;

impl Plugin for PausePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Pause), setup);
        app.add_systems(OnExit(GameState::Pause), teardown);
    }
}

#[derive(Debug, Component, Clone, Default)]
struct PauseStateOwned;

fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    // Text
    let font = asset_server.load("fonts/FiraSans-Bold.ttf");
    let color = TextColor(Color::srgb(0.9, 0.8, 0.9));
    commands
        .spawn((
            Node {
                margin: UiRect::all(Val::Auto),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Text::default(),
            PauseStateOwned,
        ))
        .with_children(|parent| {
            parent.spawn((
                TextSpan::new("Paused\n"),
                TextFont {
                    font: font.clone(),
                    font_size: 50.0,
                    ..default()
                },
                color.clone(),
            ));
            parent.spawn((
                TextSpan::new("Press SPACE to resume.."),
                TextFont {
                    font: font.clone(),
                    font_size: 22.0,
                    ..default()
                },
                color.clone(),
            ));
        });
}

fn teardown(mut commands: Commands, entity_query: Query<Entity, With<PauseStateOwned>>) {
    for entity in entity_query.iter() {
        commands.entity(entity).despawn_recursive();
    }
}
