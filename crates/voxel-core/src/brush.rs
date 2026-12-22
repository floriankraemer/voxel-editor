use crate::{cuboid, ColorIndex, CoreError, IVec3, Result, VoxelModel};
use serde::{Deserialize, Serialize};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrushKind {
    Voxel,
    Box,
    Sphere,
    Erase,
    FloodFill,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MirrorAxes {
    pub x: bool,
    pub y: bool,
    pub z: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BrushOptions {
    pub kind: BrushKind,
    pub color: ColorIndex,
    /// Radius for sphere / half-extent for box around center.
    pub radius: u32,
    pub mirror: MirrorAxes,
}

impl Default for BrushOptions {
    fn default() -> Self {
        Self {
            kind: BrushKind::Voxel,
            color: 1,
            radius: 0,
            mirror: MirrorAxes::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    /// The cell on the opposite side of a volume of the given size.
    fn reflect(self, p: IVec3, (sx, sy, sz): (u32, u32, u32)) -> IVec3 {
        match self {
            Self::X => IVec3::new(sx as i32 - 1 - p.x, p.y, p.z),
            Self::Y => IVec3::new(p.x, sy as i32 - 1 - p.y, p.z),
            Self::Z => IVec3::new(p.x, p.y, sz as i32 - 1 - p.z),
        }
    }
}

impl FromStr for Axis {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "x" => Ok(Self::X),
            "y" => Ok(Self::Y),
            "z" => Ok(Self::Z),
            _ => Err(unknown("axis", s)),
        }
    }
}

impl FromStr for BrushKind {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "voxel" | "v" => Ok(Self::Voxel),
            "box" | "b" | "cube" => Ok(Self::Box),
            "sphere" | "s" => Ok(Self::Sphere),
            "erase" | "e" => Ok(Self::Erase),
            "flood_fill" | "flood" | "f" => Ok(Self::FloodFill),
            _ => Err(unknown("brush kind", s)),
        }
    }
}

pub(crate) fn unknown(what: &'static str, value: &str) -> CoreError {
    CoreError::UnknownName {
        what,
        value: value.to_string(),
    }
}

impl MirrorAxes {
    fn includes(self, axis: Axis) -> bool {
        match axis {
            Axis::X => self.x,
            Axis::Y => self.y,
            Axis::Z => self.z,
        }
    }
}

/// Apply a brush at `center`. Returns number of voxels changed.
pub fn apply_brush(model: &mut VoxelModel, center: IVec3, opts: BrushOptions) -> Result<usize> {
    mirrored_points(model.size(), center, opts.mirror)
        .into_iter()
        .map(|c| apply_once(model, c, opts))
        .sum()
}

fn mirrored_points(size: (u32, u32, u32), p: IVec3, mirror: MirrorAxes) -> Vec<IVec3> {
    let mut points = vec![p];
    for axis in Axis::ALL.into_iter().filter(|&a| mirror.includes(a)) {
        let reflected: Vec<_> = points.iter().map(|&q| axis.reflect(q, size)).collect();
        points.extend(reflected);
    }
    points.sort_by_key(|v| (v.x, v.y, v.z));
    points.dedup();
    points
}

fn apply_once(model: &mut VoxelModel, center: IVec3, opts: BrushOptions) -> Result<usize> {
    match opts.kind {
        BrushKind::Voxel => set_if_changed(model, center, opts.color),
        BrushKind::Erase => set_if_changed(model, center, 0),
        BrushKind::Box => fill_box(model, center, opts.radius, opts.color),
        BrushKind::Sphere => fill_sphere(model, center, opts.radius, opts.color),
        BrushKind::FloodFill => flood_fill(model, center, opts.color),
    }
}

fn set_if_changed(model: &mut VoxelModel, p: IVec3, color: ColorIndex) -> Result<usize> {
    if !model.in_bounds(p.x, p.y, p.z) || model.get(p.x, p.y, p.z)? == color {
        return Ok(0);
    }
    model.set(p.x, p.y, p.z, color)?;
    Ok(1)
}

fn paint_cells(
    model: &mut VoxelModel,
    cells: impl Iterator<Item = IVec3>,
    color: ColorIndex,
) -> Result<usize> {
    cells.map(|c| set_if_changed(model, c, color)).sum()
}

pub fn fill_box(
    model: &mut VoxelModel,
    center: IVec3,
    radius: u32,
    color: ColorIndex,
) -> Result<usize> {
    let r = IVec3::splat(radius as i32);
    paint_cells(model, cuboid(center - r, center + r), color)
}

pub fn fill_box_region(
    model: &mut VoxelModel,
    min: IVec3,
    max: IVec3,
    color: ColorIndex,
) -> Result<usize> {
    paint_cells(model, cuboid(min, max), color)
}

pub fn fill_sphere(
    model: &mut VoxelModel,
    center: IVec3,
    radius: u32,
    color: ColorIndex,
) -> Result<usize> {
    let r = IVec3::splat(radius as i32);
    let r2 = i64::from(radius) * i64::from(radius);
    let inside = move |p: &IVec3| {
        let d = *p - center;
        [d.x, d.y, d.z]
            .map(|v| i64::from(v) * i64::from(v))
            .iter()
            .sum::<i64>()
            <= r2
    };
    paint_cells(model, cuboid(center - r, center + r).filter(inside), color)
}

fn neighbours(p: IVec3) -> [IVec3; 6] {
    [
        IVec3::new(1, 0, 0),
        IVec3::new(-1, 0, 0),
        IVec3::new(0, 1, 0),
        IVec3::new(0, -1, 0),
        IVec3::new(0, 0, 1),
        IVec3::new(0, 0, -1),
    ]
    .map(|d| p + d)
}

pub fn flood_fill(model: &mut VoxelModel, start: IVec3, color: ColorIndex) -> Result<usize> {
    if !model.in_bounds(start.x, start.y, start.z) {
        return Ok(0);
    }
    let target = model.get(start.x, start.y, start.z)?;
    if target == color {
        return Ok(0);
    }
    let mut stack = vec![start];
    let mut changed = 0;
    while let Some(p) = stack.pop() {
        if !model.in_bounds(p.x, p.y, p.z) || model.get(p.x, p.y, p.z)? != target {
            continue;
        }
        model.set(p.x, p.y, p.z, color)?;
        changed += 1;
        stack.extend(neighbours(p));
    }
    Ok(changed)
}

/// MagicaVoxel-style axis mirror of the whole volume.
pub fn mirror_model(model: &mut VoxelModel, axis: Axis) -> Result<()> {
    let mut mirrored = model.clone();
    for p in model.cells() {
        let q = axis.reflect(p, model.size());
        mirrored.set(q.x, q.y, q.z, model.get(p.x, p.y, p.z)?)?;
    }
    *model = mirrored;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CENTER: IVec3 = IVec3::new(3, 3, 3);

    fn brush(kind: BrushKind, radius: u32) -> BrushOptions {
        BrushOptions {
            kind,
            radius,
            ..Default::default()
        }
    }

    fn model() -> VoxelModel {
        VoxelModel::new(8, 8, 8).unwrap()
    }

    #[test]
    fn each_brush_kind_changes_the_expected_voxels() {
        let mut m = model();
        let cases = [
            (BrushKind::Voxel, 0, 1),
            (BrushKind::Voxel, 0, 0),
            (BrushKind::Erase, 0, 1),
            (BrushKind::Box, 1, 27),
            (BrushKind::FloodFill, 0, 0),
        ];
        for (kind, radius, expected) in cases {
            let changed = apply_brush(&mut m, CENTER, brush(kind, radius)).unwrap();

            assert_eq!(changed, expected, "{kind:?}");
        }
    }

    #[test]
    fn sphere_is_clipped_by_its_radius() {
        let mut m = model();

        let changed = apply_brush(&mut m, CENTER, brush(BrushKind::Sphere, 1)).unwrap();

        assert_eq!(changed, 7);
    }

    #[test]
    fn mirroring_all_axes_paints_eight_corners() {
        let mut opts = brush(BrushKind::Voxel, 0);
        opts.mirror = MirrorAxes {
            x: true,
            y: true,
            z: true,
        };
        let mut m = model();

        assert_eq!(apply_brush(&mut m, IVec3::ZERO, opts).unwrap(), 8);
        assert_eq!(m.get(7, 7, 7).unwrap(), 1);
    }

    #[test]
    fn flood_fill_stays_inside_the_connected_region() {
        let mut m = model();
        fill_box_region(&mut m, IVec3::ZERO, IVec3::new(1, 0, 0), 2).unwrap();
        m.set(5, 0, 0, 2).unwrap();

        assert_eq!(flood_fill(&mut m, IVec3::ZERO, 9).unwrap(), 2);
        assert_eq!(flood_fill(&mut m, IVec3::new(-1, 0, 0), 9).unwrap(), 0);
        assert_eq!(m.get(5, 0, 0).unwrap(), 2);
    }

    #[test]
    fn mirror_model_reflects_along_each_axis() {
        for (axis, moved_to) in [
            (Axis::X, IVec3::new(7, 0, 0)),
            (Axis::Y, IVec3::new(0, 7, 0)),
            (Axis::Z, IVec3::new(0, 0, 7)),
        ] {
            let mut m = model();
            m.set(0, 0, 0, 4).unwrap();

            mirror_model(&mut m, axis).unwrap();

            assert_eq!(m.get(moved_to.x, moved_to.y, moved_to.z).unwrap(), 4);
            assert_eq!(m.voxel_count(), 1);
        }
    }

    #[test]
    fn names_parse_case_insensitively_and_reject_unknowns() {
        assert_eq!("CUBE".parse::<BrushKind>().unwrap(), BrushKind::Box);
        assert_eq!("flood".parse::<BrushKind>().unwrap(), BrushKind::FloodFill);
        assert_eq!("e".parse::<BrushKind>().unwrap(), BrushKind::Erase);
        assert_eq!("Y".parse::<Axis>().unwrap(), Axis::Y);
        assert!("q".parse::<Axis>().is_err());
        assert_eq!(
            "blob".parse::<BrushKind>().unwrap_err().to_string(),
            "unknown brush kind 'blob'"
        );
    }
}
