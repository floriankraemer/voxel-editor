//! Editing session state and commands, free of any GUI or GL types.

mod files;
mod objects;
mod pointer;

use crate::camera::OrbitCamera;
use crate::document::Document;
use std::path::PathBuf;
use voxel_core::{ColorIndex, EditMode, IVec3};

pub use pointer::{HoverCell, Pointer};

const NEW_OBJECT_NAME: &str = "object";

pub struct Editor {
    pub document: Document,
    pub status: String,
    pub camera: OrbitCamera,
    pub hover: Option<HoverCell>,
    pub slice_z: i32,
    pub show_slice: bool,
    pub show_grid: bool,
    pub auto_reload: bool,
    pub translation: IVec3,
    pub new_object_name: String,
    stroke_cell: Option<IVec3>,
    orbiting: bool,
    scene_changed: bool,
}

impl Editor {
    pub fn open(path: PathBuf) -> Self {
        let (document, status) = Document::open_or_create(path);
        let (sx, sy, sz) = document.project.with_inner(|p| p.model().size());
        let translation = document
            .project
            .with_inner(|p| p.selected_translation())
            .unwrap_or_default();
        Self {
            document,
            status,
            camera: OrbitCamera::for_volume(sx.max(64), sy.max(64), sz.max(32)),
            hover: None,
            slice_z: (sz as i32) / 2,
            show_slice: false,
            show_grid: true,
            auto_reload: true,
            translation,
            new_object_name: NEW_OBJECT_NAME.into(),
            stroke_cell: None,
            orbiting: false,
            scene_changed: true,
        }
    }

    pub fn mode(&self) -> EditMode {
        self.document.project.with_inner(|p| p.edit_mode)
    }

    pub fn set_mode(&mut self, mode: EditMode) {
        if mode == self.mode() {
            return;
        }
        self.document.project.set_edit_mode(mode);
        self.scene_changed();
        self.hover = None;
        self.status = match mode {
            EditMode::Model => "Model editor".into(),
            EditMode::World => "World editor".into(),
        };
    }

    /// The voxels or guides on screen are stale.
    pub fn scene_changed(&mut self) {
        self.scene_changed = true;
    }

    pub fn take_scene_changed(&mut self) -> bool {
        std::mem::take(&mut self.scene_changed)
    }

    fn edited(&mut self) {
        self.document.dirty = true;
        self.scene_changed();
    }

    pub fn set_color(&mut self, color: ColorIndex) {
        self.document.project.set_active_color(color);
    }

    pub fn clear_model(&mut self) {
        self.document.project.clear();
        self.edited();
    }

    /// Paint one cell of the current Z slice.
    pub fn paint_slice(&mut self, x: i32, y: i32, erase: bool) {
        let project = &self.document.project;
        let color = if erase {
            0
        } else {
            project.with_inner(|p| p.active_color)
        };
        if project.set_voxel(x, y, self.slice_z, color).is_ok() {
            self.edited();
        }
    }

    pub fn frame_camera(&mut self) {
        let snap = self.document.project.snapshot();
        let mut largest = 32u32;
        for inst in snap.scene.collect_instances() {
            let Some(model) = snap.scene.model(inst.model_id) else {
                continue;
            };
            let (sx, sy, sz) = model.size();
            let t = inst.translation;
            let extents = [sx, sy, sz].into_iter();
            let offsets = [t.x, t.y, t.z].map(i32::unsigned_abs);
            largest = extents.chain(offsets).fold(largest, u32::max);
        }
        self.camera = OrbitCamera::for_volume(largest + 16, largest + 16, largest / 2 + 16);
        self.slice_z = (snap.model().size().2 as i32) / 2;
    }
}

#[cfg(test)]
mod tests;
