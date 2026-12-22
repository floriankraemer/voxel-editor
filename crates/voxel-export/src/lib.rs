//! Engine exporters. Godot first: glTF 2.0 binary (.glb) + optional .tscn wrapper.

mod glb;
mod mesh;

use mesh::build_local_mesh;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use voxel_core::{IVec3, MvRotation, Project, ProjectInner};

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("no voxels to export")]
    Empty,
    #[error("{0}")]
    Msg(String),
}

pub type Result<T> = std::result::Result<T, ExportError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportScope {
    /// Every visible world instance (separate glTF nodes).
    World,
    /// Active model only, at the origin.
    ActiveModel,
}

impl ExportScope {
    pub fn parse(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "" | "world" | "w" | "scene" => Ok(Self::World),
            "model" | "m" | "active" => Ok(Self::ActiveModel),
            other => Err(ExportError::Msg(format!(
                "unknown export scope '{other}' (use world or model)"
            ))),
        }
    }
}

#[derive(Debug, Clone)]
pub struct GodotExport {
    pub glb_path: PathBuf,
    pub tscn_path: PathBuf,
    pub meshes: usize,
    pub vertices: usize,
    pub triangles: usize,
}

pub fn export_godot(
    project: &Project,
    path: impl AsRef<Path>,
    scope: ExportScope,
) -> Result<GodotExport> {
    let glb_path = resolve_glb_path(path.as_ref());
    let meshes = collect_meshes(project, scope);
    let bytes = glb::write_glb(&meshes)?;
    let tscn_path = write_files(&glb_path, &bytes)?;
    Ok(GodotExport {
        glb_path,
        tscn_path,
        meshes: meshes.iter().filter(|m| !m.is_empty()).count(),
        vertices: meshes.iter().map(|m| m.positions.len()).sum(),
        triangles: meshes.iter().map(|m| m.indices.len() / 3).sum(),
    })
}

/// Write the model and its Godot wrapper scene, returning the wrapper's path.
fn write_files(glb_path: &Path, bytes: &[u8]) -> Result<PathBuf> {
    // A bare file name has an empty parent, which cannot be created.
    if let Some(parent) = glb_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(glb_path, bytes)?;
    let tscn_path = glb_path.with_extension("tscn");
    let file_name = glb_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("model.glb");
    std::fs::write(&tscn_path, godot_tscn(file_name))?;
    Ok(tscn_path)
}

fn collect_meshes(project: &Project, scope: ExportScope) -> Vec<mesh::CpuMesh> {
    let snap = project.snapshot();
    match scope {
        ExportScope::ActiveModel => vec![build_local_mesh(
            "model",
            snap.model(),
            &snap.palette,
            IVec3::ZERO,
            MvRotation::IDENTITY,
        )],
        ExportScope::World => world_meshes(&snap),
    }
}

fn world_meshes(snap: &ProjectInner) -> Vec<mesh::CpuMesh> {
    let mut used = HashMap::new();
    snap.scene
        .collect_instances()
        .into_iter()
        .filter(|inst| !inst.hidden)
        .filter_map(|inst| {
            let model = snap.scene.model(inst.model_id)?;
            let name = unique_name(&mut used, inst.display_name());
            Some(build_local_mesh(
                name,
                model,
                &snap.palette,
                inst.translation,
                inst.rotation,
            ))
        })
        .collect()
}

/// Godot needs sibling node names to differ: `a`, `a_2`, `a_3`.
fn unique_name(used: &mut HashMap<String, usize>, base: String) -> String {
    let n = used.entry(base.clone()).or_insert(0);
    *n += 1;
    if *n == 1 {
        return base;
    }
    format!("{base}_{n}")
}

fn resolve_glb_path(path: &Path) -> PathBuf {
    if path.is_dir() {
        return path.join("voxel_model.glb");
    }
    match path.extension().and_then(|e| e.to_str()) {
        Some("glb" | "gltf" | "tscn") => path.with_extension("glb"),
        Some(_) => path.to_path_buf(),
        None => path.with_extension("glb"),
    }
}

fn godot_tscn(glb_file_name: &str) -> String {
    format!(
        "[gd_scene load_steps=2 format=3]\n\
         \n\
         [ext_resource type=\"PackedScene\" path=\"res://{glb_file_name}\" id=\"1_glb\"]\n\
         \n\
         [node name=\"VoxelWorld\" instance=ExtResource(\"1_glb\")]\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxel_core::{IVec3, Project};

    #[test]
    fn glb_has_magic_and_voxel_faces() {
        let p = Project::new(8).unwrap();
        p.fill_box(IVec3::new(1, 1, 1), IVec3::new(2, 2, 2), 7)
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let out = export_godot(&p, dir.path().join("cube.glb"), ExportScope::World).unwrap();
        let bytes = std::fs::read(&out.glb_path).unwrap();
        assert_eq!(&bytes[0..4], b"glTF");
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 2);
        assert!(out.triangles > 0);
        assert!(out.tscn_path.exists());
    }

    #[test]
    fn scope_names_parse() {
        for name in ["", "World", "w", "scene"] {
            assert_eq!(ExportScope::parse(name).unwrap(), ExportScope::World);
        }
        for name in ["model", "M", "active"] {
            assert_eq!(ExportScope::parse(name).unwrap(), ExportScope::ActiveModel);
        }
        assert!(ExportScope::parse("all").is_err());
    }

    #[test]
    fn output_paths_always_end_up_as_glb() {
        let dir = tempfile::tempdir().unwrap();
        let cases = [
            ("out", "out.glb"),
            ("out.tscn", "out.glb"),
            ("out.gltf", "out.glb"),
            ("out.bin", "out.bin"),
        ];
        for (given, expected) in cases {
            assert_eq!(resolve_glb_path(Path::new(given)), PathBuf::from(expected));
        }
        assert_eq!(
            resolve_glb_path(dir.path()),
            dir.path().join("voxel_model.glb")
        );
    }

    #[test]
    fn repeated_object_names_are_numbered_and_hidden_ones_skipped() {
        let p = Project::new(4).unwrap();
        p.set_voxel(0, 0, 0, 1).unwrap();
        p.duplicate_active_object("object", IVec3::new(8, 0, 0))
            .unwrap();
        let hidden = p
            .duplicate_active_object("ghost", IVec3::new(16, 0, 0))
            .unwrap();
        p.with_inner_mut(|p| p.scene.set_hidden(hidden, true));

        let names: Vec<_> = collect_meshes(&p, ExportScope::World)
            .into_iter()
            .map(|m| m.name)
            .collect();

        assert_eq!(names, ["object", "object_2"]);
    }

    #[test]
    fn an_empty_model_is_not_exported() {
        let p = Project::new(4).unwrap();

        let result = export_godot(&p, "unused.glb", ExportScope::ActiveModel);

        assert!(matches!(result, Err(ExportError::Empty)));
    }
}
