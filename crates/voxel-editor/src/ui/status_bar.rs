use crate::theme;
use eframe::egui;

const HELP: &str = "LMB paint  ·  Shift erase  ·  RMB orbit  ·  MMB pan  ·  scroll zoom";

pub fn show(ctx: &egui::Context, status: &str) {
    egui::TopBottomPanel::bottom("status")
        .exact_height(28.0)
        .frame(
            egui::Frame::new()
                .fill(theme::STATUS_BG)
                .inner_margin(egui::Margin::symmetric(12, 4)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(status).size(12.5));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(HELP).color(theme::MUTED).size(11.5));
                });
            });
        });
}
