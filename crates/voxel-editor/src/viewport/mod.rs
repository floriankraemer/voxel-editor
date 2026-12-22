//! OpenGL (glow) mesh renderer for egui paint callbacks.

mod buffers;
mod gpu;
mod programs;
mod shaders;

use crate::camera::OrbitCamera;
use crate::scene_view::{Cursor, SceneGeometry};
use gpu::ViewportGpu;
use parking_lot::Mutex;
use std::sync::Arc;

#[derive(Default)]
pub struct Viewport3D {
    gpu: Arc<Mutex<Option<ViewportGpu>>>,
}

impl Viewport3D {
    /// Upload what changed. `scene` is `None` while the document is unchanged.
    pub fn upload(&self, gl: &glow::Context, scene: Option<&SceneGeometry>, cursor: &Cursor) {
        let mut slot = self.gpu.lock();
        // SAFETY: egui calls this from its update pass, where `gl` is current.
        unsafe {
            if slot.is_none() {
                *slot = ViewportGpu::new(gl)
                    .map_err(|e| eprintln!("viewport gpu init failed: {e}"))
                    .ok();
            }
            let Some(gpu) = slot.as_mut() else {
                return;
            };
            if let Some(scene) = scene {
                gpu.upload_scene(gl, scene);
            }
            gpu.upload_cursor(gl, cursor);
        }
    }

    pub fn paint_callback(
        &self,
        rect: egui::Rect,
        camera: OrbitCamera,
        ghost_alpha: f32,
    ) -> egui::PaintCallback {
        let gpu = self.gpu.clone();
        let paint = move |info: egui::PaintCallbackInfo, painter: &egui_glow::Painter| {
            let Some(gpu) = &*gpu.lock() else {
                return;
            };
            let vp = info.viewport;
            let aspect = (vp.width() / vp.height().max(1.0)).max(0.01);
            // SAFETY: egui runs paint callbacks with its context current.
            unsafe { gpu.paint(painter.gl(), &camera.view_proj(aspect), ghost_alpha) }
        };
        egui::PaintCallback {
            rect,
            callback: Arc::new(egui_glow::CallbackFn::new(paint)),
        }
    }

    pub fn destroy(&self, gl: &glow::Context) {
        if let Some(gpu) = self.gpu.lock().take() {
            // SAFETY: called from `on_exit` with the context current.
            unsafe { gpu.destroy(gl) }
        }
    }
}
