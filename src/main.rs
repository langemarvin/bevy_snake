mod snake;

use bevy::{
    diagnostic::{LogDiagnosticsPlugin},
    prelude::*, log::{LogSettings, Level},
};
use snake::{setup, update_meshes, move_snakes, MoveSnakesLabel};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugin(LogDiagnosticsPlugin::default())
        //.add_plugin(FrameTimeDiagnosticsPlugin::default())
        .insert_resource(LogSettings {
            level: Level::TRACE,
            filter: "wgpu=trace".to_string(),
        })
        .insert_resource(Msaa {
            samples: 4
        })
        .add_startup_system(setup)
        .add_system(move_snakes.label(MoveSnakesLabel))
        .add_system(update_meshes.after(MoveSnakesLabel))
        .add_system(bevy::input::system::exit_on_esc_system)
        .run();
}
