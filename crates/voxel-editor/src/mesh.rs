//! Geometry for the viewport: voxel surfaces and line guides.

use voxel_core::{
    exposed_faces, IVec3, MvRotation, Palette, Quad, VoxelModel, CUBE_FACES, QUAD_INDICES,
};

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}

impl Vertex {
    pub fn as_bytes(vertices: &[Vertex]) -> &[u8] {
        // SAFETY: `Vertex` is `repr(C)` and made of nine `f32`s, so it has no
        // padding and every byte of the slice is initialised.
        unsafe {
            std::slice::from_raw_parts(
                vertices.as_ptr() as *const u8,
                std::mem::size_of_val(vertices),
            )
        }
    }
}

#[derive(Clone, Default)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshData {
    fn push_quad(&mut self, corners: [[f32; 3]; 4], normal: [f32; 3], color: [f32; 3]) {
        let start = self.vertices.len() as u32;
        self.vertices
            .extend(corners.map(|pos| Vertex { pos, normal, color }));
        self.indices.extend(QUAD_INDICES.map(|i| start + i));
    }
}

pub fn rgb(palette: &Palette, index: u8) -> [f32; 3] {
    let c = palette.get(index);
    [c.r, c.g, c.b].map(|v| f32::from(v) / 255.0)
}

/// The visible faces of every placed model.
pub fn build_mesh(instances: &[(&VoxelModel, IVec3, MvRotation)], palette: &Palette) -> MeshData {
    let mut mesh = MeshData::default();
    let quads = instances
        .iter()
        .flat_map(|&(model, t, r)| exposed_faces(model, t, r));
    for Quad {
        color,
        normal,
        corners,
    } in quads
    {
        mesh.push_quad(corners, normal, rgb(palette, color));
    }
    mesh
}

/// A cell shrunk by `inset` on every side, to avoid z-fighting.
fn inset_box(cell: IVec3, inset: f32) -> ([f32; 3], [f32; 3]) {
    let base = cell.to_f32();
    (base.map(|v| v + inset), base.map(|v| v + 1.0 - inset))
}

/// Solid ghost cube (slightly inset) for the translucent overlay.
pub fn build_ghost_cube_mesh(cell: IVec3, color: [f32; 3], inset: f32) -> MeshData {
    let (lo, hi) = inset_box(cell, inset);
    let mut mesh = MeshData::default();
    for face in CUBE_FACES {
        let corners = face
            .corners
            .map(|c| std::array::from_fn(|i| if c[i] == 0 { lo[i] } else { hi[i] }));
        mesh.push_quad(corners, face.normal.map(|n| n as f32), color);
    }
    mesh
}

/// The twelve edges of a box, as line segment endpoints.
pub fn build_box_lines(lo: [f32; 3], hi: [f32; 3]) -> Vec<[f32; 3]> {
    const EDGES: [(usize, usize); 12] = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    let ring = |z: f32| {
        [
            [lo[0], lo[1], z],
            [hi[0], lo[1], z],
            [hi[0], hi[1], z],
            [lo[0], hi[1], z],
        ]
    };
    let corners = [ring(lo[2]), ring(hi[2])].concat();
    EDGES
        .iter()
        .flat_map(|&(a, b)| [corners[a], corners[b]])
        .collect()
}

pub fn build_wire_cube(cell: IVec3, inset: f32) -> Vec<[f32; 3]> {
    let (lo, hi) = inset_box(cell, inset);
    build_box_lines(lo, hi)
}

/// Ground grid on Z = 0 covering [0,sx] × [0,sy]: (minor lines, every `major`th line).
pub fn build_ground_grid(sx: u32, sy: u32, major: u32) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let major = major.max(1);
    let along_y = (0..=sx).map(|x| (x, [[x as f32, 0.0, 0.0], [x as f32, sy as f32, 0.0]]));
    let along_x = (0..=sy).map(|y| (y, [[0.0, y as f32, 0.0], [sx as f32, y as f32, 0.0]]));
    let (majors, minor): (Vec<_>, Vec<_>) =
        along_y.chain(along_x).partition(|(i, _)| i % major == 0);
    let points =
        |lines: Vec<(u32, [[f32; 3]; 2])>| lines.into_iter().flat_map(|(_, line)| line).collect();
    (points(minor), points(majors))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voxel_has_six_quads_in_its_palette_color() {
        let mut model = VoxelModel::new(2, 2, 2).unwrap();
        model.set(0, 0, 0, 1).unwrap();
        let palette = Palette::default();

        let mesh = build_mesh(&[(&model, IVec3::ZERO, MvRotation::IDENTITY)], &palette);

        assert_eq!(mesh.vertices.len(), 24);
        assert_eq!(mesh.indices.len(), 36);
        assert_eq!(mesh.vertices[0].color, rgb(&palette, 1));
        assert_eq!(Vertex::as_bytes(&mesh.vertices).len(), 24 * 36);
    }

    #[test]
    fn ghost_and_wire_cubes_are_inset() {
        let cell = IVec3::new(1, 2, 3);

        let ghost = build_ghost_cube_mesh(cell, [1.0; 3], 0.25);
        let wire = build_wire_cube(cell, 0.25);

        assert_eq!(ghost.indices.len(), 36);
        assert_eq!(wire.len(), 24);
        assert_eq!(wire[0], [1.25, 2.25, 3.25]);
    }

    #[test]
    fn every_eighth_grid_line_is_major() {
        let (minor, major) = build_ground_grid(16, 8, 8);

        assert_eq!(major.len(), (3 + 2) * 2);
        assert_eq!(minor.len(), (14 + 7) * 2);
    }
}
