use std::f32::consts::PI;

use bevy::{
    prelude::{Assets, Mesh, Query, ResMut},
    render::mesh::{Indices, VertexAttributeValues},
};

use super::Snake;

pub fn update_meshes(mut meshes: ResMut<Assets<Mesh>>, snakes_query: Query<&Snake>) {
    for snake in snakes_query.iter() {
        let width = snake.width;
        let mesh = meshes.get_mut(&snake.body_mesh).unwrap();
        let previous_len = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .map(VertexAttributeValues::len)
            .unwrap_or(100);
        let mut positions: Vec<[f32; 3]> = Vec::with_capacity(previous_len);
        // Tale
        {
            if let Some(tale) = snake.elements.first() {
                let (x, y, dir) = tale.pos(0.);
                for i in 0..6 {
                    let radians = (5 - i) as f32 * 0.1 * PI;
                    let dir1 = dir - radians;
                    let dir2 = dir + radians;
                    let (x1, y1, x2, y2) = (
                        x + width * (dir1 - PI * 0.5).cos(),
                        y + width * (dir1 - PI * 0.5).sin(),
                        x + width * (dir2 + PI * 0.5).cos(),
                        y + width * (dir2 + PI * 0.5).sin(),
                    );
                    positions.push([x1, y1, 0.]);
                    positions.push([x2, y2, 0.]);
                }
            }
        }
        // Body
        {
            let mut pos = 0f32;
            for elem in snake.elements.iter() {
                if elem.curvature == 0. {
                    pos = 0.;
                } else {
                    while pos < elem.length {
                        let (x, y, dir) = elem.pos(pos);
                        let (x1, y1, x2, y2) = (
                            x + width * (dir - PI * 0.5).cos(),
                            y + width * (dir - PI * 0.5).sin(),
                            x + width * (dir + PI * 0.5).cos(),
                            y + width * (dir + PI * 0.5).sin(),
                        );
                        positions.push([x1, y1, 0.]);
                        positions.push([x2, y2, 0.]);
                        pos += 0.05;
                    }
                    pos -= elem.length;
                }
            }
        }
        // Head
        {
            if let Some(head) = snake.elements.last() {
                let (x, y, dir) = head.pos(head.length);
                let dir = dir - PI;
                for i in 0..6 {
                    let radians = i as f32 * 0.1 * PI;
                    let dir1 = dir + radians;
                    let dir2 = dir - radians;
                    let (x1, y1, x2, y2) = (
                        x + width * (dir1 + PI * 0.5).cos(),
                        y + width * (dir1 + PI * 0.5).sin(),
                        x + width * (dir2 - PI * 0.5).cos(),
                        y + width * (dir2 - PI * 0.5).sin(),
                    );
                    positions.push([x1, y1, 0.]);
                    positions.push([x2, y2, 0.]);
                }
            }
        }
        // Generate normals, uvs and temporal indices
        let normals = vec![[0f32, 0f32, 1f32]; positions.len()];
        let uvs = vec![[1f32, 1f32]; positions.len()];
        let mut indices = Vec::with_capacity(positions.len() * 3);
        for i in 1..(positions.len() - 1) as u32 {
            //indices.push(i - 2);
            //indices.push(i - 1);
            indices.push(i);
        }
        // Update mesh
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        mesh.set_indices(Some(Indices::U32(indices)));
    }
}
