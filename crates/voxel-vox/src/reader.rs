use crate::dict::Cursor;
use crate::{nodes, palette_from_bytes, Result, VoxError};
use std::collections::{HashMap, HashSet};
use voxel_core::{GroupNode, IVec3, NodeId, Palette, Scene, SceneNode, TransformNode, VoxelModel};

/// Distance between the models of a file that has no scene graph.
const LEGACY_SPACING: i32 = 40;

pub fn read_vox_scene(data: &[u8]) -> Result<(Scene, Palette)> {
    let mut chunks = main_chunk_children(data)?;
    let mut content = Content::new();
    while !chunks.is_empty() {
        let chunk = next_chunk(&mut chunks)?;
        content.accept(&chunk)?;
    }
    content.into_scene()
}

struct Chunk<'a> {
    id: [u8; 4],
    content: &'a [u8],
    children_size: usize,
}

fn read_chunk<'a>(data: &mut &'a [u8]) -> Result<Chunk<'a>> {
    let mut cursor = Cursor::new(data, "header");
    let id = cursor.array()?;
    let content_size = cursor.u32()? as usize;
    let children_size = cursor.u32()? as usize;
    let content = Cursor::new(&data[12..], "content").take(content_size)?;
    *data = &data[12 + content_size..];
    Ok(Chunk {
        id,
        content,
        children_size,
    })
}

/// Read a chunk and skip any children it claims to have.
fn next_chunk<'a>(data: &mut &'a [u8]) -> Result<Chunk<'a>> {
    let chunk = read_chunk(data)?;
    *data = &data[chunk.children_size.min(data.len())..];
    Ok(chunk)
}

fn main_chunk_children(data: &[u8]) -> Result<&[u8]> {
    let Some((b"VOX ", rest)) = data.split_first_chunk::<4>() else {
        return Err(VoxError::BadMagic);
    };
    let Some((version, mut rest)) = rest.split_first_chunk::<4>() else {
        return Err(VoxError::BadMagic);
    };
    let version = u32::from_le_bytes(*version);
    if version != 150 && version != 200 {
        return Err(VoxError::BadVersion(version));
    }
    let main = read_chunk(&mut rest)?;
    if main.id != *b"MAIN" {
        return Err(VoxError::BadChunk("MAIN"));
    }
    Cursor::new(rest, "MAIN").take(main.children_size)
}

/// Everything collected from the chunks of one file.
struct Content {
    sizes: Vec<(u32, u32, u32)>,
    voxels: Vec<Vec<(u8, u8, u8, u8)>>,
    palette: Palette,
    nodes: HashMap<NodeId, SceneNode>,
}

impl Content {
    fn new() -> Self {
        Self {
            sizes: Vec::new(),
            voxels: Vec::new(),
            palette: Palette::magicavoxel_default(),
            nodes: HashMap::new(),
        }
    }

    /// Chunks this editor does not model (materials, layers, cameras…) are skipped.
    fn accept(&mut self, chunk: &Chunk<'_>) -> Result<()> {
        match &chunk.id {
            b"SIZE" => self.sizes.push(parse_size(chunk.content)?),
            b"XYZI" => self.voxels.push(parse_voxels(chunk.content)?),
            b"RGBA" => self.palette = palette_from_bytes(chunk.content)?,
            b"nTRN" => self.add_node(nodes::parse_transform(chunk.content)?),
            b"nGRP" => self.add_node(nodes::parse_group(chunk.content)?),
            b"nSHP" => self.add_node(nodes::parse_shape(chunk.content)?),
            _ => {}
        }
        Ok(())
    }

    fn add_node(&mut self, node: SceneNode) {
        self.nodes.insert(node.id(), node);
    }

    fn into_scene(self) -> Result<(Scene, Palette)> {
        if self.sizes.is_empty() || self.voxels.is_empty() {
            return Err(VoxError::Msg("no SIZE/XYZI model in file".into()));
        }
        let models = self
            .sizes
            .into_iter()
            .zip(self.voxels)
            .map(|((x, y, z), voxels)| VoxelModel::from_sparse(x, y, z, voxels))
            .collect::<voxel_core::Result<Vec<_>>>()?;
        if self.nodes.is_empty() {
            return Ok((build_default_scene(models), self.palette));
        }
        let scene = Scene {
            models,
            root: find_root(&self.nodes).unwrap_or(0),
            next_id: self.nodes.keys().max().map_or(0, |id| id + 1),
            nodes: self.nodes,
        };
        Ok((scene, self.palette))
    }
}

fn parse_size(content: &[u8]) -> Result<(u32, u32, u32)> {
    let mut c = Cursor::new(content, "SIZE");
    Ok((c.u32()?, c.u32()?, c.u32()?))
}

fn parse_voxels(content: &[u8]) -> Result<Vec<(u8, u8, u8, u8)>> {
    let mut c = Cursor::new(content, "XYZI");
    c.list(|c| c.array().map(|[x, y, z, color]: [u8; 4]| (x, y, z, color)))
}

/// Legacy file: one transform per model under a root group.
fn build_default_scene(mut models: Vec<VoxelModel>) -> Scene {
    if models.len() == 1 {
        return Scene::from_single_model(models.remove(0));
    }
    let mut scene = Scene {
        models,
        nodes: HashMap::new(),
        root: 0,
        next_id: 1,
    };
    let group_id = scene.alloc_id();
    let children: Vec<_> = (0..scene.models.len())
        .map(|model| place_model(&mut scene, model))
        .collect();
    scene.insert(SceneNode::Group(GroupNode {
        id: group_id,
        name: "root".into(),
        children,
    }));
    scene.insert(SceneNode::Transform(TransformNode::unnamed(0, group_id)));
    scene
}

fn place_model(scene: &mut Scene, model: usize) -> NodeId {
    let shape_id = scene.alloc_id();
    let trn_id = scene.alloc_id();
    scene.insert(SceneNode::Shape(voxel_core::ShapeNode {
        id: shape_id,
        model_ids: vec![model],
    }));
    scene.insert(SceneNode::Transform(TransformNode {
        name: format!("model_{model}"),
        translation: IVec3::new(model as i32 * LEGACY_SPACING, 0, 0),
        layer_id: 0,
        ..TransformNode::unnamed(trn_id, shape_id)
    }));
    trn_id
}

fn find_root(nodes: &HashMap<NodeId, SceneNode>) -> Option<NodeId> {
    let referenced: HashSet<NodeId> = nodes.values().flat_map(children_of).collect();
    nodes.keys().copied().find(|id| !referenced.contains(id))
}

fn children_of(node: &SceneNode) -> Vec<NodeId> {
    match node {
        SceneNode::Transform(t) => vec![t.child],
        SceneNode::Group(g) => g.children.clone(),
        SceneNode::Shape(_) => Vec::new(),
    }
}
