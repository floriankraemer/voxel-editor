//! Native file pickers, behind a trait so the UI can be driven without one.

use std::path::PathBuf;

pub trait Dialogs {
    fn pick_vox(&self) -> Option<PathBuf>;
    fn pick_export(&self, suggested_name: &str) -> Option<PathBuf>;
}

pub struct NativeDialogs;

impl Dialogs for NativeDialogs {
    fn pick_vox(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("MagicaVoxel", &["vox"])
            .pick_file()
    }

    fn pick_export(&self, suggested_name: &str) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("Godot / glTF Binary", &["glb"])
            .set_file_name(suggested_name)
            .save_file()
    }
}
