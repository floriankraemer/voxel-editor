use super::*;
use glam::Vec2;
use std::time::{Duration, Instant};

const VIEW: Vec2 = Vec2::new(800.0, 600.0);

fn editor() -> (tempfile::TempDir, Editor) {
    let dir = tempfile::tempdir().unwrap();
    let editor = Editor::open(dir.path().join("doc.vox"));
    (dir, editor)
}

/// Aimed at the middle of the view, which looks at the demo cube.
fn centre() -> Pointer {
    Pointer {
        position: VIEW / 2.0,
        viewport: VIEW,
    }
}

fn voxels(editor: &Editor) -> usize {
    editor
        .document
        .project
        .with_inner(|p| p.model().voxel_count())
}

fn aim_at_demo(editor: &mut Editor) {
    editor.camera.target = glam::Vec3::new(16.0, 16.0, 4.0);
}

#[test]
fn hovering_tracks_the_surface_and_clears_without_a_pointer() {
    let (_dir, mut editor) = editor();
    aim_at_demo(&mut editor);

    editor.hover_at(Some(centre()), false);
    let paint = editor.hover.unwrap();
    editor.hover_at(Some(centre()), true);
    let erase = editor.hover.unwrap();

    assert!(paint.from_solid && erase.from_solid && erase.erase);
    assert_ne!(paint.cell, erase.cell);
    editor.hover_at(None, false);
    assert!(editor.hover.is_none());
}

#[test]
fn painting_adds_a_voxel_on_the_surface_and_erasing_removes_one() {
    let (_dir, mut editor) = editor();
    aim_at_demo(&mut editor);
    editor.set_color(5);
    let before = voxels(&editor);

    editor.paint_at(centre(), false);
    assert_eq!(voxels(&editor), before + 1);
    assert!(editor.status.starts_with("paint ") && editor.status.ends_with("color 5"));

    editor.end_drag();
    editor.paint_at(centre(), true);
    assert_eq!(voxels(&editor), before);
    assert!(editor.status.starts_with("erase "));
    assert!(editor.document.dirty);
}

#[test]
fn painting_in_the_world_editor_focuses_the_hit_object() {
    let (_dir, mut editor) = editor();
    editor.set_mode(EditMode::World);
    editor.camera.target = glam::Vec3::new(56.0, 16.0, 4.0);
    editor.camera.yaw = 0.0;

    editor.paint_at(centre(), false);

    let active = editor.document.project.with_inner(|p| p.active_model);
    assert_eq!(active, 1);
    assert_eq!(editor.translation, IVec3::new(40, 0, 0));
    editor.hover_at(Some(centre()), false);
    assert!(
        editor.hover.unwrap().cell.x >= 40,
        "hover is in world space"
    );
}

#[test]
fn camera_gestures_mark_a_drag_until_it_ends() {
    let (_dir, mut editor) = editor();
    let (yaw, target) = (editor.camera.yaw, editor.camera.target);

    editor.orbit(Vec2::new(10.0, 0.0));
    editor.pan(Vec2::new(10.0, 10.0), 600.0);

    assert!(editor.is_orbiting());
    assert_ne!(editor.camera.yaw, yaw);
    assert_ne!(editor.camera.target, target);
    editor.end_drag();
    assert!(!editor.is_orbiting());
}

#[test]
fn switching_modes_reports_once_and_marks_the_scene_stale() {
    let (_dir, mut editor) = editor();
    editor.take_scene_changed();

    editor.set_mode(EditMode::World);
    assert_eq!(editor.status, "World editor");
    assert!(editor.take_scene_changed());

    editor.set_mode(EditMode::World);
    assert!(!editor.take_scene_changed());
    editor.set_mode(EditMode::Model);
    assert_eq!(editor.status, "Model editor");
}

#[test]
fn slices_and_clearing_edit_the_active_model() {
    let (_dir, mut editor) = editor();
    editor.slice_z = 30;
    let before = voxels(&editor);

    editor.paint_slice(1, 1, false);
    assert_eq!(voxels(&editor), before + 1);
    editor.paint_slice(1, 1, true);
    assert_eq!(voxels(&editor), before);
    editor.paint_slice(99, 1, false);
    editor.clear_model();
    assert_eq!(voxels(&editor), 0);
}

#[test]
fn world_objects_can_be_added_moved_selected_and_duplicated() {
    let (_dir, mut editor) = editor();
    editor.translation = IVec3::ZERO;

    editor.add_object();
    assert!(editor.status.starts_with("added #"));
    assert_eq!(editor.translation, IVec3::new(40, 0, 0));
    editor.translation = IVec3::new(1, 2, 3);
    editor.apply_translation();
    editor.duplicate_object();
    assert!(editor.status.starts_with("duplicated #"));
    assert_eq!(editor.translation, IVec3::new(41, 2, 3));

    let first = editor
        .document
        .project
        .with_inner(|p| p.scene.list_objects())[0]
        .id;
    editor.select_object(first, "object");
    assert_eq!(editor.status, "selected object");
    assert_eq!(editor.translation, IVec3::ZERO);
}

#[test]
fn framing_covers_the_furthest_object() {
    let (_dir, mut editor) = editor();
    let near = editor.camera.distance;
    editor.translation = IVec3::new(200, 0, 0);
    editor.add_object();

    editor.frame_camera();

    assert!(editor.camera.distance > near);
}

#[test]
fn saving_opening_and_reloading_report_their_outcome() {
    let (dir, mut editor) = editor();
    let saved = editor.document.path.clone();

    editor.clear_model();
    editor.save();
    assert!(editor.status.starts_with("Saved ") && !editor.document.dirty);
    editor.reload();
    assert!(editor.status.starts_with("Reloaded "));
    editor.open_file(saved.clone());
    assert!(editor.status.starts_with("Opened "));

    editor.open_file(dir.path().join("missing.vox"));
    assert!(editor.status.starts_with("Open failed"));
    std::fs::remove_file(&saved).unwrap();
    editor.reload();
    assert!(editor.status.starts_with("Reload failed"));
    editor.document.path = dir.path().join("no/such/doc.vox");
    editor.save();
    assert!(editor.status.starts_with("Save failed"));
}

#[test]
fn an_external_write_is_picked_up_unless_disabled() {
    let (_dir, mut editor) = editor();
    let path = editor.document.path.clone();
    let later = std::time::SystemTime::now() + Duration::from_secs(5);
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(later)
        .unwrap();
    let start = Instant::now();

    editor.auto_reload = false;
    editor.poll_disk(start);
    editor.auto_reload = true;
    editor.poll_disk(start);
    editor.poll_disk(start + Duration::from_secs(1));

    assert!(
        editor.status.starts_with("Auto-reloaded "),
        "{}",
        editor.status
    );
}

#[test]
fn an_external_write_over_unsaved_edits_warns() {
    let (_dir, mut editor) = editor();
    editor.clear_model();
    let later = std::time::SystemTime::now() + Duration::from_secs(5);
    std::fs::File::options()
        .write(true)
        .open(&editor.document.path)
        .unwrap()
        .set_modified(later)
        .unwrap();

    editor.poll_disk(Instant::now());

    assert!(editor.status.starts_with("File changed on disk"));
}

#[test]
fn export_uses_the_document_name_and_reports_failures() {
    let (dir, mut editor) = editor();

    assert_eq!(editor.export_name(), "doc.glb");
    editor.export_godot(&dir.path().join("out.glb"));
    assert!(
        editor.status.starts_with("Exported Godot"),
        "{}",
        editor.status
    );

    editor.clear_model();
    editor.set_mode(EditMode::World);
    let empty = Editor::open(dir.path().join("doc.vox"));
    let mut editor = empty;
    editor
        .document
        .project
        .replace_with(&voxel_core::Project::new(4).unwrap());
    editor.export_godot(&dir.path().join("empty.glb"));
    assert!(editor.status.starts_with("Godot export failed"));
}
