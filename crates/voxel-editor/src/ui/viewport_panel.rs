//! The 3D view: pointer input, the scene and its on-screen labels.

use crate::editor::{Editor, HoverCell, Pointer};
use crate::scene_view;
use crate::theme;
use crate::viewport::Viewport3D;
use eframe::egui;
use glam::Vec2;
use std::sync::Arc;

pub fn show(
    ctx: &egui::Context,
    editor: &mut Editor,
    viewport: &Viewport3D,
    gl: Option<&Arc<glow::Context>>,
) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::VIEWPORT_BG))
        .show(ctx, |ui| {
            let size = ui.available_size();
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
            hover(ui, editor, rect, &response);
            gestures(ui, editor, rect, &response);
            draw(ui, editor, viewport, rect, gl);
            let painter = ui.painter_at(rect);
            summary(&painter, editor, rect);
            if let Some(hover) = editor.hover {
                badge(&painter, hover, rect);
            }
        });
}

fn pointer(rect: egui::Rect, position: egui::Pos2) -> Pointer {
    let local = position - rect.min;
    Pointer {
        position: Vec2::new(local.x, local.y),
        viewport: Vec2::new(rect.width(), rect.height()),
    }
}

fn hover(ui: &egui::Ui, editor: &mut Editor, rect: egui::Rect, response: &egui::Response) {
    if !response.hovered() {
        editor.hover = None;
        return;
    }
    let (scroll, erase) = ui.input(|i| (i.smooth_scroll_delta.y, i.modifiers.shift));
    if scroll.abs() > 0.0 {
        editor.camera.zoom(scroll / 40.0);
    }
    editor.hover_at(response.hover_pos().map(|p| pointer(rect, p)), erase);
    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
}

/// Right drag (or Alt) orbits, middle drag (or Ctrl) pans, left paints.
fn gestures(ui: &egui::Ui, editor: &mut Editor, rect: egui::Rect, response: &egui::Response) {
    let modifiers = ui.input(|i| i.modifiers);
    let primary = response.dragged_by(egui::PointerButton::Primary);
    let delta = Vec2::new(response.drag_delta().x, response.drag_delta().y);
    let at = response.interact_pointer_pos().map(|p| pointer(rect, p));

    if response.dragged_by(egui::PointerButton::Secondary) || (primary && modifiers.alt) {
        editor.orbit(delta);
    } else if response.dragged_by(egui::PointerButton::Middle) || (primary && modifiers.command) {
        editor.pan(delta, rect.height());
    } else if let (true, Some(at)) = (primary, at) {
        editor.paint_at(at, modifiers.shift);
    }

    let clicked = response.clicked_by(egui::PointerButton::Primary);
    if clicked && !modifiers.alt && !editor.is_orbiting() {
        editor.restart_stroke();
        if let Some(at) = at {
            editor.paint_at(at, modifiers.shift);
        }
    }
    if response.drag_started() {
        editor.restart_stroke();
    }
    if response.drag_stopped() {
        editor.end_drag();
    }
}

fn draw(
    ui: &egui::Ui,
    editor: &mut Editor,
    viewport: &Viewport3D,
    rect: egui::Rect,
    gl: Option<&Arc<glow::Context>>,
) {
    let Some(gl) = gl else {
        return;
    };
    let snap = editor.document.project.snapshot();
    let scene = editor
        .take_scene_changed()
        .then(|| scene_view::scene(&snap, editor.show_grid));
    let cursor = scene_view::cursor(&snap, editor.hover);
    viewport.upload(gl, scene.as_ref(), &cursor);
    let callback = viewport.paint_callback(rect, editor.camera.clone(), cursor.ghost_alpha);
    ui.painter().add(callback);
}

fn summary(painter: &egui::Painter, editor: &Editor, rect: egui::Rect) {
    let text = editor.document.project.with_inner(|p| {
        let (sx, sy, sz) = p.model().size();
        format!(
            "{:?}  ·  {sx}×{sy}×{sz}  ·  {} voxels  ·  models {}",
            p.edit_mode,
            p.model().voxel_count(),
            p.scene.models.len()
        )
    });
    painter.text(
        rect.left_top() + egui::vec2(14.0, 12.0),
        egui::Align2::LEFT_TOP,
        text,
        egui::FontId::proportional(12.5),
        egui::Color32::from_rgba_unmultiplied(200, 210, 220, 210),
    );
}

pub(super) fn badge_text(hover: HoverCell) -> String {
    let tag = match (hover.erase, hover.from_solid) {
        (true, _) => "ERASE",
        (false, true) => "PLACE",
        (false, false) => "PLACE · far",
    };
    let c = hover.cell;
    format!("{tag}  ·  {}, {}, {}   (snap)", c.x, c.y, c.z)
}

fn badge(painter: &egui::Painter, hover: HoverCell, rect: egui::Rect) {
    let color = if hover.erase {
        theme::DANGER
    } else {
        theme::ACCENT
    };
    let font = egui::FontId::proportional(13.0);
    let galley = painter.layout_no_wrap(badge_text(hover), font, color);
    let position = rect.left_bottom() + egui::vec2(14.0, -36.0);
    let background = egui::Rect::from_min_size(
        position - egui::vec2(8.0, 4.0),
        galley.size() + egui::vec2(16.0, 10.0),
    );
    let fill = egui::Color32::from_rgba_unmultiplied(12, 14, 18, 200);
    painter.rect_filled(background, 6.0, fill);
    painter.galley(position, galley, color);
}
