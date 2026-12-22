//! What the viewport should draw for the current document.

use crate::editor::HoverCell;
use crate::mesh::{self, MeshData};
use voxel_core::{EditMode, IVec3, MvRotation, ProjectInner};

const AXIS_LENGTH: f32 = 8.0;

#[derive(Clone, Default)]
pub struct LineLayer {
    pub points: Vec<[f32; 3]>,
    pub color: [f32; 3],
}

/// Geometry that only changes when the document does.
pub struct SceneGeometry {
    pub mesh: MeshData,
    pub guides: Vec<LineLayer>,
}

/// The hover cursor, rebuilt every frame.
#[derive(Default)]
pub struct Cursor {
    pub lines: Option<LineLayer>,
    pub ghost: Option<MeshData>,
    pub ghost_alpha: f32,
}

pub fn scene(snap: &ProjectInner, show_grid: bool) -> SceneGeometry {
    SceneGeometry {
        mesh: voxel_mesh(snap),
        guides: guides(snap, show_grid),
    }
}

fn voxel_mesh(snap: &ProjectInner) -> MeshData {
    if snap.edit_mode == EditMode::Model {
        let active = (snap.model(), IVec3::ZERO, MvRotation::IDENTITY);
        return mesh::build_mesh(&[active], &snap.palette);
    }
    let visible: Vec<_> = snap
        .scene
        .collect_instances()
        .into_iter()
        .filter(|i| !i.hidden)
        .filter_map(|i| Some((snap.scene.model(i.model_id)?, i.translation, i.rotation)))
        .collect();
    mesh::build_mesh(&visible, &snap.palette)
}

/// The active model, or in the world editor the union of all objects on the ground.
fn extent(snap: &ProjectInner) -> (u32, u32, u32) {
    if snap.edit_mode == EditMode::Model {
        return snap.model().size();
    }
    snap.scene
        .collect_instances()
        .iter()
        .filter_map(|i| Some((snap.scene.model(i.model_id)?.size(), i.translation)))
        .fold((32, 32, 32), |(x, y, z), ((a, b, c), t)| {
            (
                x.max(a + t.x.max(0) as u32),
                y.max(b + t.y.max(0) as u32),
                z.max(c + t.z.max(0) as u32),
            )
        })
}

fn layer(points: Vec<[f32; 3]>, color: [f32; 3]) -> LineLayer {
    LineLayer { points, color }
}

fn guides(snap: &ProjectInner, show_grid: bool) -> Vec<LineLayer> {
    let (sx, sy, sz) = extent(snap);
    let size = [sx as f32, sy as f32, sz as f32];
    let mut layers = vec![layer(
        mesh::build_box_lines([0.0; 3], size),
        [0.45, 0.50, 0.55],
    )];
    if show_grid {
        let (minor, major) = mesh::build_ground_grid(sx, sy, 8);
        layers.push(layer(minor, [0.18, 0.20, 0.24]));
        layers.push(layer(major, [0.28, 0.32, 0.38]));
    }
    layers.extend(axes());
    layers
}

/// X, Y and Z from the origin in red, green and blue.
fn axes() -> [LineLayer; 3] {
    let colors = [[0.92, 0.28, 0.28], [0.32, 0.78, 0.38], [0.30, 0.55, 0.95]];
    std::array::from_fn(|axis| {
        let mut end = [0.0; 3];
        end[axis] = AXIS_LENGTH;
        layer(vec![[0.0; 3], end], colors[axis])
    })
}

pub fn cursor(snap: &ProjectInner, hover: Option<HoverCell>) -> Cursor {
    let Some(hover) = hover else {
        return Cursor::default();
    };
    let (wire, fill, ghost_alpha) = if hover.erase {
        ([0.95, 0.35, 0.35], [0.9, 0.25, 0.25], 0.28)
    } else {
        let paint = mesh::rgb(&snap.palette, snap.active_color);
        ([0.25, 0.95, 0.85], paint, 0.38)
    };
    Cursor {
        lines: Some(layer(mesh::build_wire_cube(hover.cell, 0.02), wire)),
        ghost: Some(mesh::build_ghost_cube_mesh(hover.cell, fill, 0.04)),
        ghost_alpha,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxel_core::Project;

    fn world() -> Project {
        let project = Project::new(8).unwrap();
        project.set_voxel(0, 0, 0, 1).unwrap();
        project
            .duplicate_active_object("far", IVec3::new(40, 0, 0))
            .unwrap();
        project
    }

    #[test]
    fn the_model_editor_shows_only_the_active_model() {
        let shown = scene(&world().snapshot(), true);

        assert_eq!(shown.mesh.indices.len(), 36);
        assert_eq!(shown.guides.len(), 6);
    }

    #[test]
    fn the_world_editor_shows_every_object_within_wider_bounds() {
        let project = world();
        project.set_edit_mode(EditMode::World);

        let shown = scene(&project.snapshot(), false);

        assert_eq!(shown.mesh.indices.len(), 72);
        assert_eq!(shown.guides.len(), 4);
        assert_eq!(extent(&project.snapshot()), (48, 32, 32));
    }

    #[test]
    fn the_cursor_reflects_paint_or_erase() {
        let snap = world().snapshot();
        let hover = |erase| HoverCell {
            cell: IVec3::ZERO,
            erase,
            from_solid: true,
        };

        assert!(cursor(&snap, None).lines.is_none());
        assert_eq!(cursor(&snap, Some(hover(false))).ghost_alpha, 0.38);
        assert_eq!(cursor(&snap, Some(hover(true))).ghost_alpha, 0.28);
    }
}
