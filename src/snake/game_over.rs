use bevy::prelude::*;

use super::{in_game, GameState, Scoreboard};

#[derive(Debug, Default)]
pub struct GameOverPlugin;

impl Plugin for GameOverPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::GameOver), setup);
        app.add_systems(OnExit(GameState::GameOver), (teardown, in_game::teardown));
    }
}

#[derive(Debug, Component, Clone, Default)]
struct GameOverStateOwned;

fn setup(mut commands: Commands, scoreboard: Res<Scoreboard>, asset_server: Res<AssetServer>) {
    // Text
    let font = asset_server.load::<Font>("fonts/FiraSans-Bold.ttf");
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
            GameOverStateOwned,
        ))
        .with_children(|parent| {
            parent.spawn((
                TextSpan::new("Game Over\n"),
                TextFont {
                    font: font.clone().into(),
                    font_size: FontSize::Px(70.0),
                    ..default()
                },
                color.clone(),
            ));
            parent.spawn((
                TextSpan::new(format!("{}\n", scoreboard.final_score())),
                TextFont {
                    font: font.clone().into(),
                    font_size: FontSize::Px(70.0),
                    ..default()
                },
                color.clone(),
            ));
            parent.spawn((
                TextSpan::new("Press SPACE or tap to restart"),
                TextFont {
                    font: font.clone().into(),
                    font_size: FontSize::Px(22.0),
                    ..default()
                },
                color.clone(),
            ));
        });
}

fn teardown(mut commands: Commands, entity_query: Query<Entity, With<GameOverStateOwned>>) {
    for entity in entity_query.iter() {
        commands.entity(entity).despawn();
    }
}
