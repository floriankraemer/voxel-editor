//! MagicaVoxel `.vox` reader/writer with scene graph (nTRN/nGRP/nSHP).

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use voxel_core::{ColorRgba, Palette, Project, Scene, VoxelModel};

mod dict;
mod nodes;
mod reader;
mod writer;

pub use reader::read_vox_scene;
pub use writer::write_vox_scene;

#[derive(Debug, thiserror::Error)]
pub enum VoxError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid VOX magic")]
    BadMagic,
    #[error("unsupported VOX version {0}")]
    BadVersion(u32),
    #[error("malformed chunk `{0}`")]
    BadChunk(&'static str),
    #[error("core error: {0}")]
    Core(#[from] voxel_core::CoreError),
    #[error("{0}")]
    Msg(String),
}

pub type Result<T> = std::result::Result<T, VoxError>;

pub fn load_path(path: impl AsRef<Path>) -> Result<Project> {
    let mut file = File::open(path)?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf)?;
    let (scene, palette) = read_vox_scene(&buf)?;
    Ok(Project::from_scene(scene, palette))
}

pub fn save_path(project: &Project, path: impl AsRef<Path>) -> Result<()> {
    let path = path.as_ref();
    let snap = project.snapshot();
    let bytes = write_vox_scene(&snap.scene, &snap.palette)?;
    let tmp = sibling_temp(path);
    std::fs::write(&tmp, &bytes)?;
    // `rename` replaces the target on every platform, so the old file survives a failure.
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn sibling_temp(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "project.vox".into());
    name.push(".tmp");
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(name),
        _ => PathBuf::from(name),
    }
}

/// Legacy single-model API.
pub fn read_vox(data: &[u8]) -> Result<(VoxelModel, Palette)> {
    let (scene, palette) = read_vox_scene(data)?;
    let model = scene
        .models
        .into_iter()
        .next()
        .ok_or_else(|| VoxError::Msg("empty scene".into()))?;
    Ok((model, palette))
}

pub fn write_vox(model: &VoxelModel, palette: &Palette) -> Result<Vec<u8>> {
    write_vox_scene(&Scene::from_single_model(model.clone()), palette)
}

pub fn palette_from_bytes(rgba_chunk: &[u8]) -> Result<Palette> {
    if rgba_chunk.len() < 256 * 4 {
        return Err(VoxError::BadChunk("RGBA"));
    }
    let mut palette = Palette::magicavoxel_default();
    for (index, c) in (1..=255u8).zip(rgba_chunk.as_chunks::<4>().0) {
        palette.set(index, ColorRgba::new(c[0], c[1], c[2], c[3]))?;
    }
    Ok(palette)
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxel_core::{IVec3, MvRotation, Scene, SceneNode, VoxelModel};

    #[test]
    fn roundtrip_basic_vox() {
        let mut model = VoxelModel::new(8, 8, 8).unwrap();
        model.set(1, 2, 3, 7).unwrap();
        model.set(4, 5, 6, 12).unwrap();
        let mut palette = Palette::magicavoxel_default();
        palette.set(7, ColorRgba::rgb(10, 20, 30)).unwrap();

        let bytes = write_vox(&model, &palette).unwrap();
        let (m2, p2) = read_vox(&bytes).unwrap();
        assert_eq!(m2.get(1, 2, 3).unwrap(), 7);
        assert_eq!(m2.get(4, 5, 6).unwrap(), 12);
        assert_eq!(p2.get(7), ColorRgba::rgb(10, 20, 30));
        assert_eq!(m2.voxel_count(), 2);
    }

    #[test]
    fn roundtrip_scene_two_models() {
        let mut scene = Scene::from_single_model(VoxelModel::new(8, 8, 8).unwrap());
        scene.ensure_world_root();
        let mut m2 = VoxelModel::new(4, 4, 4).unwrap();
        m2.set(1, 1, 1, 3).unwrap();
        let id = scene.add_object("b", m2, IVec3::new(20, 0, 0));
        assert!(id > 0);
        let palette = Palette::magicavoxel_default();
        let bytes = write_vox_scene(&scene, &palette).unwrap();
        let (s2, _) = read_vox_scene(&bytes).unwrap();
        assert_eq!(s2.models.len(), 2);
        assert_eq!(s2.model(1).unwrap().get(1, 1, 1).unwrap(), 3);
        let objs = s2.list_objects();
        assert!(!objs.is_empty());
    }

    #[test]
    fn hidden_rotated_objects_survive_a_round_trip_through_disk() {
        let project = Project::new(4).unwrap();
        let id = project
            .add_object("turned", 4, IVec3::new(1, 2, 3))
            .unwrap();
        project.with_inner_mut(|p| {
            p.scene.set_hidden(id, true);
            turn(&mut p.scene, id);
        });
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scene.vox");

        save_path(&project, &path).unwrap();
        save_path(&project, &path).unwrap();
        let loaded = load_path(&path).unwrap().snapshot();

        let node = loaded.scene.transform(id).unwrap();
        assert!(node.hidden);
        assert_eq!(node.name, "turned");
        assert_eq!(node.rotation, MvRotation(1 << 4 | 1 << 2));
        assert_eq!(node.translation, IVec3::new(1, 2, 3));
    }

    fn turn(scene: &mut Scene, id: i32) {
        let Some(SceneNode::Transform(node)) = scene.nodes.get_mut(&id) else {
            panic!("not a transform");
        };
        node.rotation = MvRotation(1 << 4 | 1 << 2);
    }

    #[test]
    fn files_without_a_scene_graph_lay_their_models_side_by_side() {
        let mut bytes = write_vox(&VoxelModel::new(2, 2, 2).unwrap(), &Palette::default()).unwrap();
        bytes.truncate(8);
        bytes.extend(legacy_main(2));

        let (scene, _) = read_vox_scene(&bytes).unwrap();

        let objects = scene.list_objects();
        assert_eq!(objects.len(), 2);
        assert_eq!(objects[1].translation, IVec3::new(40, 0, 0));
    }

    fn legacy_main(models: usize) -> Vec<u8> {
        let size: Vec<u8> = [1u32; 3].iter().flat_map(|v| v.to_le_bytes()).collect();
        let children: Vec<u8> = (0..models)
            .flat_map(|_| [chunk(b"SIZE", &size), chunk(b"XYZI", &[0; 4])].concat())
            .collect();
        let mut main = chunk(b"MAIN", &[]);
        main[8..12].copy_from_slice(&(children.len() as u32).to_le_bytes());
        main.extend(children);
        main
    }

    fn chunk(id: &[u8; 4], content: &[u8]) -> Vec<u8> {
        let mut out = id.to_vec();
        out.extend((content.len() as u32).to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend(content);
        out
    }
}
