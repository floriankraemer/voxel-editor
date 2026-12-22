//! The window: panels around a 3D viewport.

mod slice_panel;
mod status_bar;
mod tool_panel;
mod toolbar;
mod viewport_panel;

use crate::dialogs::Dialogs;
use crate::editor::Editor;
use crate::theme;
use crate::viewport::Viewport3D;
use eframe::egui;
use std::sync::Arc;
use std::time::{Duration, Instant};

const DISK_POLL: Duration = Duration::from_millis(250);

pub struct EditorApp {
    pub editor: Editor,
    viewport: Viewport3D,
    dialogs: Box<dyn Dialogs>,
}

impl EditorApp {
    pub fn new(editor: Editor, dialogs: Box<dyn Dialogs>) -> Self {
        Self {
            editor,
            viewport: Viewport3D::default(),
            dialogs,
        }
    }

    /// One frame of the whole window; `gl` is absent in headless tests.
    pub fn show(&mut self, ctx: &egui::Context, gl: Option<&Arc<glow::Context>>) {
        self.watch_disk(ctx);
        toolbar::show(ctx, &mut self.editor, self.dialogs.as_ref());
        status_bar::show(ctx, &self.editor.status);
        tool_panel::show(ctx, &mut self.editor);
        if self.editor.show_slice {
            slice_panel::show(ctx, &mut self.editor);
        }
        viewport_panel::show(ctx, &mut self.editor, &self.viewport, gl);
    }

    fn watch_disk(&mut self, ctx: &egui::Context) {
        if !self.editor.auto_reload {
            return;
        }
        ctx.request_repaint_after(DISK_POLL);
        self.editor.poll_disk(Instant::now());
    }
}

impl eframe::App for EditorApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.show(ctx, frame.gl());
    }

    fn on_exit(&mut self, gl: Option<&glow::Context>) {
        if let Some(gl) = gl {
            self.viewport.destroy(gl);
        }
    }
}

fn panel(margin: egui::Margin) -> egui::Frame {
    egui::Frame::new()
        .fill(theme::PANEL_BG)
        .inner_margin(margin)
}

fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .size(11.0)
            .color(theme::MUTED)
            .strong(),
    );
    ui.add_space(4.0);
}

/// A full-width panel button.
fn wide_button(ui: &mut egui::Ui, label: &str, fill: egui::Color32) -> egui::Response {
    let width = ui.available_width();
    ui.add(
        egui::Button::new(label)
            .fill(fill)
            .min_size(egui::vec2(width, 28.0)),
    )
}

fn opaque([r, g, b, _]: [f32; 4]) -> egui::Color32 {
    let byte = |c: f32| (c * 255.0) as u8;
    egui::Color32::from_rgb(byte(r), byte(g), byte(b))
}

#[cfg(test)]
mod tests;
