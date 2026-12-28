//! Static ambient occlusion in each articulated part's own coordinate system.
use bevy::{
    mesh::{Indices, VertexAttributeValues},
    prelude::*,
};

const SIZE: usize = 64;

fn cell(p: Vec3) -> usize {
    (p.y as u32 * SIZE as u32 + p.x as u32) as usize
}

fn rasterize(depth: &mut [Vec2], screen: &[Vec3], triangles: &Indices) {
    depth.fill(Vec2::splat(f32::NEG_INFINITY));
    // Rivets and narrow bevels already have dense vertex coverage.
    for &p in screen {
        let range = &mut depth[cell(p)];
        *range = range.max(vec2(p.z, -p.z));
    }
    let mut indices = triangles.iter();
    while let Some(i) = indices.next() {
        let a = screen[i];
        let b = screen[indices.next().unwrap()];
        let c = screen[indices.next().unwrap()];
        if (b - a).xy().perp_dot((c - a).xy()).abs() < 3. {
            continue;
        }
        let extent = a.max(b).max(c) - a.min(b).min(c);
        let n = extent.x.max(extent.y) as u32 + 1;
        let u = (b - a) / n as f32;
        let v = (c - a) / n as f32;
        for j in 0..=n {
            let row = a + u * j as f32;
            for k in 0..=n - j {
                let p = row + v * k as f32;
                let range = &mut depth[cell(p)];
                *range = range.max(vec2(p.z, -p.z));
            }
        }
    }
}

pub(super) fn shade(mesh: &mut Mesh) {
    let points = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let normals = mesh
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .unwrap()
        .as_float3()
        .unwrap();
    let VertexAttributeValues::Float32x2(finishes) = mesh.attribute(Mesh::ATTRIBUTE_UV_1).unwrap()
    else {
        unreachable!("field models carry surface finishes")
    };
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for &p in points {
        lo = lo.min(Vec3::from(p));
        hi = hi.max(Vec3::from(p));
    }
    let center = (hi + lo) * 0.5;
    let scale = (SIZE - 1) as f32 / (hi - lo).length().max(f32::EPSILON);
    let mut light = vec![Vec2::ZERO; points.len()];
    let mut screen = Vec::with_capacity(points.len());
    let mut depth = vec![Vec2::ZERO; SIZE * SIZE];
    let triangles = mesh.indices().unwrap();
    // The nearest and farthest depths serve opposite views of the same part.
    for view in [
        Vec3::X,
        Vec3::Y,
        Vec3::Z,
        Vec3::ONE,
        vec3(1., 1., -1.),
        vec3(-1., 1., 1.),
        vec3(-1., 1., -1.),
    ] {
        let dir = view.normalize();
        let project = Mat3::from_quat(Quat::from_rotation_arc(dir, Vec3::Z)) * scale;
        screen.clear();
        screen.extend(
            points
                .iter()
                .map(|&p| project * (Vec3::from(p) - center) + Vec3::splat(SIZE as f32 * 0.5)),
        );
        rasterize(&mut depth, &screen, triangles);
        for ((&p, &normal), sum) in screen.iter().zip(normals).zip(&mut light) {
            let facing = Vec3::from(normal).dot(dir);
            let z = depth[cell(p)];
            let cover = if facing > 0. { z.x - p.z } else { z.y + p.z };
            // Measure along the surface normal and allow one pixel diagonal
            // of error. A grazing view can exaggerate tiny depth differences.
            let weight = facing.abs();
            let separation = cover * weight - std::f32::consts::SQRT_2;
            // Fade distant occluders between 20% and 70% of the part's span.
            let proximity = (1.4 - cover * (2. / SIZE as f32)).clamp(0., 1.);
            sum.x += weight * separation.clamp(0., 1.) * proximity;
            sum.y += weight;
        }
    }
    for (sum, finish) in light.iter_mut().zip(finishes) {
        if finish[0] == 4. {
            sum.x = 0.;
        }
    }
    let VertexAttributeValues::Float32x4(colours) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR).unwrap()
    else {
        unreachable!()
    };
    for (rgb, blocked) in colours.iter_mut().zip(light) {
        let shade = 1. - 0.65 * (blocked.x / blocked.y.max(0.01));
        for channel in &mut rgb[..3] {
            *channel *= shade;
        }
    }
}

#[test]
fn overhang_shades_only_recessed_paint_and_keeps_the_edge_mask() {
    let mut mesh = Mesh::from(Cuboid::new(0.6, 0.1, 0.6));
    let mut roof = Mesh::from(Cuboid::new(1., 0.1, 1.));
    roof.transform_by(Transform::from_xyz(0., 0.17, 0.));
    mesh.merge(&roof).unwrap();
    let count = mesh.count_vertices();
    let mut finishes = vec![[0.; 2]; count];
    let normals = mesh
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .unwrap()
        .as_float3()
        .unwrap();
    let lamp = normals.iter().position(|n| n[1] > 0.99).unwrap();
    finishes[lamp][0] = 4.;
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, finishes);
    let paint = [1., 0.5, 0.25, 0.6];
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![paint; count]);

    shade(&mut mesh);

    let normals = mesh
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .unwrap()
        .as_float3()
        .unwrap();
    let VertexAttributeValues::Float32x4(colours) = mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
    else {
        unreachable!()
    };
    assert_eq!(colours[lamp], paint);
    for (i, (n, &[r, g, b, edge])) in normals.iter().zip(colours).enumerate() {
        assert_eq!([g, b, edge], [r * 0.5, r * 0.25, paint[3]]);
        assert!((0.35..=1.).contains(&r));
        if n[1] > 0.99 && i != lamp {
            if i < count / 2 {
                assert!(r < 0.85, "shelf {r}");
            } else {
                assert_eq!(r, 1., "roof");
            }
        }
    }
}

#[test]
fn an_isolated_angled_plate_keeps_its_silhouette_bright() {
    let mut mesh = Mesh::from(Cuboid::new(1., 0.025, 0.22));
    mesh.transform_by(Transform::from_rotation(Quat::from_euler(
        EulerRot::XYZ,
        0.22,
        -0.64,
        0.43,
    )));
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.; 2]; mesh.count_vertices()]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.; 4]; mesh.count_vertices()]);
    shade(&mut mesh);
    let VertexAttributeValues::Float32x4(colours) = mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
    else {
        unreachable!()
    };
    assert!(colours.iter().all(|&rgba| rgba == [1.; 4]));
}
