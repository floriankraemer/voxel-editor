//! MagicaVoxel-style scene graph (world editor).
//! Nodes: Transform (nTRN) → Group (nGRP) | Shape (nSHP).

use crate::{IVec3, MvRotation, Result, VoxelModel};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub type NodeId = i32;
pub type ModelId = usize;

/// Deeper than any real scene; stops a cyclic graph from a damaged file.
const MAX_DEPTH: u32 = 64;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformNode {
    pub id: NodeId,
    pub name: String,
    pub hidden: bool,
    pub child: NodeId,
    pub translation: IVec3,
    pub rotation: MvRotation,
    pub layer_id: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupNode {
    pub id: NodeId,
    pub name: String,
    pub children: Vec<NodeId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShapeNode {
    pub id: NodeId,
    pub model_ids: Vec<ModelId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SceneNode {
    Transform(TransformNode),
    Group(GroupNode),
    Shape(ShapeNode),
}

impl SceneNode {
    pub fn id(&self) -> NodeId {
        match self {
            Self::Transform(n) => n.id,
            Self::Group(n) => n.id,
            Self::Shape(n) => n.id,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Transform(n) => &n.name,
            Self::Group(n) => &n.name,
            Self::Shape(_) => "",
        }
    }
}

impl TransformNode {
    pub fn unnamed(id: NodeId, child: NodeId) -> Self {
        Self {
            id,
            name: String::new(),
            hidden: false,
            child,
            translation: IVec3::ZERO,
            rotation: MvRotation::IDENTITY,
            layer_id: -1,
        }
    }
}

/// What a scene node passes down to its children while flattening.
#[derive(Clone, Copy)]
struct Inherited<'a> {
    translation: IVec3,
    rotation: MvRotation,
    hidden: bool,
    owner: NodeId,
    name: &'a str,
    depth: u32,
}

impl<'a> Inherited<'a> {
    const ORIGIN: Self = Self {
        translation: IVec3::ZERO,
        rotation: MvRotation::IDENTITY,
        hidden: false,
        owner: 0,
        name: "",
        depth: 0,
    };

    fn through(self, trn: &'a TransformNode) -> Self {
        Self {
            translation: self.translation + self.rotation.rotate_vec(trn.translation),
            rotation: self.rotation.compose(trn.rotation),
            hidden: self.hidden || trn.hidden,
            owner: trn.id,
            name: &trn.name,
            depth: self.depth,
        }
    }

    fn deeper(self) -> Self {
        Self {
            depth: self.depth + 1,
            ..self
        }
    }

    fn instance(self, model_id: ModelId) -> WorldInstance {
        WorldInstance {
            transform_id: self.owner,
            model_id,
            name: self.name.to_string(),
            translation: self.translation,
            rotation: self.rotation,
            hidden: self.hidden,
        }
    }
}

/// Flattened drawable instance in world space.
#[derive(Debug, Clone)]
pub struct WorldInstance {
    pub transform_id: NodeId,
    pub model_id: ModelId,
    pub name: String,
    pub translation: IVec3,
    pub rotation: MvRotation,
    pub hidden: bool,
}

impl WorldInstance {
    pub fn display_name(&self) -> String {
        if self.name.is_empty() {
            return format!("object_{}", self.transform_id);
        }
        self.name.clone()
    }
}

/// A visible object as listed in the world editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectSummary {
    pub id: NodeId,
    pub name: String,
    pub translation: IVec3,
    pub model_id: ModelId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scene {
    pub models: Vec<VoxelModel>,
    pub nodes: HashMap<NodeId, SceneNode>,
    pub root: NodeId,
    pub next_id: NodeId,
}

impl Scene {
    /// Single model at origin (backward-compatible default).
    pub fn from_single_model(model: VoxelModel) -> Self {
        let (trn_id, shape_id) = (0, 1);
        let mut scene = Self {
            models: vec![model],
            nodes: HashMap::new(),
            root: trn_id,
            next_id: 2,
        };
        scene.insert(SceneNode::Shape(ShapeNode {
            id: shape_id,
            model_ids: vec![0],
        }));
        scene.insert(SceneNode::Transform(TransformNode {
            name: "object".into(),
            ..TransformNode::unnamed(trn_id, shape_id)
        }));
        scene
    }

    pub fn new_empty_world(default_size: u32) -> Result<Self> {
        let model = VoxelModel::new(default_size, default_size, default_size)?;
        Ok(Self::from_single_model(model))
    }

    pub fn alloc_id(&mut self) -> NodeId {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn insert(&mut self, node: SceneNode) {
        self.nodes.insert(node.id(), node);
    }

    pub fn model(&self, id: ModelId) -> Option<&VoxelModel> {
        self.models.get(id)
    }

    pub fn model_mut(&mut self, id: ModelId) -> Option<&mut VoxelModel> {
        self.models.get_mut(id)
    }

    pub fn transform(&self, id: NodeId) -> Option<&TransformNode> {
        match self.nodes.get(&id)? {
            SceneNode::Transform(trn) => Some(trn),
            _ => None,
        }
    }

    fn transform_mut(&mut self, id: NodeId) -> Option<&mut TransformNode> {
        match self.nodes.get_mut(&id)? {
            SceneNode::Transform(trn) => Some(trn),
            _ => None,
        }
    }

    /// Flatten scene into drawable instances (world editor view).
    pub fn collect_instances(&self) -> Vec<WorldInstance> {
        let mut out = Vec::new();
        self.walk(self.root, Inherited::ORIGIN, &mut out);
        out
    }

    fn walk(&self, node_id: NodeId, parent: Inherited<'_>, out: &mut Vec<WorldInstance>) {
        let Some(node) = self.nodes.get(&node_id) else {
            return;
        };
        if parent.depth >= MAX_DEPTH {
            return;
        }
        let parent = parent.deeper();
        match node {
            SceneNode::Transform(trn) => self.walk(trn.child, parent.through(trn), out),
            SceneNode::Group(grp) => self.walk_all(&grp.children, parent, out),
            SceneNode::Shape(shp) => {
                out.extend(shp.model_ids.iter().map(|&mid| parent.instance(mid)))
            }
        }
    }

    fn walk_all(&self, ids: &[NodeId], parent: Inherited<'_>, out: &mut Vec<WorldInstance>) {
        for &id in ids {
            self.walk(id, parent, out);
        }
    }

    /// Ensure the root is Transform → Group so objects can be added beside each other.
    pub fn ensure_world_root(&mut self) {
        let Some(root) = self.transform(self.root) else {
            return;
        };
        if matches!(self.nodes.get(&root.child), Some(SceneNode::Group(_))) {
            return;
        }
        let group_id = self.alloc_id();
        let new_root = self.alloc_id();
        self.insert(SceneNode::Group(GroupNode {
            id: group_id,
            name: "root".into(),
            children: vec![self.root],
        }));
        self.insert(SceneNode::Transform(TransformNode::unnamed(
            new_root, group_id,
        )));
        self.root = new_root;
    }

    /// Add a new object: copy of model or empty, at translation.
    pub fn add_object(
        &mut self,
        name: impl Into<String>,
        model: VoxelModel,
        translation: IVec3,
    ) -> NodeId {
        self.ensure_world_root();
        let model_id = self.models.len();
        self.models.push(model);
        let shape_id = self.alloc_id();
        let trn_id = self.alloc_id();
        self.insert(SceneNode::Shape(ShapeNode {
            id: shape_id,
            model_ids: vec![model_id],
        }));
        self.insert(SceneNode::Transform(TransformNode {
            name: name.into(),
            translation,
            layer_id: 0,
            ..TransformNode::unnamed(trn_id, shape_id)
        }));
        self.attach_to_root_group(trn_id);
        trn_id
    }

    fn attach_to_root_group(&mut self, child: NodeId) {
        let Some(group_id) = self.transform(self.root).map(|t| t.child) else {
            return;
        };
        if let Some(SceneNode::Group(group)) = self.nodes.get_mut(&group_id) {
            group.children.push(child);
        }
    }

    fn update_transform(&mut self, id: NodeId, change: impl FnOnce(&mut TransformNode)) -> bool {
        let Some(trn) = self.transform_mut(id) else {
            return false;
        };
        change(trn);
        true
    }

    pub fn set_translation(&mut self, trn_id: NodeId, t: IVec3) -> bool {
        self.update_transform(trn_id, |trn| trn.translation = t)
    }

    pub fn set_hidden(&mut self, trn_id: NodeId, hidden: bool) -> bool {
        self.update_transform(trn_id, |trn| trn.hidden = hidden)
    }

    pub fn rename(&mut self, trn_id: NodeId, name: String) -> bool {
        self.update_transform(trn_id, |trn| trn.name = name)
    }

    /// Model id referenced by a transform (first shape model).
    pub fn model_id_for_transform(&self, trn_id: NodeId) -> Option<ModelId> {
        self.find_shape_model(self.transform(trn_id)?.child, 0)
    }

    fn find_shape_model(&self, node_id: NodeId, depth: u32) -> Option<ModelId> {
        if depth >= MAX_DEPTH {
            return None;
        }
        match self.nodes.get(&node_id)? {
            SceneNode::Shape(s) => s.model_ids.first().copied(),
            SceneNode::Group(g) => g
                .children
                .iter()
                .find_map(|&c| self.find_shape_model(c, depth + 1)),
            SceneNode::Transform(t) => self.find_shape_model(t.child, depth + 1),
        }
    }

    pub fn list_objects(&self) -> Vec<ObjectSummary> {
        self.collect_instances()
            .into_iter()
            .filter(|i| !i.hidden)
            .map(|i| ObjectSummary {
                id: i.transform_id,
                name: i.display_name(),
                translation: i.translation,
                model_id: i.model_id,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Project;

    fn scene() -> Scene {
        Scene::new_empty_world(4).unwrap()
    }

    #[test]
    fn flattened_instances_inherit_their_transform() {
        let project = Project::new(32).unwrap();
        project
            .duplicate_active_object("copy", IVec3::new(40, 0, 0))
            .unwrap();

        let instances = project.instances();

        let copy = instances.iter().find(|i| i.name == "copy").unwrap();
        assert_eq!(instances.len(), 2);
        assert_eq!(copy.translation, IVec3::new(40, 0, 0));
    }

    #[test]
    fn hidden_objects_are_not_listed_and_unnamed_ones_get_a_name() {
        let mut scene = scene();
        let empty = VoxelModel::new(1, 1, 1).unwrap();
        let id = scene.add_object("", empty, IVec3::ZERO);
        assert_eq!(scene.list_objects()[1].name, format!("object_{id}"));

        assert!(scene.set_hidden(id, true));

        assert_eq!(scene.list_objects().len(), 1);
    }

    #[test]
    fn only_transform_nodes_can_be_edited() {
        let mut scene = scene();

        assert!(scene.rename(0, "renamed".into()));
        assert!(!scene.set_translation(1, IVec3::ZERO));
        assert_eq!(scene.model_id_for_transform(0), Some(0));
        assert_eq!(scene.model_id_for_transform(1), None);
        assert_eq!(scene.nodes[&0].name(), "renamed");
        assert_eq!(scene.nodes[&1].name(), "");
    }

    #[test]
    fn a_cyclic_graph_terminates() {
        let mut scene = scene();
        scene.insert(SceneNode::Transform(TransformNode::unnamed(1, 0)));

        assert!(scene.collect_instances().is_empty());
        assert_eq!(scene.model_id_for_transform(0), None);
    }
}
