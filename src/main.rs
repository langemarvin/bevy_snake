mod snake;

#[cfg(target_arch = "wasm32")]
use bevy::window::WindowResolution;
use bevy::{prelude::*, render::renderer::RenderDevice, window::PrimaryWindow};
use snake::{
    game_over::GameOverPlugin, handle_core_input, in_game::InGamePlugin, pause::PausePlugin, setup,
    update_scoreboard_text, GameState, Scoreboard,
};

fn main() {
    let mut app = App::new();
    #[cfg(target_arch = "wasm32")]
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            resolution: WindowResolution::default().with_scale_factor_override(1.),
            canvas: Some("#bevy_snake".to_string()),
            ..default()
        }),
        ..default()
    }));
    #[cfg(not(target_arch = "wasm32"))]
    app.add_plugins(DefaultPlugins);
    app.add_plugins((InGamePlugin, PausePlugin, GameOverPlugin))
        .init_resource::<Scoreboard>()
        .add_systems(Startup, (setup, adjust_window_size))
        .add_systems(PreUpdate, handle_touch_input)
        .add_systems(PostUpdate, update_scoreboard_text)
        .add_systems(Update, handle_core_input)
        .init_state::<GameState>();
    app.run();
}

fn adjust_window_size(
    render_device: Res<RenderDevice>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
) {
    let max_window_size = render_device.limits().max_texture_dimension_2d as f32;
    let width = window.width().min(max_window_size);
    let height = window.height().min(max_window_size * 0.75);
    window.resolution.set(width, height);
    info!("Resolved max display size: {}", max_window_size);
}

fn handle_touch_input(
    window: Single<&Window, With<PrimaryWindow>>,
    touches: Res<Touches>,
    mut inputs: ResMut<ButtonInput<KeyCode>>,
) {
    let touch_x_threshold = window.width() / 2.;
    if let Some(touch) = touches.iter().next() {
        if touch.position().x > touch_x_threshold {
            inputs.press(KeyCode::ArrowRight);
        } else {
            inputs.press(KeyCode::ArrowLeft);
        }
    }
}
