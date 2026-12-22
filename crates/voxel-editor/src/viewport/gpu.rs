//! Draws one frame of the viewport.

use super::buffers::{LineBuffer, MeshBuffer};
use super::programs::{LineProgram, SolidProgram};
use crate::scene_view::{Cursor, SceneGeometry};
use glam::Mat4;
use glow::HasContext;

const SUN: [f32; 3] = [0.35, -0.55, 0.75];
const GHOST_LIGHT: [f32; 3] = [0.2, -0.4, 0.9];

pub struct ViewportGpu {
    solid: SolidProgram,
    lines: LineProgram,
    model: MeshBuffer,
    ghost: MeshBuffer,
    cursor: LineBuffer,
    guides: Vec<LineBuffer>,
}

impl ViewportGpu {
    /// # Safety
    /// `gl` must be the current context, here and in every other method.
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        Ok(Self {
            solid: SolidProgram::new(gl)?,
            lines: LineProgram::new(gl)?,
            model: MeshBuffer::new(gl)?,
            ghost: MeshBuffer::new(gl)?,
            cursor: LineBuffer::new(gl)?,
            guides: Vec::new(),
        })
    }

    pub unsafe fn upload_scene(&mut self, gl: &glow::Context, scene: &SceneGeometry) {
        self.model.upload(gl, Some(&scene.mesh));
        while self.guides.len() < scene.guides.len() {
            match LineBuffer::new(gl) {
                Ok(buffer) => self.guides.push(buffer),
                Err(e) => {
                    eprintln!("viewport guide buffer failed: {e}");
                    break;
                }
            }
        }
        let mut layers = scene.guides.iter();
        for buffer in &mut self.guides {
            buffer.upload(gl, layers.next());
        }
    }

    pub unsafe fn upload_cursor(&mut self, gl: &glow::Context, cursor: &Cursor) {
        self.cursor.upload(gl, cursor.lines.as_ref());
        self.ghost.upload(gl, cursor.ghost.as_ref());
    }

    pub unsafe fn paint(&self, gl: &glow::Context, mvp: &Mat4, ghost_alpha: f32) {
        let previous = Capabilities::read(gl);
        prepare(gl);
        self.draw_model(gl, mvp);
        self.draw_guides(gl, mvp);
        self.draw_ghost(gl, mvp, ghost_alpha);
        self.draw_cursor(gl, mvp);
        gl.use_program(None);
        previous.restore(gl);
    }

    unsafe fn draw_model(&self, gl: &glow::Context, mvp: &Mat4) {
        if self.model.is_empty() {
            return;
        }
        self.solid.bind(gl, mvp, SUN, 1.0);
        self.model.draw(gl);
    }

    unsafe fn draw_guides(&self, gl: &glow::Context, mvp: &Mat4) {
        self.lines.bind(gl, mvp);
        for buffer in self.guides.iter().filter(|b| !b.is_empty()) {
            self.lines.set_color(gl, buffer.color);
            buffer.draw(gl);
        }
    }

    /// Translucent cube that does not hide what is behind it.
    unsafe fn draw_ghost(&self, gl: &glow::Context, mvp: &Mat4, alpha: f32) {
        if self.ghost.is_empty() {
            return;
        }
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);
        gl.disable(glow::CULL_FACE);
        self.solid
            .bind(gl, mvp, GHOST_LIGHT, alpha.clamp(0.05, 1.0));
        self.ghost.draw(gl);
        gl.depth_mask(true);
        gl.enable(glow::CULL_FACE);
        gl.disable(glow::BLEND);
    }

    /// The cursor outline stays visible through voxels.
    unsafe fn draw_cursor(&self, gl: &glow::Context, mvp: &Mat4) {
        if self.cursor.is_empty() {
            return;
        }
        gl.disable(glow::DEPTH_TEST);
        self.lines.bind(gl, mvp);
        self.lines.set_color(gl, self.cursor.color);
        self.cursor.draw(gl);
        gl.enable(glow::DEPTH_TEST);
    }

    pub unsafe fn destroy(&self, gl: &glow::Context) {
        self.solid.destroy(gl);
        self.lines.destroy(gl);
        self.model.destroy(gl);
        self.ghost.destroy(gl);
        self.cursor.destroy(gl);
        for buffer in &self.guides {
            buffer.destroy(gl);
        }
    }
}

unsafe fn prepare(gl: &glow::Context) {
    gl.enable(glow::DEPTH_TEST);
    gl.depth_func(glow::LESS);
    gl.clear_depth_f32(1.0);
    gl.enable(glow::CULL_FACE);
    gl.cull_face(glow::BACK);
    gl.disable(glow::BLEND);
    gl.clear_color(0.09, 0.10, 0.12, 1.0);
    gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
}

/// egui's GL state, put back after drawing.
struct Capabilities([(u32, bool); 3]);

impl Capabilities {
    unsafe fn read(gl: &glow::Context) -> Self {
        Self(
            [glow::DEPTH_TEST, glow::CULL_FACE, glow::BLEND]
                .map(|flag| (flag, gl.is_enabled(flag))),
        )
    }

    unsafe fn restore(&self, gl: &glow::Context) {
        for (flag, enabled) in self.0 {
            if enabled {
                gl.enable(flag);
            } else {
                gl.disable(flag);
            }
        }
    }
}
