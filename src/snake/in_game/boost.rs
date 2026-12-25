use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use super::{
    digestion::body_radius,
    object_glow,
    planet::{OrbitClock, Terrain, GLOBE_RADIUS},
    Snake,
};

#[derive(Component)]
pub(super) struct BoostTrail {
    pub owner: Entity,
    tint: LinearRgba,
}

// Ease in/out at a fixed simulation rate. The effect is stored in each
// historical snake state, so it travels backward with the game clock.
pub(super) fn blend_boost(current: f32, accelerating: bool, dt: f32) -> f32 {
    let target = if accelerating { 1.0 } else { 0.0 };
    let value = current + (target - current) * (1.0 - (-dt * 14.0).exp());
    if (value - target).abs() < 0.004 {
        target
    } else {
        value
    }
}

pub(super) fn spawn_speed_trail(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    owner: Entity,
    color: Color,
    player: bool,
) {
    // All four streaks are one native mesh and material, not dozens of
    // particles or lights. Emission uses the existing HDR Bloom camera.
    let linear = color.to_linear();
    let max = linear.red.max(linear.green).max(linear.blue).max(0.01);
    let tint = if player {
        LinearRgba::rgb(0.10, 0.83, 1.0)
    } else {
        LinearRgba::rgb(
            0.20 + 0.80 * linear.red / max,
            0.20 + 0.80 * linear.green / max,
            0.20 + 0.80 * linear.blue / max,
        )
    };
    commands.spawn((
        BoostTrail { owner, tint },
        Mesh3d(meshes.add(empty_mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::linear_rgba(tint.red, tint.green, tint.blue, 0.0),
            emissive: LinearRgba::rgb(0.0, 0.0, 0.0),
            alpha_mode: AlphaMode::Blend,
            double_sided: true,
            cull_mode: None,
            ..default()
        })),
        Transform::default(),
        Visibility::Hidden,
        NoFrustumCulling,
        bevy::light::NotShadowCaster,
        ChildOf(owner),
    ));
}

fn empty_mesh() -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![[0.0, 0.0, 0.0], [0.001, 0.0, 0.0], [0.0, 0.0, 0.001]],
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 3])
        .with_inserted_indices(Indices::U32(vec![0, 1, 2]))
}

fn path_from_head(snake: &Snake, mut distance: f32) -> Option<(Vec3, Vec3)> {
    for element in snake.elements.iter().rev() {
        if distance <= element.length {
            return Some(element.pos((element.length - distance).max(0.0)));
        }
        distance -= element.length;
    }
    snake.elements.first().map(|e| e.pos(0.0))
}

fn speed_streak_mesh(snake: &Snake, terrain: &Terrain, elapsed: f32) -> Mesh {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    let length = snake.length();
    let span = length.min(1.40);
    let streak_length = 0.25;
    // Bright tapered ribbons sweep from head toward tail while boosting.
    for side in [-1.0, 1.0] {
        for lane in 0..2 {
            let phase =
                (elapsed * 2.6 + lane as f32 * 0.50 + if side > 0.0 { 0.17 } else { 0.0 }).fract();
            let start = phase * (span + streak_length) - streak_length;
            let begin = start.max(0.0);
            let end = (start + streak_length).min(span);
            if end <= begin {
                continue;
            }
            let base = positions.len() as u32;
            for i in 0..=7 {
                let distance = begin + (end - begin) * i as f32 / 7.0;
                let Some((n, forward)) = path_from_head(snake, distance) else {
                    continue;
                };
                let body = body_radius(snake.width, distance, length, &snake.digesting);
                let lateral = body + 0.075 + lane as f32 * 0.04;
                let offset = n.cross(forward) * (side * lateral);
                let direction = (n * GLOBE_RADIUS + offset).normalize();
                let (ground, up, along) = terrain.frame(
                    direction,
                    (forward - direction * direction.dot(forward)).normalize(),
                );
                let across = up.cross(along);
                let t = ((distance - start) / streak_length).clamp(0.0, 1.0);
                let width = 0.016 * (std::f32::consts::PI * t).sin().max(0.02) * snake.boost;
                let p = ground + up * (0.035 + body * 0.6);
                positions.push((p - across * width).to_array());
                positions.push((p + across * width).to_array());
                normals.push(up.to_array());
                normals.push(up.to_array());
                if i > 0 {
                    let k = base + i * 2;
                    indices.extend_from_slice(&[k - 2, k - 1, k, k - 1, k + 1, k]);
                }
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(indices))
}

pub(super) fn update_boost_fx(
    terrain: Res<Terrain>,
    orbit: Res<OrbitClock>,
    snakes: Query<(&Snake, &MeshMaterial3d<StandardMaterial>)>,
    mut trails: Query<(
        &BoostTrail,
        &Mesh3d,
        &MeshMaterial3d<StandardMaterial>,
        &mut Visibility,
    )>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (trail, mesh, material, mut visibility) in &mut trails {
        let Ok((snake, body)) = snakes.get(trail.owner) else {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
            continue;
        };
        let boost = snake.boost;
        if let Some(mut mat) = materials.get_mut(&body.0) {
            let glow = object_glow(mat.base_color);
            let emission = LinearRgba::rgb(
                glow.red + trail.tint.red * boost,
                glow.green + trail.tint.green * boost,
                glow.blue + trail.tint.blue * boost,
            );
            if mat.emissive != emission {
                mat.emissive = emission;
            }
        }
        if boost < 0.005 {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
            continue;
        }
        if *visibility != Visibility::Visible {
            *visibility = Visibility::Visible;
        }
        if let Some(mut asset) = meshes.get_mut(&mesh.0) {
            *asset = speed_streak_mesh(snake, &terrain, orbit.elapsed);
        }
        if let Some(mut mat) = materials.get_mut(&material.0) {
            mat.base_color = Color::linear_rgba(
                trail.tint.red,
                trail.tint.green,
                trail.tint.blue,
                boost * 0.90,
            );
            mat.emissive = LinearRgba::rgb(
                trail.tint.red * 4.0 * boost,
                trail.tint.green * 4.0 * boost,
                trail.tint.blue * 4.0 * boost,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boost_fades_in_and_out() {
        let mut value = 0.0;
        for _ in 0..20 {
            value = blend_boost(value, true, 1.0 / 60.0);
        }
        assert!(value > 0.96 && value <= 1.0);
        let fading = blend_boost(value, false, 1.0 / 60.0);
        assert!(fading > 0.0 && fading < value);
        for _ in 0..40 {
            value = blend_boost(value, false, 1.0 / 60.0);
        }
        assert_eq!(value, 0.0);
    }
}
