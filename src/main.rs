mod snake;

use bevy::{
    core::FixedTimestep,
    diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin},
    prelude::*,
};
use snake::{
    playing,
    update_scoreboard_text,
    MoveSnakesLabel, GameState, setup, Scoreboard, handle_core_input, pause, game_over,
};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugin(LogDiagnosticsPlugin::default())
        .add_plugin(FrameTimeDiagnosticsPlugin::default())
        .init_resource::<Scoreboard>()
        .add_startup_system(setup)
        .add_system_to_stage(CoreStage::PostUpdate, update_scoreboard_text)
        .add_system(handle_core_input)
        // State 'Playing'
        .add_state(GameState::Playing)
        .add_system_set(SystemSet::on_enter(GameState::Playing)
            .with_system(playing::try_setup)
        )
        .add_system_to_stage(CoreStage::PreUpdate, 
            playing::spawn_obstacle.with_run_criteria(FixedTimestep::step(3.0)))
        .add_system_set(SystemSet::on_update(GameState::Playing)
            .with_system(playing::move_snakes.label(MoveSnakesLabel))
            .with_system(playing::check_obstacles.after(MoveSnakesLabel))
            .with_system(playing::update_meshes.after(MoveSnakesLabel))
        )
        // State 'Paused'
        .add_system_set(SystemSet::on_enter(GameState::Pause)
            .with_system(pause::setup))
        .add_system_set(SystemSet::on_exit(GameState::Pause)
            .with_system(pause::teardown))
        // State 'GameOver'
        .add_system_set(SystemSet::on_enter(GameState::GameOver)
            .with_system(game_over::setup))
        .add_system_set(SystemSet::on_exit(GameState::GameOver)
            .with_system(game_over::teardown)
            .with_system(playing::teardown)
        )
        .run();
}
