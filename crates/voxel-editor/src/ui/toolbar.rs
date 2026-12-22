use super::panel;
use crate::dialogs::Dialogs;
use crate::editor::Editor;
use crate::theme;
use eframe::egui;
use voxel_core::EditMode;

pub fn show(ctx: &egui::Context, editor: &mut Editor, dialogs: &dyn Dialogs) {
    egui::TopBottomPanel::top("top")
        .exact_height(44.0)
        .frame(panel(egui::Margin::symmetric(12, 8)))
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| contents(ui, editor, dialogs));
        });
}

fn contents(ui: &mut egui::Ui, editor: &mut Editor, dialogs: &dyn Dialogs) {
    ui.label(
        egui::RichText::new("VOXEL")
            .strong()
            .color(theme::ACCENT)
            .size(15.0),
    );
    ui.add_space(12.0);
    file_buttons(ui, editor, dialogs);
    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    mode_toggle(ui, editor);
    ui.add_space(12.0);
    view_controls(ui, editor);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        document_name(ui, editor);
    });
}

fn file_button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(label)
            .fill(theme::BUTTON_BG)
            .min_size(egui::vec2(64.0, 26.0)),
    )
    .clicked()
}

fn file_buttons(ui: &mut egui::Ui, editor: &mut Editor, dialogs: &dyn Dialogs) {
    if file_button(ui, "Open") {
        open(editor, dialogs);
    }
    if file_button(ui, "Save") {
        editor.save();
    }
    if file_button(ui, "Reload") {
        editor.reload();
    }
    if file_button(ui, "Godot") {
        export(editor, dialogs);
    }
    ui.checkbox(&mut editor.auto_reload, "Auto")
        .on_hover_text("Reload when the .vox file changes (MCP generate / other tools)");
}

fn open(editor: &mut Editor, dialogs: &dyn Dialogs) {
    if let Some(path) = dialogs.pick_vox() {
        editor.open_file(path);
    }
}

fn export(editor: &mut Editor, dialogs: &dyn Dialogs) {
    if let Some(path) = dialogs.pick_export(&editor.export_name()) {
        editor.export_godot(&path);
    }
}

fn mode_toggle(ui: &mut egui::Ui, editor: &mut Editor) {
    let current = editor.mode();
    // The pair sits closer together. A nested row would push it off the toolbar's centre line.
    let spacing = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = 4.0;
    mode_button(ui, editor, "Model", EditMode::Model, current);
    ui.spacing_mut().item_spacing.x = spacing;
    mode_button(ui, editor, "World", EditMode::World, current);
}

fn mode_button(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    label: &str,
    mode: EditMode,
    current: EditMode,
) {
    let selected = mode == current;
    let fill = if selected {
        theme::ACCENT_DIM
    } else {
        theme::BUTTON_BG
    };
    let button = egui::Button::new(label).fill(fill).selected(selected);
    if ui.add(button).clicked() {
        editor.set_mode(mode);
    }
}

fn view_controls(ui: &mut egui::Ui, editor: &mut Editor) {
    if ui.checkbox(&mut editor.show_grid, "Grid").changed() {
        editor.scene_changed();
    }
    ui.checkbox(&mut editor.show_slice, "Slice");
    if ui
        .add(egui::Button::new("Frame").fill(theme::BUTTON_BG))
        .clicked()
    {
        editor.frame_camera();
    }
}

fn document_name(ui: &mut egui::Ui, editor: &Editor) {
    let unsaved = if editor.document.dirty {
        "  ·  unsaved"
    } else {
        ""
    };
    let text = format!("{}{unsaved}", editor.document.file_name());
    ui.label(egui::RichText::new(text).color(theme::MUTED).size(12.5))
        .on_hover_text(editor.document.path.display().to_string());
}
