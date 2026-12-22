//! The scene graph chunks: nTRN, nGRP and nSHP.

use crate::dict::{write_dict, write_i32, Cursor};
use crate::Result;
use voxel_core::{GroupNode, MvRotation, SceneNode, ShapeNode, TransformNode};

pub fn parse_transform(content: &[u8]) -> Result<SceneNode> {
    let mut c = Cursor::new(content, "nTRN");
    let id = c.i32()?;
    let attrs = c.dict()?;
    let child = c.i32()?;
    let _reserved = c.i32()?;
    let layer_id = c.i32()?;
    let mut node = TransformNode {
        name: attrs.get("_name").unwrap_or_default().to_string(),
        hidden: attrs.get("_hidden").is_some_and(|v| v != "0"),
        layer_id,
        ..TransformNode::unnamed(id, child)
    };
    for frame in c.list(Cursor::dict)? {
        node.translation = frame.get_ivec3("_t").unwrap_or(node.translation);
        node.rotation = frame
            .get_i32("_r")
            .map_or(node.rotation, |r| MvRotation(r as u8));
    }
    Ok(SceneNode::Transform(node))
}

pub fn parse_group(content: &[u8]) -> Result<SceneNode> {
    let mut c = Cursor::new(content, "nGRP");
    let id = c.i32()?;
    let attrs = c.dict()?;
    Ok(SceneNode::Group(GroupNode {
        id,
        name: attrs.get("_name").unwrap_or_default().to_string(),
        children: c.list(Cursor::i32)?,
    }))
}

pub fn parse_shape(content: &[u8]) -> Result<SceneNode> {
    let mut c = Cursor::new(content, "nSHP");
    let id = c.i32()?;
    c.dict()?;
    let model_ids = c.list(|c| {
        let model = c.i32()? as usize;
        c.dict()?;
        Ok(model)
    })?;
    Ok(SceneNode::Shape(ShapeNode { id, model_ids }))
}

/// The chunk id and content of a node.
pub fn encode(node: &SceneNode) -> (&'static [u8; 4], Vec<u8>) {
    let mut out = Vec::new();
    write_i32(&mut out, node.id());
    let id = match node {
        SceneNode::Transform(t) => encode_transform(&mut out, t),
        SceneNode::Group(g) => encode_group(&mut out, g),
        SceneNode::Shape(s) => encode_shape(&mut out, s),
    };
    (id, out)
}

fn name_attr(name: &str) -> Option<(&str, &str)> {
    (!name.is_empty()).then_some(("_name", name))
}

fn encode_transform(out: &mut Vec<u8>, t: &TransformNode) -> &'static [u8; 4] {
    let hidden = t.hidden.then_some(("_hidden", "1"));
    let attrs: Vec<_> = name_attr(&t.name).into_iter().chain(hidden).collect();
    write_dict(out, &attrs);
    write_i32(out, t.child);
    write_i32(out, -1); // reserved
    write_i32(out, t.layer_id);
    write_i32(out, 1); // frame count

    let p = t.translation;
    let translation = format!("{} {} {}", p.x, p.y, p.z);
    let rotation = t.rotation.0.to_string();
    let turned = (t.rotation != MvRotation::IDENTITY).then_some(("_r", rotation.as_str()));
    let frame: Vec<_> = std::iter::once(("_t", translation.as_str()))
        .chain(turned)
        .collect();
    write_dict(out, &frame);
    b"nTRN"
}

fn encode_group(out: &mut Vec<u8>, g: &GroupNode) -> &'static [u8; 4] {
    let attrs: Vec<_> = name_attr(&g.name).into_iter().collect();
    write_dict(out, &attrs);
    write_i32(out, g.children.len() as i32);
    for &child in &g.children {
        write_i32(out, child);
    }
    b"nGRP"
}

fn encode_shape(out: &mut Vec<u8>, s: &ShapeNode) -> &'static [u8; 4] {
    write_dict(out, &[]);
    write_i32(out, s.model_ids.len() as i32);
    for &model in &s.model_ids {
        write_i32(out, model as i32);
        write_dict(out, &[]);
    }
    b"nSHP"
}
