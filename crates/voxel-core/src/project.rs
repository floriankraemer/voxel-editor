use crate::brush::{self, unknown, Axis, BrushOptions, MirrorAxes};
use crate::scene::{ModelId, NodeId, ObjectSummary, Scene, WorldInstance};
use crate::{BrushKind, ColorIndex, ColorRgba, CoreError, IVec3, Palette, Result, VoxelModel};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EditMode {
    #[default]
    Model,
    World,
}

impl FromStr for EditMode {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "model" | "m" => Ok(Self::Model),
            "world" | "w" => Ok(Self::World),
            _ => Err(unknown("mode", s)),
        }
    }
}

/// Shared editable document. Safe for GUI + MCP.
#[derive(Clone)]
pub struct Project {
    inner: Arc<Mutex<ProjectInner>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectInner {
    pub scene: Scene,
    pub palette: Palette,
    pub active_color: ColorIndex,
    pub brush: BrushOptions,
    pub active_model: ModelId,
    pub selected_node: Option<NodeId>,
    pub edit_mode: EditMode,
}

impl ProjectInner {
    fn new(scene: Scene, palette: Palette, edit_mode: EditMode) -> Self {
        let selected_node = Some(scene.root);
        Self {
            scene,
            palette,
            active_color: 1,
            brush: BrushOptions::default(),
            active_model: 0,
            selected_node,
            edit_mode,
        }
    }

    pub fn selected_translation(&self) -> Option<IVec3> {
        let id = self.selected_node?;
        Some(self.scene.transform(id)?.translation)
    }

    /// Active model (model editor target).
    pub fn model(&self) -> &VoxelModel {
        self.scene
            .model(self.active_model)
            .expect("active model missing")
    }

    fn place_object(&mut self, name: &str, model: VoxelModel, translation: IVec3) -> NodeId {
        self.active_model = self.scene.models.len();
        let id = self.scene.add_object(name, model, translation);
        self.selected_node = Some(id);
        id
    }

    pub fn model_mut(&mut self) -> &mut VoxelModel {
        let id = self.active_model;
        self.scene.model_mut(id).expect("active model missing")
    }
}

impl Project {
    pub fn new(size: u32) -> Result<Self> {
        let scene = Scene::new_empty_world(size)?;
        Ok(Self::wrap(scene, Palette::default(), EditMode::Model))
    }

    pub fn from_parts(model: VoxelModel, palette: Palette) -> Self {
        Self::wrap(Scene::from_single_model(model), palette, EditMode::Model)
    }

    pub fn from_scene(scene: Scene, palette: Palette) -> Self {
        Self::wrap(scene, palette, EditMode::World)
    }

    fn wrap(scene: Scene, palette: Palette, mode: EditMode) -> Self {
        let inner = ProjectInner::new(scene, palette, mode);
        Self {
            inner: Arc::new(Mutex::new(inner)),
        }
    }

    /// Take over the whole document of another project, keeping shared handles valid.
    pub fn replace_with(&self, other: &Project) {
        let next = other.snapshot();
        self.with_inner_mut(|p| *p = next);
    }

    pub fn with_inner<R>(&self, f: impl FnOnce(&ProjectInner) -> R) -> R {
        f(&self.inner.lock())
    }

    pub fn with_inner_mut<R>(&self, f: impl FnOnce(&mut ProjectInner) -> R) -> R {
        f(&mut self.inner.lock())
    }

    pub fn snapshot(&self) -> ProjectInner {
        self.inner.lock().clone()
    }

    pub fn set_edit_mode(&self, mode: EditMode) {
        self.with_inner_mut(|p| p.edit_mode = mode);
    }

    pub fn set_active_model(&self, id: ModelId) -> bool {
        self.with_inner_mut(|p| {
            if id < p.scene.models.len() {
                p.active_model = id;
                true
            } else {
                false
            }
        })
    }

    pub fn select_node(&self, id: Option<NodeId>) {
        self.with_inner_mut(|p| {
            p.selected_node = id;
            let model = id.and_then(|n| p.scene.model_id_for_transform(n));
            p.active_model = model.unwrap_or(p.active_model);
        });
    }

    pub fn add_object(&self, name: &str, size: u32, translation: IVec3) -> Result<NodeId> {
        self.with_inner_mut(|p| {
            let model = VoxelModel::new(size, size, size)?;
            p.edit_mode = EditMode::World;
            Ok(p.place_object(name, model, translation))
        })
    }

    pub fn duplicate_active_object(&self, name: &str, translation: IVec3) -> Result<NodeId> {
        self.with_inner_mut(|p| {
            let model = p.model().clone();
            Ok(p.place_object(name, model, translation))
        })
    }

    pub fn set_object_translation(&self, node_id: NodeId, t: IVec3) -> bool {
        self.with_inner_mut(|p| p.scene.set_translation(node_id, t))
    }

    pub fn instances(&self) -> Vec<WorldInstance> {
        self.with_inner(|p| p.scene.collect_instances())
    }

    pub fn set_voxel(&self, x: i32, y: i32, z: i32, color: ColorIndex) -> Result<()> {
        self.with_inner_mut(|p| p.model_mut().set(x, y, z, color))
    }

    pub fn erase_voxel(&self, x: i32, y: i32, z: i32) -> Result<()> {
        self.set_voxel(x, y, z, 0)
    }

    pub fn fill_box(&self, min: IVec3, max: IVec3, color: ColorIndex) -> Result<usize> {
        self.with_inner_mut(|p| brush::fill_box_region(p.model_mut(), min, max, color))
    }

    pub fn fill_sphere(&self, center: IVec3, radius: u32, color: ColorIndex) -> Result<usize> {
        self.with_inner_mut(|p| brush::fill_sphere(p.model_mut(), center, radius, color))
    }

    pub fn flood_fill(&self, start: IVec3, color: ColorIndex) -> Result<usize> {
        self.with_inner_mut(|p| brush::flood_fill(p.model_mut(), start, color))
    }

    pub fn apply_brush(&self, center: IVec3) -> Result<usize> {
        self.with_inner_mut(|p| {
            let mut opts = p.brush;
            opts.color = p.active_color;
            brush::apply_brush(p.model_mut(), center, opts)
        })
    }

    pub fn set_palette_color(&self, index: u8, color: ColorRgba) -> Result<()> {
        self.with_inner_mut(|p| p.palette.set(index, color))
    }

    pub fn set_active_color(&self, index: ColorIndex) {
        self.with_inner_mut(|p| {
            if index != 0 {
                p.active_color = index;
                p.brush.color = index;
            }
        });
    }

    pub fn set_brush(&self, kind: BrushKind, radius: u32, mirror: MirrorAxes) {
        self.with_inner_mut(|p| {
            p.brush.kind = kind;
            p.brush.radius = radius;
            p.brush.mirror = mirror;
            p.brush.color = p.active_color;
        });
    }

    pub fn clear(&self) {
        self.with_inner_mut(|p| p.model_mut().clear());
    }

    pub fn resize(&self, sx: u32, sy: u32, sz: u32) -> Result<()> {
        self.with_inner_mut(|p| p.model_mut().resize(sx, sy, sz))
    }

    pub fn mirror(&self, axis: Axis) -> Result<()> {
        self.with_inner_mut(|p| brush::mirror_model(p.model_mut(), axis))
    }

    pub fn info_json(&self) -> serde_json::Value {
        self.with_inner(|p| {
            let (sx, sy, sz) = p.model().size();
            let objects: Vec<_> = p.scene.list_objects().iter().map(object_json).collect();
            serde_json::json!({
                "edit_mode": p.edit_mode,
                "active_model": p.active_model,
                "selected_node": p.selected_node,
                "model_count": p.scene.models.len(),
                "size": [sx, sy, sz],
                "voxel_count": p.model().voxel_count(),
                "active_color": p.active_color,
                "brush": p.brush,
                "objects": objects,
            })
        })
    }
}

/// Only visible objects are listed, hence the constant `hidden`.
fn object_json(o: &ObjectSummary) -> serde_json::Value {
    let t = o.translation;
    serde_json::json!({
        "id": o.id,
        "name": o.name,
        "translation": [t.x, t.y, t.z],
        "hidden": false,
        "model_id": o.model_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> Project {
        Project::new(8).unwrap()
    }

    fn voxels(p: &Project) -> usize {
        p.with_inner(|p| p.model().voxel_count())
    }

    #[test]
    fn editing_operations_change_the_active_model() {
        let p = project();
        p.set_voxel(0, 0, 0, 2).unwrap();
        p.fill_box(IVec3::ZERO, IVec3::new(1, 1, 0), 3).unwrap();
        assert_eq!(voxels(&p), 4);

        p.erase_voxel(0, 0, 0).unwrap();
        p.flood_fill(IVec3::new(1, 1, 0), 4).unwrap();
        p.fill_sphere(IVec3::new(4, 4, 4), 0, 5).unwrap();
        p.mirror(Axis::X).unwrap();
        p.resize(16, 16, 16).unwrap();
        assert_eq!(voxels(&p), 4);

        p.clear();
        assert_eq!(voxels(&p), 0);
    }

    #[test]
    fn the_brush_uses_the_active_color() {
        let p = project();
        p.set_brush(BrushKind::Box, 1, MirrorAxes::default());
        p.set_active_color(9);
        p.set_active_color(0);

        assert_eq!(p.apply_brush(IVec3::new(3, 3, 3)).unwrap(), 27);
        assert_eq!(p.with_inner(|p| p.model().get_or_empty(3, 3, 3)), 9);
    }

    #[test]
    fn adding_an_object_selects_it_and_switches_to_world_mode() {
        let p = project();

        let id = p.add_object("crate", 4, IVec3::new(9, 0, 0)).unwrap();

        let snap = p.snapshot();
        assert_eq!(snap.edit_mode, EditMode::World);
        assert_eq!(snap.active_model, 1);
        assert_eq!(snap.selected_node, Some(id));
        assert_eq!(snap.selected_translation(), Some(IVec3::new(9, 0, 0)));
    }

    #[test]
    fn selecting_and_moving_objects() {
        let p = project();
        let first = p.snapshot().selected_node.unwrap();
        p.add_object("b", 4, IVec3::ZERO).unwrap();

        p.select_node(Some(first));
        assert!(p.set_object_translation(first, IVec3::new(1, 2, 3)));

        assert_eq!(p.snapshot().active_model, 0);
        assert!(p.set_active_model(1));
        assert!(!p.set_active_model(2));
    }

    #[test]
    fn info_lists_size_and_objects() {
        let info = project().info_json();

        assert_eq!(info["size"], serde_json::json!([8, 8, 8]));
        assert_eq!(info["objects"][0]["name"], "object");
        assert_eq!(info["edit_mode"], "model");
    }

    #[test]
    fn replacing_keeps_existing_handles_in_sync() {
        let p = project();
        let handle = p.clone();
        let other = project();
        other.set_voxel(1, 1, 1, 1).unwrap();

        p.replace_with(&other);

        assert_eq!(voxels(&handle), 1);
    }

    #[test]
    fn edit_mode_names_parse() {
        assert_eq!("W".parse::<EditMode>().unwrap(), EditMode::World);
        assert_eq!("model".parse::<EditMode>().unwrap(), EditMode::Model);
        assert!("x".parse::<EditMode>().is_err());
    }
}
