//! A damaged or hostile file must be reported, never crash the editor.

use voxel_vox::read_vox_scene;

fn chunk(id: &[u8; 4], content: &[u8]) -> Vec<u8> {
    let mut out = id.to_vec();
    out.extend_from_slice(&(content.len() as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(content);
    out
}

fn ints(values: &[i32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn file_with(extra: &[u8]) -> Vec<u8> {
    let mut children = chunk(b"SIZE", &ints(&[1, 1, 1]));
    children.extend(chunk(b"XYZI", &ints(&[0])));
    children.extend_from_slice(extra);
    let mut out = b"VOX ".to_vec();
    out.extend_from_slice(&150u32.to_le_bytes());
    out.extend_from_slice(b"MAIN");
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(children.len() as u32).to_le_bytes());
    out.extend(children);
    out
}

#[test]
fn a_well_formed_minimal_file_loads() {
    assert!(read_vox_scene(&file_with(&[])).is_ok());
}

#[test]
fn negative_child_counts_are_rejected() {
    let group = chunk(b"nGRP", &ints(&[1, 0, -1]));
    let shape = chunk(b"nSHP", &ints(&[1, 0, -1]));

    assert!(read_vox_scene(&file_with(&group)).is_err());
    assert!(read_vox_scene(&file_with(&shape)).is_err());
}

#[test]
fn chunk_sizes_past_the_end_are_rejected() {
    let mut truncated = file_with(&[]);
    truncated.truncate(truncated.len() - 2);
    let mut lying = chunk(b"NOTE", &[]);
    lying[8..12].copy_from_slice(&u32::MAX.to_le_bytes());

    assert!(read_vox_scene(&truncated).is_err());
    assert!(read_vox_scene(&file_with(&lying)).is_ok());
    assert!(read_vox_scene(b"VOX").is_err());
}

#[test]
fn truncated_node_chunks_are_rejected() {
    for id in [b"nTRN", b"nGRP", b"nSHP"] {
        for content in [ints(&[]), ints(&[1]), ints(&[1, 0])] {
            assert!(read_vox_scene(&file_with(&chunk(id, &content))).is_err());
        }
    }
}
