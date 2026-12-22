use super::Editor;
use crate::watcher::DiskChange;
use std::path::{Path, PathBuf};
use std::time::Instant;
use voxel_export::ExportScope;

const CONFLICT: &str =
    "File changed on disk (unsaved edits — Reload to discard, or Save to keep yours)";

impl Editor {
    pub fn save(&mut self) {
        self.status = match self.document.save() {
            Ok(()) => format!("Saved {}", self.document.path.display()),
            Err(e) => format!("Save failed: {e}"),
        };
    }

    pub fn open_file(&mut self, path: PathBuf) {
        match self.document.open(path) {
            Ok(()) => {
                self.frame_camera();
                self.after_load("Opened");
            }
            Err(e) => self.status = format!("Open failed: {e}"),
        }
    }

    pub fn reload(&mut self) {
        match self.document.reload() {
            Ok(()) => {
                self.frame_camera();
                self.after_load("Reloaded");
            }
            Err(e) => self.status = format!("Reload failed: {e}"),
        }
    }

    pub fn poll_disk(&mut self, now: Instant) {
        if !self.auto_reload {
            return;
        }
        match self.document.poll_disk(now) {
            DiskChange::None => {}
            DiskChange::Conflict => self.status = CONFLICT.into(),
            DiskChange::Reload => self.auto_reload_now(),
        }
    }

    /// Keeps the camera. A half-written file is retried on the next poll.
    fn auto_reload_now(&mut self) {
        if self.document.reload().is_ok() {
            self.after_load("Auto-reloaded");
        }
    }

    fn after_load(&mut self, verb: &str) {
        self.sync_translation();
        self.scene_changed();
        self.hover = None;
        self.status = format!("{verb} {}", self.document.path.display());
    }

    pub fn export_name(&self) -> String {
        let stem = self
            .document
            .path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("voxel_model");
        format!("{stem}.glb")
    }

    pub fn export_godot(&mut self, path: &Path) {
        let project = &self.document.project;
        self.status = match voxel_export::export_godot(project, path, ExportScope::World) {
            Ok(out) => format!(
                "Exported Godot {} ({} meshes, {} tris)",
                out.glb_path.display(),
                out.meshes,
                out.triangles
            ),
            Err(e) => format!("Godot export failed: {e}"),
        };
    }
}
