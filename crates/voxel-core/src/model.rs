use crate::{cuboid, ColorIndex, CoreError, IVec3, Result};
use serde::{Deserialize, Serialize};

/// Dense voxel volume. Value 0 = empty; 1..=255 = palette index.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoxelModel {
    size_x: u32,
    size_y: u32,
    size_z: u32,
    /// Row-major: index = x + y * sx + z * sx * sy
    data: Vec<ColorIndex>,
}

impl VoxelModel {
    pub fn new(size_x: u32, size_y: u32, size_z: u32) -> Result<Self> {
        Self::validate_size(size_x, size_y, size_z)?;
        let len = (size_x as usize)
            .checked_mul(size_y as usize)
            .and_then(|v| v.checked_mul(size_z as usize))
            .ok_or(CoreError::InvalidSize(size_x, size_y, size_z))?;
        Ok(Self {
            size_x,
            size_y,
            size_z,
            data: vec![0; len],
        })
    }

    pub fn size(&self) -> (u32, u32, u32) {
        (self.size_x, self.size_y, self.size_z)
    }

    /// Every cell of the volume, x varying fastest.
    pub fn cells(&self) -> impl Iterator<Item = IVec3> {
        let last = IVec3::new(
            self.size_x as i32 - 1,
            self.size_y as i32 - 1,
            self.size_z as i32 - 1,
        );
        cuboid(IVec3::ZERO, last)
    }

    pub fn size_x(&self) -> u32 {
        self.size_x
    }
    pub fn size_y(&self) -> u32 {
        self.size_y
    }
    pub fn size_z(&self) -> u32 {
        self.size_z
    }

    fn validate_size(sx: u32, sy: u32, sz: u32) -> Result<()> {
        if sx == 0 || sy == 0 || sz == 0 || sx > 256 || sy > 256 || sz > 256 {
            return Err(CoreError::InvalidSize(sx, sy, sz));
        }
        Ok(())
    }

    fn contains(&self, x: i32, y: i32, z: i32) -> bool {
        let inside = |v: i32, size: u32| v >= 0 && (v as u32) < size;
        inside(x, self.size_x) && inside(y, self.size_y) && inside(z, self.size_z)
    }

    fn index(&self, x: i32, y: i32, z: i32) -> Result<usize> {
        if !self.contains(x, y, z) {
            return Err(CoreError::OutOfBounds {
                x,
                y,
                z,
                sx: self.size_x,
                sy: self.size_y,
                sz: self.size_z,
            });
        }
        Ok(x as usize
            + y as usize * self.size_x as usize
            + z as usize * self.size_x as usize * self.size_y as usize)
    }

    pub fn in_bounds(&self, x: i32, y: i32, z: i32) -> bool {
        self.contains(x, y, z)
    }

    pub fn get(&self, x: i32, y: i32, z: i32) -> Result<ColorIndex> {
        Ok(self.data[self.index(x, y, z)?])
    }

    pub fn get_or_empty(&self, x: i32, y: i32, z: i32) -> ColorIndex {
        self.get(x, y, z).unwrap_or(0)
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, color: ColorIndex) -> Result<()> {
        let i = self.index(x, y, z)?;
        self.data[i] = color;
        Ok(())
    }

    pub fn clear(&mut self) {
        self.data.fill(0);
    }

    pub fn resize(&mut self, size_x: u32, size_y: u32, size_z: u32) -> Result<()> {
        Self::validate_size(size_x, size_y, size_z)?;
        let mut next = Self::new(size_x, size_y, size_z)?;
        for c in next.cells() {
            next.set(c.x, c.y, c.z, self.get_or_empty(c.x, c.y, c.z))?;
        }
        *self = next;
        Ok(())
    }

    pub fn voxel_count(&self) -> usize {
        self.data.iter().filter(|&&c| c != 0).count()
    }

    /// Iterate occupied voxels as (x, y, z, color_index).
    pub fn iter_occupied(&self) -> impl Iterator<Item = (u8, u8, u8, ColorIndex)> + '_ {
        let sx = self.size_x as usize;
        let sy = self.size_y as usize;
        self.data.iter().enumerate().filter_map(move |(i, &c)| {
            if c == 0 {
                return None;
            }
            let z = i / (sx * sy);
            let rem = i % (sx * sy);
            let y = rem / sx;
            let x = rem % sx;
            Some((x as u8, y as u8, z as u8, c))
        })
    }

    pub fn from_sparse(
        size_x: u32,
        size_y: u32,
        size_z: u32,
        voxels: impl IntoIterator<Item = (u8, u8, u8, ColorIndex)>,
    ) -> Result<Self> {
        let mut model = Self::new(size_x, size_y, size_z)?;
        for (x, y, z, c) in voxels {
            if c == 0 {
                continue;
            }
            model.set(x as i32, y as i32, z as i32, c)?;
        }
        Ok(model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_sizes_outside_the_magicavoxel_limits() {
        assert!(VoxelModel::new(0, 1, 1).is_err());
        assert!(VoxelModel::new(1, 257, 1).is_err());
        assert!(VoxelModel::new(256, 1, 1).is_ok());
    }

    #[test]
    fn access_outside_the_volume_is_an_error_or_empty() {
        let mut model = VoxelModel::new(2, 2, 2).unwrap();

        assert!(model.set(2, 0, 0, 1).is_err());
        assert!(model.get(-1, 0, 0).is_err());
        assert!(!model.in_bounds(0, 0, 2));
        assert_eq!(model.get_or_empty(9, 9, 9), 0);
    }

    #[test]
    fn resize_keeps_the_overlapping_voxels() {
        let mut model = VoxelModel::new(4, 4, 4).unwrap();
        model.set(1, 1, 1, 5).unwrap();
        model.set(3, 3, 3, 6).unwrap();

        model.resize(2, 2, 8).unwrap();

        assert_eq!(model.size(), (2, 2, 8));
        assert_eq!(model.get(1, 1, 1).unwrap(), 5);
        assert_eq!(model.voxel_count(), 1);
    }

    #[test]
    fn sparse_voxels_round_trip_and_clear_empties() {
        let voxels = [(1, 0, 0, 2), (0, 1, 1, 3), (0, 0, 0, 0)];
        let mut model = VoxelModel::from_sparse(2, 2, 2, voxels).unwrap();

        let occupied: Vec<_> = model.iter_occupied().collect();
        model.clear();

        assert_eq!(occupied, vec![(1, 0, 0, 2), (0, 1, 1, 3)]);
        assert_eq!(model.voxel_count(), 0);
    }
}
