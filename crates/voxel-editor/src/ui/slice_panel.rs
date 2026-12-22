//! A 2D grid editing one Z layer of the active model.

use super::{opaque, panel, section_label};
use crate::editor::Editor;
use eframe::egui;

const CELL: f32 = 8.0;

/// Maps between grid cells and screen positions; row 0 is at the bottom.
struct Grid {
    rect: egui::Rect,
    width: i32,
    height: i32,
}

impl Grid {
    fn cell_rect(&self, x: i32, y: i32) -> egui::Rect {
        let offset = egui::vec2(x as f32, (self.height - 1 - y) as f32) * CELL;
        egui::Rect::from_min_size(self.rect.min + offset, egui::Vec2::splat(CELL - 1.0))
    }

    fn cell_at(&self, position: egui::Pos2) -> Option<(i32, i32)> {
        let local = (position - self.rect.min) / CELL;
        let x = local.x.floor() as i32;
        let y = self.height - 1 - local.y.floor() as i32;
        ((0..self.width).contains(&x) && (0..self.height).contains(&y)).then_some((x, y))
    }
}

pub fn show(ctx: &egui::Context, editor: &mut Editor) {
    egui::SidePanel::right("slice")
        .default_width(280.0)
        .frame(panel(egui::Margin::same(10)))
        .show(ctx, |ui| contents(ui, editor));
}

fn contents(ui: &mut egui::Ui, editor: &mut Editor) {
    section_label(ui, "Z SLICE");
    let (sx, sy, sz) = editor.document.project.with_inner(|p| p.model().size());
    ui.add(egui::Slider::new(&mut editor.slice_z, 0..=(sz as i32 - 1)).text("Z"));
    let desired = egui::vec2(sx as f32, sy as f32) * CELL;
    let (rect, response) = ui.allocate_exact_size(desired, egui::Sense::click_and_drag());
    let grid = Grid {
        rect,
        width: sx as i32,
        height: sy as i32,
    };
    draw(&ui.painter_at(rect), &grid, editor);
    let erase = ui.input(|i| i.modifiers.shift);
    paint(editor, &grid, &response, erase);
}

fn draw(painter: &egui::Painter, grid: &Grid, editor: &Editor) {
    painter.rect_filled(grid.rect, 4.0, egui::Color32::from_rgb(16, 18, 21));
    let snap = editor.document.project.snapshot();
    let cells = (0..grid.height).flat_map(|y| (0..grid.width).map(move |x| (x, y)));
    for (x, y) in cells {
        let index = snap.model().get_or_empty(x, y, editor.slice_z);
        if index == 0 {
            continue;
        }
        let color = opaque(snap.palette.get(index).to_egui_rgba());
        painter.rect_filled(grid.cell_rect(x, y), 1.0, color);
    }
}

fn paint(editor: &mut Editor, grid: &Grid, response: &egui::Response, erase: bool) {
    if !(response.dragged() || response.clicked()) {
        return;
    }
    let cell = response
        .interact_pointer_pos()
        .and_then(|p| grid.cell_at(p));
    if let Some((x, y)) = cell {
        editor.paint_slice(x, y, erase);
    }
}
