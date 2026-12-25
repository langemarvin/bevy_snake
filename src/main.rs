mod snake;

#[cfg(target_arch = "wasm32")]
use bevy::window::WindowResolution;
use bevy::{prelude::*, render::renderer::RenderDevice, window::PrimaryWindow};
use snake::{
    game_over::GameOverPlugin, handle_core_input, hud, in_game::InGamePlugin, pause::PausePlugin,
    setup, GameState, Scoreboard,
};

fn main() {
    let mut app = App::new();
    #[cfg(target_arch = "wasm32")]
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            resolution: WindowResolution::default().with_scale_factor_override(1.),
            canvas: Some("#bevy_snake".to_string()),
            fit_canvas_to_parent: true,
            ..default()
        }),
        ..default()
    }));
    #[cfg(not(target_arch = "wasm32"))]
    app.add_plugins(DefaultPlugins);
    app.add_plugins((InGamePlugin, PausePlugin, GameOverPlugin))
        .init_resource::<Scoreboard>()
        .add_message::<hud::PickupCollected>()
        .add_systems(Startup, (setup, adjust_window_size, hud::setup_hud))
        .add_systems(Update, handle_touch_start)
        .add_systems(
            PostUpdate,
            (
                hud::update_counts,
                hud::start_pickup_flights,
                hud::animate_pickup_flights,
            )
                .chain()
                .after(bevy::transform::TransformSystems::Propagate),
        )
        .add_systems(
            OnEnter(GameState::Rewinding),
            (hud::clear_flights, hud::show_rewind),
        )
        .add_systems(OnExit(GameState::Rewinding), hud::hide_rewind)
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

// Phones do not have a Space key: a tap starts or resumes a round.
// Steering reads the actual touch positions in the fixed game update.
fn handle_touch_start(
    touches: Res<Touches>,
    state: Res<State<GameState>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if matches!(*state.get(), GameState::Pause | GameState::GameOver)
        && touches.iter_just_pressed().next().is_some()
    {
        next_state.set(GameState::InGame);
    }
}
