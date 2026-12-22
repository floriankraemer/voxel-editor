//! Palette and, in the world editor, the object list.

use super::{opaque, panel, section_label, wide_button};
use crate::editor::Editor;
use crate::theme;
use eframe::egui;
use voxel_core::{EditMode, ObjectSummary};

/// Vertical distance between palette rows, and the gap included in it.
const ROW_PITCH: f32 = 21.0;
const ROW_GAP: f32 = 3.0;
/// Rows the palette keeps in the world editor, to leave room for the objects.
const WORLD_ROWS: f32 = 12.0;
/// Space below the palette for the "Clear model" button.
const BELOW_PALETTE: f32 = 44.0;

/// A whole number of swatch rows, so that none is cut in half.
pub(super) fn palette_height(available: f32, mode: EditMode) -> f32 {
    let mut rows = ((available - BELOW_PALETTE + ROW_GAP) / ROW_PITCH).floor();
    if mode == EditMode::World {
        rows = rows.min(WORLD_ROWS);
    }
    rows.max(3.0) * ROW_PITCH - ROW_GAP
}

pub fn show(ctx: &egui::Context, editor: &mut Editor) {
    let outline = egui::Stroke::new(1.0_f32, theme::BUTTON_BG);
    egui::SidePanel::left("tools")
        .default_width(248.0)
        .resizable(true)
        .frame(panel(egui::Margin::same(12)).stroke(outline))
        .show(ctx, |ui| {
            palette(ui, editor);
            ui.add_space(10.0);
            if wide_button(ui, "Clear model", theme::DANGER_BG).clicked() {
                editor.clear_model();
            }
            if editor.mode() == EditMode::World {
                objects(ui, editor);
                transform(ui, editor);
                new_object(ui, editor);
            }
        });
}

fn palette(ui: &mut egui::Ui, editor: &mut Editor) {
    let (active, model, colors) = editor.document.project.with_inner(|p| {
        let colors: Vec<_> = (1u8..=255)
            .map(|i| (i, opaque(p.palette.get(i).to_egui_rgba())))
            .collect();
        (p.active_color, p.active_model, colors)
    });
    section_label(ui, "PALETTE");
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("#{active}"))
                .color(theme::ACCENT)
                .strong(),
        );
        ui.label(
            egui::RichText::new(format!("model {model}"))
                .color(theme::MUTED)
                .size(12.0),
        );
    });
    ui.add_space(6.0);
    let height = palette_height(ui.available_height(), editor.mode());
    egui::ScrollArea::vertical()
        .max_height(height)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                for (index, color) in colors {
                    swatch(ui, editor, index, color, index == active);
                }
            });
        });
}

fn swatch(ui: &mut egui::Ui, editor: &mut Editor, index: u8, color: egui::Color32, active: bool) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(15.0, 15.0), egui::Sense::click());
    ui.painter().rect_filled(rect, 3.0, color);
    if active {
        ui.painter().rect_stroke(
            rect,
            3.0,
            egui::Stroke::new(1.5_f32, theme::ACCENT),
            egui::StrokeKind::Outside,
        );
    }
    if response.clicked() {
        editor.set_color(index);
    }
    response.on_hover_text(format!("Palette {index}"));
}

fn objects(ui: &mut egui::Ui, editor: &mut Editor) {
    let (objects, selected) = editor
        .document
        .project
        .with_inner(|p| (p.scene.list_objects(), p.selected_node));
    ui.add_space(14.0);
    section_label(ui, "OBJECTS");
    egui::ScrollArea::vertical()
        .max_height(160.0)
        .show(ui, |ui| {
            for object in &objects {
                object_row(ui, editor, object, selected == Some(object.id));
            }
        });
}

fn object_row(ui: &mut egui::Ui, editor: &mut Editor, object: &ObjectSummary, selected: bool) {
    let label = format!("{}  ·  m{}", object.name, object.model_id);
    let response = ui.selectable_label(selected, label);
    if response.clicked() {
        editor.select_object(object.id, &object.name);
    }
    let t = object.translation;
    response.on_hover_text(format!("id {}  t({},{},{})", object.id, t.x, t.y, t.z));
}

fn transform(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.add_space(8.0);
    section_label(ui, "TRANSFORM");
    ui.horizontal(|ui| {
        let t = &mut editor.translation;
        ui.add(egui::DragValue::new(&mut t.x).prefix("X "));
        ui.add(egui::DragValue::new(&mut t.y).prefix("Y "));
        ui.add(egui::DragValue::new(&mut t.z).prefix("Z "));
    });
    if wide_button(ui, "Apply translation", theme::ACCENT_DIM).clicked() {
        editor.apply_translation();
    }
}

fn new_object(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.add_space(8.0);
    let width = ui.available_width();
    ui.add(
        egui::TextEdit::singleline(&mut editor.new_object_name)
            .hint_text("object name")
            .desired_width(width),
    );
    ui.horizontal(|ui| {
        if ui.button("Add 32³").clicked() {
            editor.add_object();
        }
        if ui.button("Duplicate").clicked() {
            editor.duplicate_object();
        }
    });
}
