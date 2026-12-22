use crate::{nodes, Result};
use voxel_core::{Palette, Scene, VoxelModel};

/// Write MagicaVoxel-compatible .vox with models + scene graph.
pub fn write_vox_scene(scene: &Scene, palette: &Palette) -> Result<Vec<u8>> {
    let mut children = Vec::new();

    for model in &scene.models {
        children.extend_from_slice(&encode_model(model));
    }
    children.extend_from_slice(&encode_rgba(palette));

    // Scene graph chunks
    let mut ordered: Vec<_> = scene.nodes.keys().copied().collect();
    ordered.sort();
    for id in ordered {
        if let Some(node) = scene.nodes.get(&id) {
            let (chunk_id, content) = nodes::encode(node);
            children.extend_from_slice(&encode_chunk(chunk_id, &content, &[]));
        }
    }

    let main = encode_chunk(b"MAIN", &[], &children);
    let mut out = Vec::with_capacity(8 + main.len());
    out.extend_from_slice(b"VOX ");
    out.extend_from_slice(&150u32.to_le_bytes());
    out.extend_from_slice(&main);
    Ok(out)
}

fn encode_model(model: &VoxelModel) -> Vec<u8> {
    let voxels: Vec<(u8, u8, u8, u8)> = model.iter_occupied().collect();
    let (sx, sy, sz) = model.size();
    let mut size_content = Vec::with_capacity(12);
    size_content.extend_from_slice(&sx.to_le_bytes());
    size_content.extend_from_slice(&sy.to_le_bytes());
    size_content.extend_from_slice(&sz.to_le_bytes());
    let mut xyzi_content = Vec::with_capacity(4 + voxels.len() * 4);
    xyzi_content.extend_from_slice(&(voxels.len() as u32).to_le_bytes());
    for (x, y, z, c) in &voxels {
        xyzi_content.extend_from_slice(&[*x, *y, *z, *c]);
    }
    let mut out = encode_chunk(b"SIZE", &size_content, &[]);
    out.extend_from_slice(&encode_chunk(b"XYZI", &xyzi_content, &[]));
    out
}

fn encode_rgba(palette: &Palette) -> Vec<u8> {
    let mut b = Vec::with_capacity(256 * 4);
    for i in 1..=255u8 {
        let c = palette.get(i);
        b.extend_from_slice(&[c.r, c.g, c.b, c.a]);
    }
    b.extend_from_slice(&[0, 0, 0, 0]);
    encode_chunk(b"RGBA", &b, &[])
}

fn encode_chunk(id: &[u8; 4], content: &[u8], children: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + content.len() + children.len());
    out.extend_from_slice(id);
    out.extend_from_slice(&(content.len() as u32).to_le_bytes());
    out.extend_from_slice(&(children.len() as u32).to_le_bytes());
    out.extend_from_slice(content);
    out.extend_from_slice(children);
    out
}
