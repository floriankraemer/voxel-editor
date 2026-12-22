//! Cross-platform voxel editor — polished Model/World UI + draw UX.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod camera;
mod dialogs;
mod document;
mod editor;
mod mesh;
mod paths;
mod raycast;
mod scene_view;
mod theme;
mod ui;
mod viewport;
mod watcher;

use eframe::egui;

const TITLE: &str = "Voxel Editor";

fn load_app_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("app icon png")
}

fn main() -> eframe::Result {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_title(TITLE)
            .with_icon(load_app_icon()),
        depth_buffer: 24,
        ..Default::default()
    };
    eframe::run_native(
        TITLE,
        native_options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            let editor = editor::Editor::open(paths::resolve_project_path());
            let dialogs = Box::new(dialogs::NativeDialogs);
            Ok(Box::new(ui::EditorApp::new(editor, dialogs)))
        }),
    )
}
