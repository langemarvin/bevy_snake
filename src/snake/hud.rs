use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    time::Virtual,
};

use super::{GameState, Scoreboard};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PickupKind {
    Apple,
    Heart,
}

#[derive(Message)]
pub(crate) struct PickupCollected {
    pub world_position: Vec3,
    pub kind: PickupKind,
}

#[derive(Resource)]
pub(crate) struct HudIcons {
    apple: Handle<Image>,
    heart: Handle<Image>,
}

#[derive(Component)]
pub(crate) struct AppleCount;
#[derive(Component)]
pub(crate) struct HeartCount;
#[derive(Component)]
pub(crate) struct FlyingPickup {
    start: Vec2,
    finish: Vec2,
    elapsed: f32,
}
#[derive(Component)]
pub(crate) struct RewindLabel;

pub(crate) fn setup_hud(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    asset_server: Res<AssetServer>,
) {
    let icons = HudIcons {
        apple: images.add(icon_image(PickupKind::Apple)),
        heart: images.add(icon_image(PickupKind::Heart)),
    };
    let font = TextFont {
        font: asset_server.load::<Font>("fonts/FiraSans-Bold.ttf").into(),
        font_size: FontSize::Px(24.0),
        ..default()
    };
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(8.0),
            top: Val::Px(7.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|panel| {
            for kind in [PickupKind::Apple, PickupKind::Heart] {
                panel
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(7.0),
                        height: Val::Px(28.0),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            ImageNode::new(if kind == PickupKind::Apple {
                                icons.apple.clone()
                            } else {
                                icons.heart.clone()
                            }),
                            Node {
                                width: Val::Px(28.0),
                                height: Val::Px(28.0),
                                ..default()
                            },
                        ));
                        let mut count = row.spawn((
                            Text::new("0"),
                            font.clone(),
                            TextColor(Color::srgb(0.95, 0.93, 1.0)),
                        ));
                        if kind == PickupKind::Apple {
                            count.insert(AppleCount);
                        } else {
                            count.insert(HeartCount);
                        }
                    });
            }
        });
    commands.insert_resource(icons);
}

pub(crate) fn update_counts(
    score: Res<Scoreboard>,
    mut apples: Single<&mut Text, (With<AppleCount>, Without<HeartCount>)>,
    mut hearts: Single<&mut Text, (With<HeartCount>, Without<AppleCount>)>,
) {
    if !score.is_changed() {
        return;
    }
    ***apples = score.score.to_string();
    ***hearts = score.hearts.to_string();
}

/// Project the real 3D apple position into Bevy's native UI coordinates.
pub(crate) fn start_pickup_flights(
    mut commands: Commands,
    mut events: MessageReader<PickupCollected>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    icons: Res<HudIcons>,
    state: Res<State<GameState>>,
) {
    let (camera, transform) = *camera;
    for event in events.read() {
        if *state.get() != GameState::InGame {
            continue;
        }
        let finish = match event.kind {
            PickupKind::Apple => Vec2::new(22.0, 21.0),
            PickupKind::Heart => Vec2::new(22.0, 53.0),
        };
        let start = camera
            .world_to_viewport(transform, event.world_position)
            .unwrap_or(finish);
        let icon = if event.kind == PickupKind::Apple {
            icons.apple.clone()
        } else {
            icons.heart.clone()
        };
        commands.spawn((
            FlyingPickup {
                start,
                finish,
                elapsed: 0.0,
            },
            ImageNode::new(icon),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(start.x - 12.0),
                top: Val::Px(start.y - 12.0),
                width: Val::Px(24.0),
                height: Val::Px(24.0),
                ..default()
            },
            GlobalZIndex(10),
        ));
    }
}

pub(crate) fn animate_pickup_flights(
    mut commands: Commands,
    time: Res<Time<Virtual>>,
    mut flights: Query<(Entity, &mut FlyingPickup, &mut Node, &mut ImageNode)>,
) {
    for (entity, mut flight, mut node, mut image) in &mut flights {
        flight.elapsed += time.delta_secs();
        let t = (flight.elapsed / 0.55).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        let center = flight.start.lerp(flight.finish, eased)
            - Vec2::Y * (std::f32::consts::PI * t).sin() * 22.0;
        let size = 25.0 - 8.0 * t;
        node.left = Val::Px(center.x - size * 0.5);
        node.top = Val::Px(center.y - size * 0.5);
        node.width = Val::Px(size);
        node.height = Val::Px(size);
        image.color = Color::srgba(1.0, 1.0, 1.0, 1.0 - t.powi(5) * 0.8);
        if t >= 1.0 {
            commands.entity(entity).despawn();
        }
    }
}

pub(crate) fn clear_flights(mut commands: Commands, flights: Query<Entity, With<FlyingPickup>>) {
    for entity in &flights {
        commands.entity(entity).despawn();
    }
}
pub(crate) fn show_rewind(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands
        .spawn((
            RewindLabel,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(68.0),
                left: Val::Percent(0.0),
                width: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            GlobalZIndex(20),
        ))
        .with_child((
            Text::new("REWIND  •  5 SEC"),
            TextFont {
                font: asset_server.load::<Font>("fonts/FiraSans-Bold.ttf").into(),
                font_size: FontSize::Px(22.0),
                ..default()
            },
            TextColor(Color::srgb(0.55, 0.90, 1.0)),
        ));
}
pub(crate) fn hide_rewind(mut commands: Commands, labels: Query<Entity, With<RewindLabel>>) {
    for entity in &labels {
        commands.entity(entity).despawn();
    }
}

/// Small Bevy-native RGBA icons, antialiased by sampling each pixel. This
/// avoids relying on the user's system emoji font or an external UI library.
fn icon_image(kind: PickupKind) -> Image {
    const SIZE: u32 = 48;
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut r = 0.0;
            let mut g = 0.0;
            let mut b = 0.0;
            let mut a = 0.0;
            for dy in [0.25, 0.75] {
                for dx in [0.25, 0.75] {
                    let p = Vec2::new(
                        (x as f32 + dx) / SIZE as f32 * 2.0 - 1.0,
                        1.0 - (y as f32 + dy) / SIZE as f32 * 2.0,
                    );
                    if let Some([cr, cg, cb]) = icon_pixel(kind, p) {
                        r += cr;
                        g += cg;
                        b += cb;
                        a += 1.0;
                    }
                }
            }
            if a > 0.0 {
                pixels.extend_from_slice(&[
                    (r / a) as u8,
                    (g / a) as u8,
                    (b / a) as u8,
                    (a * 63.75) as u8,
                ]);
            } else {
                pixels.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::all(),
    )
}
fn icon_pixel(kind: PickupKind, p: Vec2) -> Option<[f32; 3]> {
    let ell = |center: Vec2, radii: Vec2| ((p - center) / radii).length_squared() < 1.0;
    match kind {
        PickupKind::Apple => {
            if ell(Vec2::new(0.28, 0.69), Vec2::new(0.33, 0.12)) {
                return Some([71.0, 187.0, 78.0]);
            }
            if p.x.abs() < 0.075 && p.y > 0.42 && p.y < 0.82 {
                return Some([110.0, 68.0, 38.0]);
            }
            if ell(Vec2::new(-0.25, -0.13), Vec2::new(0.55, 0.60))
                || ell(Vec2::new(0.25, -0.13), Vec2::new(0.55, 0.60))
            {
                if ell(Vec2::new(-0.39, 0.12), Vec2::new(0.15, 0.22)) {
                    return Some([255.0, 150.0, 119.0]);
                }
                return Some([232.0, 52.0 + 26.0 * p.y, 43.0]);
            }
        }
        PickupKind::Heart => {
            let q = p / 0.85;
            let f = (q.x * q.x + q.y * q.y - 1.0).powi(3) - q.x * q.x * q.y.powi(3);
            if f < 0.0 {
                if ell(Vec2::new(-0.42, 0.35), Vec2::new(0.14, 0.19)) {
                    return Some([255.0, 170.0, 195.0]);
                }
                return Some([245.0, 55.0 + 25.0 * p.y, 113.0]);
            }
        }
    }
    None
}
