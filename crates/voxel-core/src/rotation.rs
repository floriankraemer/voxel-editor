use crate::IVec3;
use serde::{Deserialize, Serialize};

type Matrix = [[i32; 3]; 3];

const IDENTITY_MATRIX: Matrix = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];

/// MagicaVoxel packed rotation (single byte) + helpers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MvRotation(pub u8);

impl MvRotation {
    pub const IDENTITY: Self = Self(0);

    /// Decode to row-major 3×3 with entries in {-1,0,1}.
    ///
    /// Bits 0-1 and 2-3 name the non-zero column of rows 0 and 1, row 2 takes
    /// the leftover column, and bits 4-6 are the row signs. A byte that names
    /// no proper rotation decodes to the identity.
    pub fn to_matrix(self) -> Matrix {
        let first = usize::from(self.0 & 0b11);
        let second = usize::from((self.0 >> 2) & 0b11);
        if first > 2 || second > 2 || first == second {
            return IDENTITY_MATRIX;
        }
        let mut m = [[0; 3]; 3];
        for (row, column) in [first, second, 3 - first - second].into_iter().enumerate() {
            let negative = self.0 & (1 << (4 + row)) != 0;
            m[row][column] = if negative { -1 } else { 1 };
        }
        m
    }

    pub fn from_matrix(m: Matrix) -> Self {
        let column = |row: usize| m[row].iter().position(|&v| v != 0).unwrap_or(0) as u8;
        let sign_bits = (0..3)
            .filter(|&row| m[row].iter().any(|&v| v < 0))
            .fold(0u8, |bits, row| bits | 1 << (4 + row));
        Self(column(0) | column(1) << 2 | sign_bits)
    }

    /// The rotation that applies `inner` first and then `self`.
    pub fn compose(self, inner: Self) -> Self {
        let (a, b) = (self.to_matrix(), inner.to_matrix());
        let m = std::array::from_fn(|r| {
            std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum())
        });
        Self::from_matrix(m)
    }

    pub fn rotate_vec(self, v: IVec3) -> IVec3 {
        let [x, y, z] = self
            .to_matrix()
            .map(|row| row[0] * v.x + row[1] * v.y + row[2] * v.z);
        IVec3::new(x, y, z)
    }

    pub fn inverse_rotate_vec(self, v: IVec3) -> IVec3 {
        let [x, y, z] = transpose(self.to_matrix()).map(|r| r[0] * v.x + r[1] * v.y + r[2] * v.z);
        IVec3::new(x, y, z)
    }

    pub fn rotate(self, v: [f32; 3]) -> [f32; 3] {
        apply(self.to_matrix(), v)
    }

    pub fn inverse_rotate(self, v: [f32; 3]) -> [f32; 3] {
        apply(transpose(self.to_matrix()), v)
    }
}

/// The inverse of an orthonormal rotation is its transpose.
fn transpose(m: Matrix) -> Matrix {
    std::array::from_fn(|r| std::array::from_fn(|c| m[c][r]))
}

fn apply(m: Matrix, v: [f32; 3]) -> [f32; 3] {
    m.map(|row| row[0] as f32 * v[0] + row[1] as f32 * v[1] + row[2] as f32 * v[2])
}

/// Transform local voxel coords → world (integer, MagicaVoxel style).
pub fn local_to_world(local: IVec3, translation: IVec3, rotation: MvRotation) -> IVec3 {
    rotation.rotate_vec(local) + translation
}

/// Inverse: world → local (for raycast hit mapping).
pub fn world_to_local(world: IVec3, translation: IVec3, rotation: MvRotation) -> IVec3 {
    rotation.inverse_rotate_vec(world - translation)
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUARTER_TURN_Z: Matrix = [[0, -1, 0], [1, 0, 0], [0, 0, 1]];

    #[test]
    fn every_encodable_rotation_survives_a_matrix_round_trip() {
        for byte in 0u8..128 {
            let m = MvRotation(byte).to_matrix();

            assert_eq!(MvRotation::from_matrix(m).to_matrix(), m, "byte {byte}");
        }
    }

    #[test]
    fn invalid_bytes_decode_to_identity() {
        assert_eq!(MvRotation(0).to_matrix(), IDENTITY_MATRIX);
        assert_eq!(MvRotation(0b1111).to_matrix(), IDENTITY_MATRIX);
    }

    #[test]
    fn composing_two_quarter_turns_makes_a_half_turn() {
        let quarter = MvRotation::from_matrix(QUARTER_TURN_Z);

        let half = quarter.compose(quarter);

        assert_eq!(half.rotate_vec(IVec3::new(1, 0, 0)), IVec3::new(-1, 0, 0));
    }

    #[test]
    fn world_to_local_undoes_local_to_world() {
        let rotation = MvRotation::from_matrix(QUARTER_TURN_Z);
        let (local, offset) = (IVec3::new(2, 3, 4), IVec3::new(10, -5, 1));

        let world = local_to_world(local, offset, rotation);

        assert_eq!(world, IVec3::new(7, -3, 5));
        assert_eq!(world_to_local(world, offset, rotation), local);
        assert_eq!(
            rotation.inverse_rotate(rotation.rotate([1.0, 2.0, 3.0])),
            [1.0, 2.0, 3.0]
        );
    }
}
