use crate::server::internal;
use parking_lot::Mutex;
use rmcp::ErrorData as McpError;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use voxel_core::Project;
use voxel_vox::{load_path, save_path};

#[derive(Clone)]
pub struct VoxelMcpState {
    pub project: Project,
    pub path: Arc<Mutex<PathBuf>>,
}

impl VoxelMcpState {
    pub fn new(project: Project, path: PathBuf) -> Self {
        Self {
            project,
            path: Arc::new(Mutex::new(path)),
        }
    }

    pub(crate) fn persist(&self) -> Result<(), McpError> {
        let path = self.path.lock().clone();
        save_path(&self.project, &path).map_err(internal)
    }
}

pub fn ensure_project_file(path: &Path, default_size: u32) -> anyhow::Result<Project> {
    if path.exists() {
        return Ok(load_path(path)?);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let project = Project::new(default_size)?;
    save_path(&project, path)?;
    Ok(project)
}
