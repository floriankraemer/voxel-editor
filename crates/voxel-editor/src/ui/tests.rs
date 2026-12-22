use super::*;
use crate::editor::{Editor, HoverCell};
use egui::{Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use std::path::PathBuf;
use voxel_core::EditMode;

/// Answers every file dialog with the same folder.
struct FakeDialogs(PathBuf);

impl Dialogs for FakeDialogs {
    fn pick_vox(&self) -> Option<PathBuf> {
        Some(self.0.join("doc.vox"))
    }

    fn pick_export(&self, suggested_name: &str) -> Option<PathBuf> {
        Some(self.0.join(suggested_name))
    }
}

type App = Harness<'static, EditorApp>;

fn app() -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    let editor = Editor::open(dir.path().join("doc.vox"));
    let dialogs = Box::new(FakeDialogs(dir.path().to_path_buf()));
    let harness = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_state(
            |ctx, app: &mut EditorApp| app.show(ctx, None),
            EditorApp::new(editor, dialogs),
        );
    crate::theme::apply(&harness.ctx);
    (dir, harness)
}

fn click(harness: &mut App, label: &str) {
    harness.get_by_label(label).click();
    harness.run_steps(2);
}

fn status(harness: &App) -> &str {
    &harness.state().editor.status
}

fn voxels(harness: &App) -> usize {
    let project = &harness.state().editor.document.project;
    project.with_inner(|p| p.model().voxel_count())
}

/// Screen position of the demo cube's top, in the middle of the 3D view.
fn over_model(harness: &mut App) -> Pos2 {
    let camera = &mut harness.state_mut().editor.camera;
    camera.target = glam::Vec3::new(16.0, 16.0, 4.0);
    Pos2::new(844.0, 458.0)
}

fn button(harness: &mut App, at: Pos2, button: PointerButton, pressed: bool) {
    let modifiers = harness.input().modifiers;
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: at,
        button,
        pressed,
        modifiers,
    });
    harness.step();
}

fn move_to(harness: &mut App, at: Pos2) {
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(at));
    harness.step();
}

fn click_at(harness: &mut App, at: Pos2) {
    move_to(harness, at);
    button(harness, at, PointerButton::Primary, true);
    button(harness, at, PointerButton::Primary, false);
    harness.step();
}

fn drag(harness: &mut App, from: Pos2, with: PointerButton) {
    let to = from + egui::vec2(60.0, 20.0);
    move_to(harness, from);
    button(harness, from, with, true);
    move_to(harness, from + egui::vec2(30.0, 10.0));
    move_to(harness, to);
    button(harness, to, with, false);
}

#[test]
fn mode_buttons_line_up_with_the_other_toolbar_buttons() {
    let (_dir, harness) = app();
    let centre = |label| harness.get_by_label(label).rect().center().y;

    assert_eq!(centre("Model"), centre("Save"));
    assert_eq!(centre("World"), centre("Frame"));
}

#[test]
fn every_character_of_the_cursor_badge_has_a_glyph() {
    let (_dir, harness) = app();
    let font = egui::FontId::proportional(13.0);
    for (erase, from_solid) in [(true, true), (false, true), (false, false)] {
        let text = viewport_panel::badge_text(HoverCell {
            cell: voxel_core::IVec3::new(-1, 2, 3),
            erase,
            from_solid,
        });
        let missing: Vec<char> = text
            .chars()
            .filter(|c| !harness.ctx.fonts(|f| f.has_glyph(&font, *c)))
            .collect();
        assert!(missing.is_empty(), "{missing:?} in {text}");
    }
}

#[test]
fn the_palette_ends_on_a_whole_row() {
    let height = tool_panel::palette_height(200.0, EditMode::Model);

    assert_eq!(height, 7.0 * 21.0 - 3.0);
    assert_eq!(
        tool_panel::palette_height(2000.0, EditMode::World),
        12.0 * 21.0 - 3.0
    );
    assert!(tool_panel::palette_height(800.0, EditMode::Model) > 22.0 * 21.0);
}

#[test]
fn file_buttons_open_save_reload_and_export() {
    let (dir, mut harness) = app();

    click(&mut harness, "Save");
    assert!(status(&harness).starts_with("Saved "));
    click(&mut harness, "Reload");
    assert!(status(&harness).starts_with("Reloaded "));
    click(&mut harness, "Open");
    assert!(status(&harness).starts_with("Opened "));
    click(&mut harness, "Godot");
    assert!(status(&harness).starts_with("Exported Godot"));
    assert!(dir.path().join("doc.glb").exists());
}

#[test]
fn toolbar_toggles_switch_mode_grid_and_slice() {
    let (_dir, mut harness) = app();

    click(&mut harness, "World");
    assert_eq!(harness.state().editor.mode(), EditMode::World);
    click(&mut harness, "Model");
    assert_eq!(harness.state().editor.mode(), EditMode::Model);
    click(&mut harness, "Grid");
    assert!(!harness.state().editor.show_grid);
    click(&mut harness, "Auto");
    assert!(!harness.state().editor.auto_reload);
    click(&mut harness, "Frame");
    click(&mut harness, "Clear model");
    assert_eq!(voxels(&harness), 0);
    assert!(harness.query_by_label_contains("unsaved").is_some());
}

#[test]
fn the_world_panel_adds_duplicates_moves_and_selects_objects() {
    let (_dir, mut harness) = app();
    click(&mut harness, "World");

    click(&mut harness, "Add 32³");
    assert!(status(&harness).starts_with("added #"));
    click(&mut harness, "Duplicate");
    assert!(status(&harness).starts_with("duplicated #"));
    click(&mut harness, "Apply translation");
    click(&mut harness, "prop_b  ·  m1");
    assert_eq!(status(&harness), "selected prop_b");
}

#[test]
fn clicking_the_view_paints_and_shift_clicking_erases() {
    let (_dir, mut harness) = app();
    let at = over_model(&mut harness);
    let before = voxels(&harness);

    click_at(&mut harness, at);
    assert_eq!(voxels(&harness), before + 1, "{}", status(&harness));
    assert!(harness.state().editor.hover.is_some());

    harness.input_mut().modifiers = Modifiers::SHIFT;
    click_at(&mut harness, at);
    assert_eq!(voxels(&harness), before, "{}", status(&harness));
}

#[test]
fn dragging_paints_orbits_and_pans() {
    let (_dir, mut harness) = app();
    let at = over_model(&mut harness);
    let before = voxels(&harness);
    let camera = harness.state().editor.camera.clone();

    drag(&mut harness, at, PointerButton::Secondary);
    drag(&mut harness, at, PointerButton::Middle);

    let moved = &harness.state().editor.camera;
    assert_ne!(moved.yaw, camera.yaw);
    assert_ne!(moved.target, camera.target);
    assert_eq!(voxels(&harness), before);

    let at = over_model(&mut harness);
    drag(&mut harness, at, PointerButton::Primary);
    assert!(voxels(&harness) > before);
}

#[test]
fn the_slice_panel_and_palette_edit_the_model() {
    let (_dir, mut harness) = app();
    click(&mut harness, "Slice");
    harness.state_mut().editor.slice_z = 30;
    let before = voxels(&harness);

    let heading = harness.get_by_label("Z SLICE").rect();
    let grid = Pos2::new(heading.left() + 40.0, heading.bottom() + 120.0);
    click_at(&mut harness, grid);
    assert_eq!(voxels(&harness), before + 1);

    let index = harness.get_by_label("#1").rect();
    click_at(
        &mut harness,
        Pos2::new(index.left() + 26.0, index.bottom() + 14.0),
    );
    let color = harness
        .state()
        .editor
        .document
        .project
        .with_inner(|p| p.active_color);
    assert_eq!(color, 2);
}
