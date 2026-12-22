//! The open file: its voxels, where they live and whether they are saved.

use crate::watcher::{DiskChange, DiskWatcher};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};
use voxel_core::{IVec3, Project};
use voxel_vox::{load_path, save_path, VoxError};

const DEFAULT_SIZE: u32 = 32;

pub struct Document {
    pub project: Project,
    pub path: PathBuf,
    pub dirty: bool,
    watcher: DiskWatcher,
}

impl Document {
    /// Load `path`, or create a small demo there. Returns the status line too.
    pub fn open_or_create(path: PathBuf) -> (Self, String) {
        let (project, status) = if path.exists() {
            load_or_blank(&path)
        } else {
            create_demo(&path)
        };
        let mut document = Self {
            project,
            path,
            dirty: false,
            watcher: DiskWatcher::default(),
        };
        document.synced();
        (document, status)
    }

    pub fn save(&mut self) -> Result<(), VoxError> {
        save_path(&self.project, &self.path)?;
        self.synced();
        Ok(())
    }

    /// Switch to another file; the current document survives a failed load.
    pub fn open(&mut self, path: PathBuf) -> Result<(), VoxError> {
        self.project = load_path(&path)?;
        self.path = path;
        self.synced();
        Ok(())
    }

    pub fn reload(&mut self) -> Result<(), VoxError> {
        self.open(self.path.clone())
    }

    pub fn poll_disk(&mut self, now: Instant) -> DiskChange {
        match modified(&self.path) {
            Some(time) => self.watcher.poll(time, self.dirty, now),
            None => DiskChange::None,
        }
    }

    pub fn file_name(&self) -> &str {
        self.path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("project.vox")
    }

    fn synced(&mut self) {
        self.dirty = false;
        self.watcher.synced(modified(&self.path));
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn blank() -> Project {
    Project::new(DEFAULT_SIZE).expect("the default size is valid")
}

fn load_or_blank(path: &Path) -> (Project, String) {
    match load_path(path) {
        Ok(project) => (project, format!("Loaded {}", path.display())),
        Err(e) => (blank(), format!("Failed to load {}: {e}", path.display())),
    }
}

/// Two objects, so both the model and the world editor have something to show.
fn create_demo(path: &Path) -> (Project, String) {
    let project = blank();
    let seeded = project
        .fill_box(IVec3::new(12, 12, 0), IVec3::new(19, 19, 7), 1)
        .and_then(|_| project.fill_sphere(IVec3::new(16, 16, 12), 4, 8))
        .and_then(|_| project.duplicate_active_object("prop_b", IVec3::new(40, 0, 0)));
    project.set_active_model(0);
    let status = match seeded
        .map_err(VoxError::from)
        .and_then(|_| save_path(&project, path))
    {
        Ok(()) => format!("Created {}", path.display()),
        Err(e) => format!("Failed to create {}: {e}", path.display()),
    };
    (project, status)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.vox");
        (dir, path)
    }

    #[test]
    fn a_missing_file_is_created_with_a_demo_and_loaded_next_time() {
        let (_dir, path) = temp();

        let (created, first) = Document::open_or_create(path.clone());
        let (_, second) = Document::open_or_create(path.clone());

        assert!(first.starts_with("Created"), "{first}");
        assert!(second.starts_with("Loaded"), "{second}");
        assert_eq!(created.project.instances().len(), 2);
        assert_eq!(created.file_name(), "doc.vox");
    }

    #[test]
    fn a_damaged_file_is_reported_and_kept_open_as_blank() {
        let (_dir, path) = temp();
        std::fs::write(&path, b"nonsense").unwrap();

        let (document, status) = Document::open_or_create(path);

        assert!(status.starts_with("Failed to load"), "{status}");
        assert_eq!(document.project.with_inner(|p| p.model().voxel_count()), 0);
    }

    #[test]
    fn a_failed_open_keeps_the_current_document() {
        let (dir, path) = temp();
        let (mut document, _) = Document::open_or_create(path.clone());

        assert!(document.open(dir.path().join("missing.vox")).is_err());

        assert_eq!(document.path, path);
        assert!(document.reload().is_ok());
        assert!(document.save().is_ok());
        assert_eq!(document.poll_disk(Instant::now()), DiskChange::None);
    }

    #[test]
    fn a_folder_that_does_not_exist_is_reported() {
        let (dir, _) = temp();

        let (_, status) = Document::open_or_create(dir.path().join("no/such/doc.vox"));

        assert!(status.starts_with("Failed to create"), "{status}");
    }
}
