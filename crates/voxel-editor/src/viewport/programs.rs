//! The two shader programs and their uniforms.

use super::shaders::{LINE_FS, LINE_VS, SOLID_FS, SOLID_VS};
use glam::Mat4;
use glow::HasContext;

pub struct SolidProgram {
    program: glow::Program,
    mvp: glow::UniformLocation,
    light: glow::UniformLocation,
    alpha: Option<glow::UniformLocation>,
}

impl SolidProgram {
    /// # Safety
    /// `gl` must be the current context, here and in every other method.
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let program = link(gl, SOLID_VS, SOLID_FS)?;
        Ok(Self {
            mvp: uniform(gl, program, "u_mvp")?,
            light: uniform(gl, program, "u_light")?,
            alpha: gl.get_uniform_location(program, "u_alpha"),
            program,
        })
    }

    pub unsafe fn bind(&self, gl: &glow::Context, mvp: &Mat4, light: [f32; 3], alpha: f32) {
        gl.use_program(Some(self.program));
        gl.uniform_matrix_4_f32_slice(Some(&self.mvp), false, &mvp.to_cols_array());
        gl.uniform_3_f32(Some(&self.light), light[0], light[1], light[2]);
        if let Some(location) = &self.alpha {
            gl.uniform_1_f32(Some(location), alpha);
        }
    }

    pub unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_program(self.program);
    }
}

pub struct LineProgram {
    program: glow::Program,
    mvp: glow::UniformLocation,
    color: glow::UniformLocation,
}

impl LineProgram {
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let program = link(gl, LINE_VS, LINE_FS)?;
        Ok(Self {
            mvp: uniform(gl, program, "u_mvp")?,
            color: uniform(gl, program, "u_color")?,
            program,
        })
    }

    pub unsafe fn bind(&self, gl: &glow::Context, mvp: &Mat4) {
        gl.use_program(Some(self.program));
        gl.uniform_matrix_4_f32_slice(Some(&self.mvp), false, &mvp.to_cols_array());
    }

    pub unsafe fn set_color(&self, gl: &glow::Context, color: [f32; 3]) {
        gl.uniform_3_f32(Some(&self.color), color[0], color[1], color[2]);
    }

    pub unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_program(self.program);
    }
}

unsafe fn uniform(
    gl: &glow::Context,
    program: glow::Program,
    name: &str,
) -> Result<glow::UniformLocation, String> {
    gl.get_uniform_location(program, name)
        .ok_or_else(|| format!("uniform {name} missing"))
}

unsafe fn link(gl: &glow::Context, vertex: &str, fragment: &str) -> Result<glow::Program, String> {
    let program = gl.create_program()?;
    let vs = compile(gl, glow::VERTEX_SHADER, vertex)?;
    let fs = compile(gl, glow::FRAGMENT_SHADER, fragment)?;
    gl.attach_shader(program, vs);
    gl.attach_shader(program, fs);
    for (index, name) in (0..).zip(["a_pos", "a_normal", "a_color"]) {
        gl.bind_attrib_location(program, index, name);
    }
    gl.link_program(program);
    if !gl.get_program_link_status(program) {
        return Err(gl.get_program_info_log(program));
    }
    for shader in [vs, fs] {
        gl.detach_shader(program, shader);
        gl.delete_shader(shader);
    }
    Ok(program)
}

unsafe fn compile(gl: &glow::Context, kind: u32, source: &str) -> Result<glow::Shader, String> {
    let shader = gl.create_shader(kind)?;
    gl.shader_source(shader, source);
    gl.compile_shader(shader);
    if !gl.get_shader_compile_status(shader) {
        return Err(gl.get_shader_info_log(shader));
    }
    Ok(shader)
}
