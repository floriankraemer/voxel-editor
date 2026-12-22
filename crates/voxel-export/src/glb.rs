//! Minimal glTF 2.0 binary (.glb) writer with vertex colors + unlit material.

use crate::mesh::CpuMesh;
use crate::{ExportError, Result};
use serde_json::{json, Value};

const FLOAT: u32 = 5126;
const UNSIGNED_INT: u32 = 5125;
const ARRAY_BUFFER: u32 = 34962;
const ELEMENT_ARRAY_BUFFER: u32 = 34963;

pub fn write_glb(meshes: &[CpuMesh]) -> Result<Vec<u8>> {
    let meshes: Vec<&CpuMesh> = meshes.iter().filter(|m| !m.is_empty()).collect();
    if meshes.is_empty() {
        return Err(ExportError::Empty);
    }
    let mut buffer = Buffer::default();
    let gltf_meshes: Vec<Value> = meshes.iter().map(|m| buffer.add_mesh(m)).collect();
    let root = document(nodes(&meshes), gltf_meshes, &buffer);
    pack_glb(&root, &buffer.bin)
}

/// The binary payload and the glTF entries that describe it.
#[derive(Default)]
struct Buffer {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Buffer {
    fn add_mesh(&mut self, mesh: &CpuMesh) -> Value {
        let position = self.add_floats(&mesh.positions, "VEC3");
        self.accessors[position]["min"] = json!(extreme(&mesh.positions, f32::min));
        self.accessors[position]["max"] = json!(extreme(&mesh.positions, f32::max));
        let normal = self.add_floats(&mesh.normals, "VEC3");
        let color = self.add_floats(&mesh.colors, "VEC4");
        let indices = self.add_indices(&mesh.indices);
        json!({
            "name": mesh.name,
            "primitives": [{
                "attributes": { "POSITION": position, "NORMAL": normal, "COLOR_0": color },
                "indices": indices,
                "material": 0
            }]
        })
    }

    fn add_floats<const N: usize>(&mut self, data: &[[f32; N]], kind: &str) -> usize {
        let bytes: Vec<u8> = data
            .iter()
            .flatten()
            .flat_map(|c| c.to_le_bytes())
            .collect();
        let view = self.add_view(&bytes, ARRAY_BUFFER);
        self.add_accessor(view, FLOAT, data.len(), kind)
    }

    fn add_indices(&mut self, data: &[u32]) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|i| i.to_le_bytes()).collect();
        let view = self.add_view(&bytes, ELEMENT_ARRAY_BUFFER);
        self.add_accessor(view, UNSIGNED_INT, data.len(), "SCALAR")
    }

    fn add_view(&mut self, bytes: &[u8], target: u32) -> usize {
        pad(&mut self.bin, 0);
        self.views.push(json!({
            "buffer": 0,
            "byteOffset": self.bin.len(),
            "byteLength": bytes.len(),
            "target": target
        }));
        self.bin.extend_from_slice(bytes);
        self.views.len() - 1
    }

    fn add_accessor(&mut self, view: usize, component: u32, count: usize, kind: &str) -> usize {
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": component,
            "count": count,
            "type": kind
        }));
        self.accessors.len() - 1
    }
}

fn extreme(points: &[[f32; 3]], pick: fn(f32, f32) -> f32) -> [f32; 3] {
    points
        .iter()
        .copied()
        .reduce(|a, b| std::array::from_fn(|i| pick(a[i], b[i])))
        .unwrap_or_default()
}

/// A root node holding one child node per mesh.
fn nodes(meshes: &[&CpuMesh]) -> Vec<Value> {
    let children: Vec<usize> = (1..=meshes.len()).collect();
    let root = json!({ "name": "VoxelWorld", "children": children });
    let leaves = meshes
        .iter()
        .enumerate()
        .map(|(i, m)| json!({ "name": m.name, "mesh": i, "translation": m.translation }));
    std::iter::once(root).chain(leaves).collect()
}

fn document(nodes: Vec<Value>, meshes: Vec<Value>, buffer: &Buffer) -> Value {
    json!({
        "asset": { "version": "2.0", "generator": "n2d98 Voxel Editor" },
        "extensionsUsed": ["KHR_materials_unlit"],
        "scene": 0,
        "scenes": [{ "name": "Scene", "nodes": [0] }],
        "nodes": nodes,
        "meshes": meshes,
        "materials": [{
            "name": "VoxelVertexColor",
            "pbrMetallicRoughness": {
                "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                "metallicFactor": 0.0,
                "roughnessFactor": 1.0
            },
            "extensions": { "KHR_materials_unlit": {} }
        }],
        "accessors": buffer.accessors,
        "bufferViews": buffer.views,
        "buffers": [{ "byteLength": buffer.bin.len() }]
    })
}

/// Chunks must be 4-byte aligned.
fn pad(buf: &mut Vec<u8>, filler: u8) {
    buf.resize(buf.len().next_multiple_of(4), filler);
}

fn pack_glb(root: &Value, bin: &[u8]) -> Result<Vec<u8>> {
    let mut json_bytes = serde_json::to_vec(root).map_err(|e| ExportError::Msg(e.to_string()))?;
    pad(&mut json_bytes, b' ');
    let mut bin_bytes = bin.to_vec();
    pad(&mut bin_bytes, 0);
    let json_len = json_bytes.len() as u32;
    let bin_len = bin_bytes.len() as u32;
    let total = 12 + 8 + json_len + 8 + bin_len;
    let mut out = Vec::with_capacity(total as usize);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&total.to_le_bytes());
    out.extend_from_slice(&json_len.to_le_bytes());
    out.extend_from_slice(&0x4E4F_534A_u32.to_le_bytes());
    out.extend_from_slice(&json_bytes);
    out.extend_from_slice(&bin_len.to_le_bytes());
    out.extend_from_slice(&0x004E_4942_u32.to_le_bytes());
    out.extend_from_slice(&bin_bytes);
    Ok(out)
}
