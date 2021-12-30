mod snake;

use bevy::{
    diagnostic::{LogDiagnosticsPlugin, FrameTimeDiagnosticsPlugin},
    log::{Level, LogSettings},
    prelude::*, core::FixedTimestep,
};
use snake::{check_obstacles, move_snakes, setup, update_meshes, MoveSnakesLabel, update_scoreboard_text, spawn_obstacle};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugin(LogDiagnosticsPlugin::default())
        .add_plugin(FrameTimeDiagnosticsPlugin::default())
        .insert_resource(LogSettings {
            level: Level::TRACE,
            filter: "wgpu=trace".to_string(),
        })
        .add_startup_system(setup)
        .add_system_to_stage(CoreStage::PreUpdate, spawn_obstacle.with_run_criteria(FixedTimestep::step(2.0)))
        .add_system(move_snakes.label(MoveSnakesLabel))
        .add_system(check_obstacles.after(MoveSnakesLabel))
        .add_system(update_meshes.after(MoveSnakesLabel))
        .add_system_to_stage(CoreStage::PostUpdate, update_scoreboard_text)
        .add_system(bevy::input::system::exit_on_esc_system)
        .run();
}
