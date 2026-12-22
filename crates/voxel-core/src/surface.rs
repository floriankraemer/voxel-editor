//! Face-culled surface of a voxel volume, shared by the renderer and the exporters.

use crate::{ColorIndex, IVec3, MvRotation, VoxelModel};

/// One side of a unit cube: its outward normal and its corners in winding order.
pub struct CubeFace {
    pub normal: [i32; 3],
    pub corners: [[u8; 3]; 4],
}

const fn face(normal: [i32; 3], corners: [[u8; 3]; 4]) -> CubeFace {
    CubeFace { normal, corners }
}

pub const CUBE_FACES: [CubeFace; 6] = [
    face([1, 0, 0], [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]]),
    face([-1, 0, 0], [[0, 0, 1], [0, 1, 1], [0, 1, 0], [0, 0, 0]]),
    face([0, 1, 0], [[0, 1, 0], [0, 1, 1], [1, 1, 1], [1, 1, 0]]),
    face([0, -1, 0], [[1, 0, 0], [1, 0, 1], [0, 0, 1], [0, 0, 0]]),
    face([0, 0, 1], [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]]),
    face([0, 0, -1], [[0, 1, 0], [1, 1, 0], [1, 0, 0], [0, 0, 0]]),
];

/// Two triangles covering the four corners of a quad.
pub const QUAD_INDICES: [u32; 6] = [0, 1, 2, 0, 2, 3];

/// A visible voxel face, already rotated and translated into place.
#[derive(Debug, Clone, Copy)]
pub struct Quad {
    pub color: ColorIndex,
    pub normal: [f32; 3],
    pub corners: [[f32; 3]; 4],
}

pub fn exposed_faces(
    model: &VoxelModel,
    translation: IVec3,
    rotation: MvRotation,
) -> impl Iterator<Item = Quad> + '_ {
    model.cells().flat_map(move |cell| {
        let color = model.get_or_empty(cell.x, cell.y, cell.z);
        CUBE_FACES
            .iter()
            .filter(move |f| color != 0 && !is_hidden(model, cell, f))
            .map(move |f| place(f, cell, color, translation, rotation))
    })
}

fn is_hidden(model: &VoxelModel, cell: IVec3, face: &CubeFace) -> bool {
    let [dx, dy, dz] = face.normal;
    model.get_or_empty(cell.x + dx, cell.y + dy, cell.z + dz) != 0
}

fn place(
    face: &CubeFace,
    cell: IVec3,
    color: ColorIndex,
    translation: IVec3,
    rotation: MvRotation,
) -> Quad {
    let origin = (rotation.rotate_vec(cell) + translation).to_f32();
    let [nx, ny, nz] = face.normal;
    Quad {
        color,
        normal: rotation.rotate_vec(IVec3::new(nx, ny, nz)).to_f32(),
        corners: face.corners.map(|corner| {
            let offset = rotation.rotate(corner.map(f32::from));
            std::array::from_fn(|i| origin[i] + offset[i])
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faces_of(model: &VoxelModel) -> Vec<Quad> {
        exposed_faces(model, IVec3::ZERO, MvRotation::IDENTITY).collect()
    }

    #[test]
    fn faces_between_neighbours_are_culled() {
        let mut model = VoxelModel::new(4, 4, 4).unwrap();
        model.set(1, 1, 1, 3).unwrap();
        assert_eq!(faces_of(&model).len(), 6);

        model.set(2, 1, 1, 3).unwrap();

        assert_eq!(faces_of(&model).len(), 10);
    }

    #[test]
    fn quads_are_translated_into_place() {
        let mut model = VoxelModel::new(1, 1, 1).unwrap();
        model.set(0, 0, 0, 7).unwrap();

        let right = exposed_faces(&model, IVec3::new(10, 0, 0), MvRotation::IDENTITY)
            .next()
            .unwrap();

        assert_eq!(right.color, 7);
        assert_eq!(right.normal, [1.0, 0.0, 0.0]);
        assert_eq!(right.corners[0], [11.0, 0.0, 0.0]);
    }
}
