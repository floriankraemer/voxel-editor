//! Amanatides & Woo DDA voxel raycast.
//! Prefer the surface the ray reaches (first solid entered from empty / outside).
//! Empty volume fallback uses the *far* cell along the ray inside the bounds.

use glam::Vec3;
use voxel_core::{IVec3, ModelId, MvRotation, NodeId, VoxelModel, WorldInstance};

const MAX_STEPS: usize = 1024;

#[derive(Debug, Clone, Copy)]
pub struct Hit {
    /// Solid voxel under the cursor (or far empty cell when no solid).
    pub cell: IVec3,
    /// Adjacent empty cell for placement (toward camera / previous along ray).
    pub place: IVec3,
    /// Ray parameter at hit (world-comparable after instance transform).
    pub t: f32,
    pub from_solid: bool,
    pub transform_id: Option<NodeId>,
    pub model_id: Option<ModelId>,
}

#[derive(Debug, Clone, Copy)]
struct Ray {
    origin: Vec3,
    dir: Vec3,
    max_dist: f32,
}

impl Ray {
    fn new(origin: Vec3, dir: Vec3, max_dist: f32) -> Option<Self> {
        let dir = dir.normalize_or_zero();
        (dir.length_squared() >= 1e-8).then_some(Self {
            origin,
            dir,
            max_dist,
        })
    }

    /// The same ray seen from inside a placed object.
    fn into_local(self, t: IVec3, r: MvRotation) -> Self {
        let offset = self.origin - Vec3::from(t.to_f32());
        Self {
            origin: r.inverse_rotate(offset.to_array()).into(),
            dir: Vec3::from(r.inverse_rotate(self.dir.to_array())).normalize_or_zero(),
            max_dist: self.max_dist,
        }
    }
}

pub fn raycast(model: &VoxelModel, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<Hit> {
    cast(model, Ray::new(origin, dir, max_dist)?)
}

pub fn raycast_world(
    instances: &[WorldInstance],
    models: &[VoxelModel],
    origin: Vec3,
    dir: Vec3,
    max_dist: f32,
) -> Option<Hit> {
    let ray = Ray::new(origin, dir, max_dist)?;
    instances
        .iter()
        .filter(|i| !i.hidden)
        .filter_map(|i| hit_instance(i, models.get(i.model_id)?, ray))
        .reduce(|best, hit| if beats(&hit, &best) { hit } else { best })
}

/// Any solid beats the empty-volume fallback; among the same kind, the nearest wins.
fn beats(hit: &Hit, other: &Hit) -> bool {
    if hit.from_solid != other.from_solid {
        return hit.from_solid;
    }
    hit.t < other.t
}

fn hit_instance(instance: &WorldInstance, model: &VoxelModel, ray: Ray) -> Option<Hit> {
    let mut hit = cast(
        model,
        ray.into_local(instance.translation, instance.rotation),
    )?;
    // Convert local t to approximate world distance along the view ray.
    let centre = hit.cell.to_f32().map(|c| c + 0.5);
    let world =
        Vec3::from(instance.rotation.rotate(centre)) + Vec3::from(instance.translation.to_f32());
    hit.t = (world - ray.origin).dot(ray.dir).max(0.0);
    hit.transform_id = Some(instance.transform_id);
    hit.model_id = Some(instance.model_id);
    Some(hit)
}

fn cast(model: &VoxelModel, ray: Ray) -> Option<Hit> {
    let (enter, exit) = volume_span(model, ray)?;
    first_surface(model, ray, enter).or_else(|| far_cell(model, ray, enter, exit))
}

fn hit_at(cell: IVec3, place: IVec3, t: f32, from_solid: bool) -> Hit {
    Hit {
        cell,
        place,
        t,
        from_solid,
        transform_id: None,
        model_id: None,
    }
}

fn floor(p: Vec3) -> IVec3 {
    IVec3::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32)
}

fn is_solid(model: &VoxelModel, c: IVec3) -> bool {
    model.get_or_empty(c.x, c.y, c.z) != 0
}

/// Beyond the margin around the volume there is nothing left to hit.
fn far_outside(model: &VoxelModel, c: IVec3) -> bool {
    let (sx, sy, sz) = model.size();
    let outside = |v: i32, size: u32| v < -2 || v > size as i32 + 1;
    outside(c.x, sx) || outside(c.y, sy) || outside(c.z, sz)
}

/// First solid entered from empty/outside along the ray (skips solids at ray origin).
fn first_surface(model: &VoxelModel, ray: Ray, enter: f32) -> Option<Hit> {
    // March from just outside the entry face: the camera is usually far from the volume.
    let start = (enter - 1e-3).max(0.0);
    let mut dda = Dda::new(ray.origin + ray.dir * start, ray.dir);
    let mut previous = dda.cell;
    // Starting inside a solid, ignore it until the ray leaves, so hover isn't stuck.
    let mut seen_empty = !is_solid(model, dda.cell);

    for _ in 0..MAX_STEPS {
        let t = start + dda.t;
        if t > ray.max_dist || (far_outside(model, dda.cell) && dda.t > 0.01) {
            return None;
        }
        let solid = is_solid(model, dda.cell);
        if solid && seen_empty {
            return Some(hit_at(dda.cell, previous, t, true));
        }
        seen_empty |= !solid;
        previous = dda.cell;
        dda.advance();
    }
    None
}

/// No solid along ray: place on the *farthest* empty cell still inside the volume.
fn far_cell(model: &VoxelModel, ray: Ray, enter: f32, exit: f32) -> Option<Hit> {
    let end = exit.min(ray.max_dist);
    if end < 0.0 || enter > ray.max_dist {
        return None;
    }
    // Step slightly back from the exit face so we stay inside.
    let t = (end - 1e-3).max(enter + 1e-3);
    let cell = floor(ray.origin + ray.dir * t);
    model
        .in_bounds(cell.x, cell.y, cell.z)
        .then(|| hit_at(cell, cell, t, false))
}

/// Walks the grid one cell boundary at a time.
struct Dda {
    cell: IVec3,
    step: [i32; 3],
    next: Vec3,
    delta: Vec3,
    t: f32,
}

impl Dda {
    fn new(origin: Vec3, dir: Vec3) -> Self {
        let cell = floor(origin);
        let corner = [cell.x, cell.y, cell.z];
        Self {
            cell,
            step: dir.to_array().map(|d| if d >= 0.0 { 1 } else { -1 }),
            next: Vec3::from(std::array::from_fn(|i| {
                first_boundary(origin[i], dir[i], corner[i])
            })),
            delta: Vec3::from(dir.to_array().map(boundary_spacing)),
            t: 0.0,
        }
    }

    fn advance(&mut self) {
        let axis = self.nearest_axis();
        self.t = self.next[axis];
        self.next[axis] += self.delta[axis];
        let mut cell = [self.cell.x, self.cell.y, self.cell.z];
        cell[axis] += self.step[axis];
        self.cell = IVec3::new(cell[0], cell[1], cell[2]);
    }

    fn nearest_axis(&self) -> usize {
        let Vec3 { x, y, z } = self.next;
        if x < y && x < z {
            return 0;
        }
        if x >= y && y < z {
            return 1;
        }
        2
    }
}

fn boundary_spacing(d: f32) -> f32 {
    if d.abs() < 1e-8 {
        return f32::INFINITY;
    }
    (1.0 / d).abs()
}

fn first_boundary(origin: f32, d: f32, cell: i32) -> f32 {
    if d.abs() < 1e-8 {
        return f32::INFINITY;
    }
    let boundary = if d > 0.0 { cell + 1 } else { cell };
    (boundary as f32 - origin) / d
}

/// Where the ray enters and leaves the volume's bounding box.
fn volume_span(model: &VoxelModel, ray: Ray) -> Option<(f32, f32)> {
    let (sx, sy, sz) = model.size();
    let size = [sx as f32, sy as f32, sz as f32];
    let mut span = (f32::NEG_INFINITY, f32::INFINITY);
    for (axis, max) in size.into_iter().enumerate() {
        let (near, far) = slab(ray.origin[axis], ray.dir[axis], max)?;
        span = (span.0.max(near), span.1.min(far));
    }
    // A ray starting inside enters at 0.
    let enter = span.0.max(0.0);
    (span.0 <= span.1 && span.1 >= enter).then_some((enter, span.1))
}

/// The ray parameters between the planes 0 and `max` of one axis.
fn slab(origin: f32, d: f32, max: f32) -> Option<(f32, f32)> {
    if d.abs() < 1e-8 {
        let inside = (0.0..=max).contains(&origin);
        return inside.then_some((f32::NEG_INFINITY, f32::INFINITY));
    }
    let (a, b) = (-origin / d, (max - origin) / d);
    Some((a.min(b), a.max(b)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxel_core::Project;

    fn single_voxel() -> VoxelModel {
        let mut model = VoxelModel::new(8, 8, 8).unwrap();
        model.set(4, 4, 4, 1).unwrap();
        model
    }

    fn down_from(x: f32, y: f32, z: f32) -> Option<Hit> {
        raycast(&single_voxel(), Vec3::new(x, y, z), Vec3::NEG_Z, 500.0)
    }

    #[test]
    fn hits_the_near_surface_from_a_camera_far_outside_the_volume() {
        let hit = down_from(4.5, 4.5, 100.0).unwrap();

        assert!(hit.from_solid);
        assert_eq!(hit.cell, IVec3::new(4, 4, 4));
        assert_eq!(hit.place, IVec3::new(4, 4, 5));
        assert!((hit.t - 95.0).abs() < 0.01, "t = {}", hit.t);
    }

    #[test]
    fn side_faces_report_the_neighbour_on_that_side() {
        let from = Vec3::new(-20.0, 4.5, 4.5);

        let hit = raycast(&single_voxel(), from, Vec3::X, 500.0).unwrap();

        assert_eq!(hit.place, IVec3::new(3, 4, 4));
    }

    #[test]
    fn an_empty_column_falls_back_to_the_far_cell() {
        let hit = down_from(1.5, 1.5, 100.0).unwrap();

        assert!(!hit.from_solid);
        assert_eq!(hit.cell, IVec3::new(1, 1, 0));
        assert_eq!(hit.place, hit.cell);
    }

    #[test]
    fn a_ray_starting_inside_a_solid_looks_past_it() {
        let hit = down_from(4.5, 4.5, 4.5).unwrap();

        assert!(!hit.from_solid);
        assert_eq!(hit.cell, IVec3::new(4, 4, 0));
    }

    #[test]
    fn misses_and_degenerate_rays_find_nothing() {
        let model = single_voxel();

        assert!(down_from(20.0, 20.0, 100.0).is_none());
        assert!(raycast(&model, Vec3::ZERO, Vec3::ZERO, 10.0).is_none());
        assert!(raycast(&model, Vec3::new(4.5, 4.5, 100.0), Vec3::NEG_Z, 10.0).is_none());
        assert!(raycast(&model, Vec3::new(4.5, 4.5, 100.0), Vec3::Z, 500.0).is_none());
    }

    #[test]
    fn the_nearest_visible_object_wins_in_the_world() {
        let project = Project::new(8).unwrap();
        project.set_voxel(4, 4, 4, 1).unwrap();
        let above = project
            .duplicate_active_object("above", IVec3::new(0, 0, 20))
            .unwrap();
        let cast = |project: &Project| {
            let snap = project.snapshot();
            let origin = Vec3::new(4.5, 4.5, 100.0);
            let instances = snap.scene.collect_instances();
            raycast_world(&instances, &snap.scene.models, origin, Vec3::NEG_Z, 500.0).unwrap()
        };

        assert_eq!(cast(&project).transform_id, Some(above));
        project.with_inner_mut(|p| p.scene.set_hidden(above, true));
        assert_eq!(cast(&project).model_id, Some(0));
    }
}
