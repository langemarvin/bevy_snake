mod snake;

use bevy::{
    core::FixedTimestep,
    diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin},
    prelude::*,
};
use snake::{
    game_over::{self, GameOverPlugin},
    handle_core_input,
    in_game::{self, InGamePlugin},
    pause::{self, PausePlugin},
    setup, update_scoreboard_text, GameState, Scoreboard,
};

fn main() {
    let mut app = App::new();
    #[cfg(target_arch = "wasm32")]
    {
        app.insert_resource(WindowDescriptor {
            width: 1200.,
            height: 800.,
            canvas: Some("#bevy_snake".to_string()),
            ..Default::default()
        });
    }
    app.add_plugins(DefaultPlugins)
        .add_plugin(LogDiagnosticsPlugin::default())
        .add_plugin(FrameTimeDiagnosticsPlugin::default())
        .init_resource::<Scoreboard>()
        .add_startup_system(setup)
        .add_system_to_stage(CoreStage::PostUpdate, update_scoreboard_text)
        .add_system(handle_core_input)
        // State 'Playing'
        .add_state(GameState::InGame)
        .add_plugin(InGamePlugin)
        // State 'Paused'
        .add_plugin(PausePlugin)
        // State 'GameOver'
        .add_plugin(GameOverPlugin)
        .run();
}
