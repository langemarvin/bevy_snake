mod snake;

use bevy::{
    diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin},
    prelude::*,
    render::renderer::RenderDevice, log::{LogSettings, Level},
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
            scale_factor_override: Some(1.0),
            canvas: Some("#bevy_snake".to_string()),
            ..Default::default()
        });
        app.add_startup_system(adjust_window_size);
    }
    app.insert_resource(LogSettings {
        level: Level::DEBUG,
        filter: "wgpu=debug,bevy_render=debug".to_string(),
    });
    app.add_plugins(DefaultPlugins)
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

fn adjust_window_size(render_device: Res<RenderDevice>, mut windows: ResMut<Windows>) {
    let max_window_size = render_device.limits().max_texture_dimension_2d as f32;
    let window = windows.get_primary_mut().unwrap();
    //window.set_resolution(window.width().min(max_window_size), window.height().min(max_window_size * 0.75));
    window.set_resolution(max_window_size, max_window_size * 0.75);
    info!("Resolved max display size: {}", max_window_size);
}
