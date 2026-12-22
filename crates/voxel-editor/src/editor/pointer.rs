//! Pointing at the 3D view: hover, painting and camera gestures.

use super::Editor;
use crate::raycast::{self, Hit};
use glam::Vec2;
use voxel_core::{local_to_world, EditMode, IVec3, ProjectInner};

/// Pointer position and viewport size, both relative to the viewport's corner.
#[derive(Debug, Clone, Copy)]
pub struct Pointer {
    pub position: Vec2,
    pub viewport: Vec2,
}

#[derive(Debug, Clone, Copy)]
pub struct HoverCell {
    /// Cell shown by the ghost (ray reach: solid face or far empty).
    pub cell: IVec3,
    pub erase: bool,
    pub from_solid: bool,
}

struct Pick {
    hit: Hit,
    /// World-space cells of the surface the ray reaches and of the paint neighbour.
    hit_world: IVec3,
    place_world: IVec3,
}

impl Editor {
    fn pick(&self, pointer: Pointer) -> Option<Pick> {
        let (origin, dir) = self.camera.screen_ray(pointer.position, pointer.viewport);
        let max_dist = self.camera.distance * 4.0;
        let snap = self.document.project.snapshot();
        if snap.edit_mode == EditMode::Model {
            let hit = raycast::raycast(snap.model(), origin, dir, max_dist)?;
            return Some(Pick {
                hit_world: hit.cell,
                place_world: hit.place,
                hit,
            });
        }
        let instances = snap.scene.collect_instances();
        let hit = raycast::raycast_world(&instances, &snap.scene.models, origin, dir, max_dist)?;
        Some(to_world(&snap, hit))
    }

    pub fn hover_at(&mut self, pointer: Option<Pointer>, erase: bool) {
        self.hover = pointer.and_then(|p| self.pick(p)).map(|pick| {
            // Painting previews the empty neighbour of a solid face; erasing, and
            // pointing into empty space, preview the cell the ray reaches.
            let paint_beside = !erase && pick.hit.from_solid;
            HoverCell {
                cell: if paint_beside {
                    pick.place_world
                } else {
                    pick.hit_world
                },
                erase,
                from_solid: pick.hit.from_solid,
            }
        });
    }

    pub fn paint_at(&mut self, pointer: Pointer, erase: bool) {
        let Some(pick) = self.pick(pointer) else {
            return;
        };
        let cell = if erase {
            pick.hit_world
        } else {
            pick.place_world
        };
        // Snap: only apply once per cell while dragging.
        if self.stroke_cell.replace(cell) == Some(cell) {
            return;
        }
        self.focus_hit_object(&pick.hit);
        self.apply(&pick.hit, erase);
    }

    /// Painting in the world editor edits the object under the pointer.
    fn focus_hit_object(&mut self, hit: &Hit) {
        if self.mode() != EditMode::World {
            return;
        }
        if let Some(id) = hit.transform_id {
            self.document.project.select_node(Some(id));
            self.sync_translation();
        }
        if let Some(model) = hit.model_id {
            self.document.project.set_active_model(model);
        }
    }

    fn apply(&mut self, hit: &Hit, erase: bool) {
        let project = &self.document.project;
        let color = project.with_inner(|p| p.active_color);
        let (cell, value) = if erase {
            (hit.cell, 0)
        } else {
            (hit.place, color)
        };
        if project.set_voxel(cell.x, cell.y, cell.z, value).is_err() {
            return;
        }
        let at = format!("{}, {}, {}", cell.x, cell.y, cell.z);
        self.status = if erase {
            format!("erase  {at}")
        } else {
            format!("paint  {at}  ·  color {color}")
        };
        self.edited();
    }

    /// The next paint may hit the same cell again.
    pub fn restart_stroke(&mut self) {
        self.stroke_cell = None;
    }

    pub fn end_drag(&mut self) {
        self.orbiting = false;
        self.restart_stroke();
    }

    /// True while a camera drag is in progress, which must not paint on release.
    pub fn is_orbiting(&self) -> bool {
        self.orbiting
    }

    pub fn orbit(&mut self, delta: Vec2) {
        self.orbiting = true;
        self.camera.orbit(Vec2::new(delta.x, -delta.y));
    }

    pub fn pan(&mut self, delta: Vec2, viewport_height: f32) {
        self.orbiting = true;
        self.camera.pan(delta, viewport_height);
    }
}

fn to_world(snap: &ProjectInner, hit: Hit) -> Pick {
    let instance = snap
        .scene
        .collect_instances()
        .into_iter()
        .find(|i| Some(i.transform_id) == hit.transform_id && Some(i.model_id) == hit.model_id);
    let world = |local: IVec3| match &instance {
        Some(i) => local_to_world(local, i.translation, i.rotation),
        None => local,
    };
    Pick {
        hit_world: world(hit.cell),
        place_world: world(hit.place),
        hit,
    }
}
