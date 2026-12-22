//! Face-culled voxel mesh in MagicaVoxel space, then converted to glTF Y-up.

use voxel_core::{exposed_faces, IVec3, MvRotation, Palette, Quad, VoxelModel, QUAD_INDICES};

#[derive(Default)]
pub struct CpuMesh {
    pub name: String,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    pub translation: [f32; 3],
}

impl CpuMesh {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    fn push(&mut self, quad: &Quad, color: [f32; 4]) {
        let start = self.positions.len() as u32;
        self.positions.extend(quad.corners.map(z_up_to_y_up));
        self.normals.extend([z_up_to_y_up(quad.normal); 4]);
        self.colors.extend([color; 4]);
        self.indices.extend(QUAD_INDICES.map(|i| start + i));
    }
}

/// MagicaVoxel Z-up, Y-forward → glTF/Godot Y-up, -Z-forward.
pub fn z_up_to_y_up(p: [f32; 3]) -> [f32; 3] {
    [p[0], p[2], -p[1]]
}

pub fn build_local_mesh(
    name: impl Into<String>,
    model: &VoxelModel,
    palette: &Palette,
    translation: IVec3,
    rotation: MvRotation,
) -> CpuMesh {
    let mut mesh = CpuMesh {
        name: name.into(),
        translation: z_up_to_y_up(translation.to_f32()),
        ..CpuMesh::default()
    };
    for quad in exposed_faces(model, IVec3::ZERO, rotation) {
        mesh.push(&quad, palette.get(quad.color).to_egui_rgba());
    }
    mesh
}
