//! Vertex arrays: triangle meshes and line lists.

use crate::mesh::{MeshData, Vertex};
use crate::scene_view::LineLayer;
use glow::HasContext;

/// Position attribute index; normal and colour follow it.
const POSITION: u32 = 0;
const FLOATS_PER_ATTRIBUTE: i32 = 3;

pub struct MeshBuffer {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    ebo: glow::Buffer,
    index_count: i32,
}

impl MeshBuffer {
    /// # Safety
    /// `gl` must be the current context, here and in every other method.
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let vao = gl.create_vertex_array()?;
        let vbo = gl.create_buffer()?;
        let ebo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
        let stride = std::mem::size_of::<Vertex>() as i32;
        for (attribute, offset) in [(POSITION, 0), (1, 12), (2, 24)] {
            gl.enable_vertex_attrib_array(attribute);
            gl.vertex_attrib_pointer_f32(
                attribute,
                FLOATS_PER_ATTRIBUTE,
                glow::FLOAT,
                false,
                stride,
                offset,
            );
        }
        gl.bind_vertex_array(None);
        Ok(Self {
            vao,
            vbo,
            ebo,
            index_count: 0,
        })
    }

    pub unsafe fn upload(&mut self, gl: &glow::Context, mesh: Option<&MeshData>) {
        self.index_count = 0;
        let Some(mesh) = mesh else {
            return;
        };
        gl.bind_vertex_array(Some(self.vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
        let vertices = Vertex::as_bytes(&mesh.vertices);
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, vertices, glow::DYNAMIC_DRAW);
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.ebo));
        let indices: Vec<u8> = mesh.indices.iter().flat_map(|i| i.to_ne_bytes()).collect();
        gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &indices, glow::DYNAMIC_DRAW);
        gl.bind_vertex_array(None);
        self.index_count = mesh.indices.len() as i32;
    }

    pub fn is_empty(&self) -> bool {
        self.index_count <= 0
    }

    pub unsafe fn draw(&self, gl: &glow::Context) {
        gl.bind_vertex_array(Some(self.vao));
        gl.draw_elements(glow::TRIANGLES, self.index_count, glow::UNSIGNED_INT, 0);
        gl.bind_vertex_array(None);
    }

    pub unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_vertex_array(self.vao);
        gl.delete_buffer(self.vbo);
        gl.delete_buffer(self.ebo);
    }
}

pub struct LineBuffer {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    count: i32,
    pub color: [f32; 3],
}

impl LineBuffer {
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let vao = gl.create_vertex_array()?;
        let vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        gl.enable_vertex_attrib_array(POSITION);
        gl.vertex_attrib_pointer_f32(POSITION, FLOATS_PER_ATTRIBUTE, glow::FLOAT, false, 12, 0);
        gl.bind_vertex_array(None);
        Ok(Self {
            vao,
            vbo,
            count: 0,
            color: [1.0; 3],
        })
    }

    pub unsafe fn upload(&mut self, gl: &glow::Context, layer: Option<&LineLayer>) {
        self.count = 0;
        let Some(layer) = layer else {
            return;
        };
        gl.bind_vertex_array(Some(self.vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
        let bytes: Vec<u8> = layer
            .points
            .iter()
            .flatten()
            .flat_map(|c| c.to_ne_bytes())
            .collect();
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::DYNAMIC_DRAW);
        gl.bind_vertex_array(None);
        self.count = layer.points.len() as i32;
        self.color = layer.color;
    }

    pub fn is_empty(&self) -> bool {
        self.count <= 0
    }

    pub unsafe fn draw(&self, gl: &glow::Context) {
        gl.bind_vertex_array(Some(self.vao));
        gl.draw_arrays(glow::LINES, 0, self.count);
        gl.bind_vertex_array(None);
    }

    pub unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_vertex_array(self.vao);
        gl.delete_buffer(self.vbo);
    }
}
