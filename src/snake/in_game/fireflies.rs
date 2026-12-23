use bevy::{prelude::*, time::Virtual};
use rand::{rngs::StdRng, Rng, SeedableRng};

use super::{
    death::DyingSnake,
    planet::{advance, random_normal, sun_direction, tangent, GLOBE_RADIUS},
    Snake,
};

#[derive(Component)]
pub(super) struct Firefly {
    normal: Vec3,
    phase: f32,
    companion: Option<usize>,
}

pub(super) fn spawn_fireflies(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let sphere = meshes.add(Sphere::new(1.0));
    let core = materials.add(StandardMaterial {
        base_color: Color::srgb(0.9, 1.0, 0.55),
        emissive: LinearRgba::rgb(8.0, 14.0, 2.5),
        ..default()
    });
    let shimmer = materials.add(StandardMaterial {
        base_color: Color::srgba(0.65, 1.0, 0.28, 0.12),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let mut rng = StdRng::seed_from_u64(0xf17ef11e);
    // Decorative distant fireflies live only on the night hemisphere.
    let mut ambient = 0;
    while ambient < 42 {
        let n = random_normal(&mut rng);
        if n.dot(sun_direction()) > -0.08 {
            continue;
        }
        let phase = rng.gen_range(0.0..std::f32::consts::TAU);
        spawn_one(&mut commands, &sphere, &core, &shimmer, n, phase, None);
        ambient += 1;
    }
    // Two nearby fireflies provide the actual small pools of playable
    // light. The rest are glow-only, keeping WebGL lighting inexpensive.
    for slot in 0..2 {
        spawn_one(
            &mut commands,
            &sphere,
            &core,
            &shimmer,
            Vec3::Z,
            slot as f32 * 2.4,
            Some(slot),
        );
    }
}

fn spawn_one(
    commands: &mut Commands,
    sphere: &Handle<Mesh>,
    core: &Handle<StandardMaterial>,
    shimmer: &Handle<StandardMaterial>,
    normal: Vec3,
    phase: f32,
    companion: Option<usize>,
) {
    let mut fly = commands.spawn((
        Firefly {
            normal,
            phase,
            companion,
        },
        Transform::from_translation(normal * (GLOBE_RADIUS + 0.12)),
        if companion.is_some() {
            Visibility::Hidden
        } else {
            Visibility::default()
        },
    ));
    if companion.is_some() {
        fly.insert(PointLight {
            color: Color::srgb(0.74, 1.0, 0.39),
            intensity: 0.0,
            range: 1.15,
            radius: 0.035,
            shadow_maps_enabled: false,
            ..default()
        });
    }
    fly.with_children(|fly| {
        fly.spawn((
            Mesh3d(sphere.clone()),
            MeshMaterial3d(core.clone()),
            Transform::from_scale(Vec3::splat(0.017)),
            bevy::light::NotShadowCaster,
        ));
        fly.spawn((
            Mesh3d(sphere.clone()),
            MeshMaterial3d(shimmer.clone()),
            Transform::from_scale(Vec3::splat(0.047)),
            bevy::light::NotShadowCaster,
        ));
    });
}

pub(super) fn animate_fireflies(
    time: Res<Time<Virtual>>,
    snakes: Query<&Snake>,
    dying: Query<&DyingSnake>,
    mut flies: Query<(
        &Firefly,
        &mut Transform,
        &mut Visibility,
        Option<&mut PointLight>,
    )>,
) {
    let player = snakes
        .iter()
        .find(|s| s.bot.is_none())
        .or_else(|| {
            dying
                .iter()
                .find(|d| d.snake.bot.is_none())
                .map(|d| &d.snake)
        })
        .and_then(|s| s.elements.last())
        .map(|last| last.pos(last.length));
    let t = time.elapsed_secs();

    for (fly, mut transform, mut visibility, light) in &mut flies {
        let pulse = 0.75 + 0.25 * (t * 3.2 + fly.phase).sin();
        let n = if let Some(slot) = fly.companion {
            let Some((head, heading)) = player else {
                *visibility = Visibility::Hidden;
                if let Some(mut light) = light {
                    light.intensity = 0.0;
                }
                continue;
            };
            let night = ((0.04 - head.dot(sun_direction())) / 0.30).clamp(0.0, 1.0);
            *visibility = if night > 0.02 {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            if let Some(mut light) = light {
                light.intensity = night * (110.0 + 65.0 * pulse);
            }
            let (ahead, forward) = advance(
                head,
                heading,
                0.0,
                0.38 + 0.13 * (t * 1.1 + fly.phase).sin(),
            );
            let side = ahead.cross(forward) * if slot == 0 { -1.0 } else { 1.0 };
            advance(ahead, side, 0.0, 0.38 + 0.10 * (t * 1.7 + fly.phase).cos()).0
        } else {
            // Fixed stars drift gently in their local tangent frame.
            advance(
                fly.normal,
                tangent(fly.normal),
                0.0,
                0.055 * (t * 0.8 + fly.phase).sin(),
            )
            .0
        };
        let altitude = 0.13 + 0.045 * (t * 2.1 + fly.phase).sin();
        transform.translation = n * (GLOBE_RADIUS + altitude);
        transform.scale = Vec3::splat(pulse);
    }
}
