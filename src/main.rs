mod snake;

use bevy::{
    diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin},
    prelude::*,
    render::{renderer::RenderDevice, RenderApp, RenderStage}, log::{LogSettings, Level}, input::{keyboard::KeyboardInput, ButtonState}, window::WindowResized, pbr::wireframe::WireframePlugin,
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
    }
    app.insert_resource(LogSettings {
        level: Level::INFO,
        filter: "wgpu=warn".to_string(),
    });
    app.add_plugins(DefaultPlugins)
        .init_resource::<Scoreboard>()
        .add_startup_system(setup)
        .add_startup_system(adjust_window_size)
        .add_system_to_stage(CoreStage::PreUpdate, handle_touch_input)
        .add_system_to_stage(CoreStage::PostUpdate, update_scoreboard_text)
        .add_system(handle_core_input)
        //.add_system(adjust_window_size)
        // State 'Playing'
        .add_state(GameState::Pause)
        .add_plugin(InGamePlugin)
        // State 'Paused'
        .add_plugin(PausePlugin)
        // State 'GameOver'
        .add_plugin(GameOverPlugin);
    app.sub_app_mut(RenderApp);

    app.run();
}

fn adjust_window_size(render_device: Res<RenderDevice>, mut windows: ResMut<Windows>) {
    let max_window_size = render_device.limits().max_texture_dimension_2d as f32;
    let window = windows.get_primary_mut().unwrap();
    window.set_resolution(window.width().min(max_window_size), window.height().min(max_window_size * 0.75));
    //window.set_resolution(max_window_size, max_window_size * 0.75);
    info!("Resolved max display size: {}", max_window_size);
}


/*fn adjust_window_size(render_device: Res<RenderDevice>, mut events: ResMut<Events<WindowResized>>, mut windows: ResMut<Windows>) {
    let max_window_size = render_device.limits().max_texture_dimension_2d as f32;
    let raw_events: Vec<WindowResized> = events.drain().collect();
    for event in raw_events.iter() {
        if let Some(window) = windows.get_mut(event.id) {
            let width = event.width.min(max_window_size);
            let height = event.height.min(max_window_size * 0.75);
            window.set_resolution(width, height);
            events.send(WindowResized { id: event.id, width, height });
            info!("Resolved max display size: {}", max_window_size);
        }
    }
    //let window = windows.get_primary_mut().unwrap();
    //window.set_resolution(window.width().min(max_window_size), window.height().min(max_window_size * 0.75));
    //window.set_resolution(max_window_size, max_window_size * 0.75);
    //info!("Resolved max display size: {}", max_window_size);
}*/

fn handle_touch_input(windows: Res<Windows>, touches: Res<Touches>, mut inputs: ResMut<Input<KeyCode>>) {
    if let Some(window) = windows.get_primary() {
        let touch_x_threshold = window.width() / 2.;
        if let Some(touch) = touches.iter().next() {
            if touch.position().x > touch_x_threshold {
                inputs.press(KeyCode::Right);
                //events.send(KeyboardInput { scan_code: KeyCode::Right as u32, key_code: Some(KeyCode::Right), state: ElementState::Pressed })
            } else {
                inputs.press(KeyCode::Left);
            }
        }
    }
}
