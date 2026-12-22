//! World editor commands.

use super::Editor;
use voxel_core::{IVec3, NodeId, Result};

const NEW_OBJECT_SIZE: u32 = 32;
/// New objects appear this far along X from the current translation.
const NEW_OBJECT_OFFSET: i32 = 40;

impl Editor {
    pub fn sync_translation(&mut self) {
        let selected = self
            .document
            .project
            .with_inner(|p| p.selected_translation());
        self.translation = selected.unwrap_or(self.translation);
    }

    pub fn select_object(&mut self, id: NodeId, name: &str) {
        self.document.project.select_node(Some(id));
        self.sync_translation();
        self.status = format!("selected {name}");
    }

    pub fn apply_translation(&mut self) {
        let project = &self.document.project;
        let Some(id) = project.with_inner(|p| p.selected_node) else {
            return;
        };
        project.set_object_translation(id, self.translation);
        self.edited();
    }

    pub fn add_object(&mut self) {
        let at = self.spawn_point();
        let added = self
            .document
            .project
            .add_object(&self.new_object_name, NEW_OBJECT_SIZE, at);
        self.after_adding(added, "added");
    }

    pub fn duplicate_object(&mut self) {
        let at = self.spawn_point();
        let name = format!("{}_copy", self.new_object_name);
        let added = self.document.project.duplicate_active_object(&name, at);
        self.after_adding(added, "duplicated");
    }

    fn spawn_point(&self) -> IVec3 {
        self.translation + IVec3::new(NEW_OBJECT_OFFSET, 0, 0)
    }

    fn after_adding(&mut self, added: Result<NodeId>, verb: &str) {
        let Ok(id) = added else {
            return;
        };
        self.sync_translation();
        self.edited();
        self.status = format!("{verb} #{id}");
    }
}
