mod snake;

use bevy::{
    diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin},
    prelude::*,
    render::renderer::RenderDevice,
};
use snake::{
    game_over::GameOverPlugin, handle_core_input, in_game::InGamePlugin, pause::PausePlugin, setup,
    update_scoreboard_text, GameState, Scoreboard,
};

fn main() {
    let mut app = App::new();
    #[cfg(target_arch = "wasm32")]
    {
        app.insert_resource(WindowDescriptor {
            // NOTE: Prevent canvas size change on zomm to avoid texture creation out of device limits
            decorations: false,
            scale_factor_override: Some(1.0),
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
        .add_plugin(GameOverPlugin);

    #[cfg(target_arch = "wasm32")]
    maximize_window_size(&mut app.world);

    app.run();
}

fn maximize_window_size(world: &mut World) {
    let max_window_size = {
        let render_device = world.get_resource::<RenderDevice>().unwrap();
        render_device.limits().max_texture_dimension_2d as f32
    };
    let mut windows = world.get_resource_mut::<Windows>().unwrap();
    let window = windows.get_primary_mut().unwrap();
    window.set_resolution(max_window_size, max_window_size * 0.75);
    info!("Resolved max display size: {}", max_window_size);
}
