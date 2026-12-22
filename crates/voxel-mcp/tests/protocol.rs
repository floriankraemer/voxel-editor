//! Drives every tool through a real MCP client over an in-memory transport.

use rmcp::{
    model::CallToolRequestParam, service::RunningService, RoleClient, ServiceError, ServiceExt,
};
use serde_json::{json, Value};
use tempfile::TempDir;
use voxel_mcp::{ensure_project_file, VoxelMcpServer, VoxelMcpState};

struct Harness {
    client: RunningService<RoleClient, ()>,
    dir: TempDir,
}

impl Harness {
    async fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/project.vox");
        let project = ensure_project_file(&path, 8).unwrap();
        let server = VoxelMcpServer::new(VoxelMcpState::new(project, path));
        let (server_io, client_io) = tokio::io::duplex(1 << 20);
        tokio::spawn(async move {
            let service = server.serve(server_io).await.unwrap();
            service.waiting().await.unwrap();
        });
        let client = ().serve(client_io).await.unwrap();
        Self { client, dir }
    }

    fn path(&self, name: &str) -> String {
        self.dir.path().join(name).display().to_string()
    }

    async fn try_call(&self, tool: &str, args: Value) -> Result<String, ServiceError> {
        let request = CallToolRequestParam {
            name: tool.to_string().into(),
            arguments: args.as_object().cloned(),
        };
        let result = self.client.call_tool(request).await?;
        Ok(result.content[0].as_text().unwrap().text.clone())
    }

    async fn call(&self, tool: &str, args: Value) -> String {
        self.try_call(tool, args)
            .await
            .unwrap_or_else(|e| panic!("{tool}: {e}"))
    }

    async fn expect(&self, tool: &str, args: Value, reply: &str) {
        assert_eq!(self.call(tool, args).await, reply, "{tool}");
    }

    async fn rejects(&self, tool: &str, args: Value, reason: &str) {
        let error = self.try_call(tool, args).await.expect_err(tool);
        assert!(error.to_string().contains(reason), "{tool}: {error}");
    }

    async fn voxel_total(&self) -> u64 {
        let listed: Value =
            serde_json::from_str(&self.call("list_voxels", json!({})).await).unwrap();
        listed["total"].as_u64().unwrap()
    }
}

#[tokio::test]
async fn advertises_every_tool() {
    let h = Harness::start().await;

    let tools = h.client.list_all_tools().await.unwrap();
    let mut names: Vec<_> = tools.iter().map(|t| t.name.as_ref()).collect();
    names.sort_unstable();

    assert_eq!(
        names,
        [
            "add_object",
            "apply_brush",
            "clear_model",
            "duplicate_object",
            "erase_voxel",
            "export_godot",
            "fill_box",
            "fill_sphere",
            "flood_fill",
            "get_palette_color",
            "get_scene_info",
            "list_objects",
            "list_voxels",
            "load_vox",
            "mirror_model",
            "reload",
            "resize_model",
            "save_vox",
            "select_object",
            "set_active_color",
            "set_active_model",
            "set_brush",
            "set_edit_mode",
            "set_object_translation",
            "set_palette_color",
            "set_voxel",
        ]
    );
}

#[tokio::test]
async fn painting_tools_change_and_persist_the_model() {
    let h = Harness::start().await;
    let at = json!({"x": 0, "y": 0, "z": 0});

    h.expect(
        "set_voxel",
        json!({"x": 0, "y": 0, "z": 0, "color": 3}),
        "set (0,0,0) = 3",
    )
    .await;
    h.expect("erase_voxel", at, "erased (0,0,0)").await;
    let cube =
        json!({"min_x": 0, "min_y": 0, "min_z": 0, "max_x": 1, "max_y": 1, "max_z": 1, "color": 2});
    h.expect("fill_box", cube, "fill_box changed 8 voxels")
        .await;
    let ball = json!({"x": 5, "y": 5, "z": 5, "radius": 1, "color": 4});
    h.expect("fill_sphere", ball, "fill_sphere changed 7 voxels")
        .await;
    let flood = json!({"x": 0, "y": 0, "z": 0, "color": 9});
    h.expect("flood_fill", flood, "flood_fill changed 8 voxels")
        .await;
    h.expect(
        "set_brush",
        json!({"kind": "box", "radius": 0, "mirror_x": true}),
        "brush kind=box radius=0 mirror=(true,false,false)",
    )
    .await;
    h.expect("set_active_color", json!({"index": 5}), "active color = 5")
        .await;
    h.expect(
        "apply_brush",
        json!({"x": 0, "y": 7, "z": 7}),
        "apply_brush changed 2 voxels",
    )
    .await;

    assert_eq!(h.voxel_total().await, 17);
    h.call("reload", json!({})).await;
    assert_eq!(h.voxel_total().await, 17, "changes must be on disk");
}

#[tokio::test]
async fn palette_and_volume_tools() {
    let h = Harness::start().await;

    h.expect(
        "set_palette_color",
        json!({"index": 7, "r": 1, "g": 2, "b": 3}),
        "palette[7] = rgba(1,2,3,255)",
    )
    .await;
    h.expect(
        "get_palette_color",
        json!({"index": 7}),
        "palette[7] = rgba(1,2,3,255)",
    )
    .await;
    h.call("set_voxel", json!({"x": 0, "y": 0, "z": 0, "color": 1}))
        .await;
    h.expect("mirror_model", json!({"axis": "x"}), "mirrored on x")
        .await;
    h.expect(
        "resize_model",
        json!({"size_x": 16, "size_y": 8, "size_z": 8}),
        "resized to 16x8x8",
    )
    .await;
    assert!(h
        .call("get_scene_info", json!({}))
        .await
        .contains("\"size\":[16,8,8]"));
    h.expect("clear_model", json!({}), "model cleared").await;
    assert_eq!(h.voxel_total().await, 0);
}

#[tokio::test]
async fn world_tools_manage_objects() {
    let h = Harness::start().await;

    let added = h
        .call(
            "add_object",
            json!({"name": "crate", "x": 10, "y": 0, "z": 0}),
        )
        .await;
    let id: i32 = added.rsplit('=').next().unwrap().parse().unwrap();
    h.call(
        "duplicate_object",
        json!({"name": "twin", "x": 20, "y": 0, "z": 0}),
    )
    .await;
    h.call("select_object", json!({"node_id": id})).await;
    h.expect(
        "set_object_translation",
        json!({"node_id": id, "x": 1, "y": 2, "z": 3}),
        &format!("node {id} → (1,2,3)"),
    )
    .await;
    h.expect(
        "set_active_model",
        json!({"model_id": 0}),
        "active model = 0",
    )
    .await;
    h.expect(
        "set_edit_mode",
        json!({"mode": "model"}),
        "edit_mode = model",
    )
    .await;

    let objects = h.call("list_objects", json!({})).await;
    assert!(objects.contains("crate") && objects.contains("twin"));
}

#[tokio::test]
async fn file_tools_save_load_and_export() {
    let h = Harness::start().await;
    let copy = h.path("copy.vox");
    h.call("set_voxel", json!({"x": 1, "y": 1, "z": 1, "color": 1}))
        .await;

    h.call("save_vox", json!({"path": copy})).await;
    h.call("clear_model", json!({})).await;
    h.call("save_vox", json!({"path": h.path("empty.vox")}))
        .await;
    h.call("load_vox", json!({"path": h.path("empty.vox")}))
        .await;
    assert_eq!(h.voxel_total().await, 0);
    h.call("set_voxel", json!({"x": 1, "y": 1, "z": 1, "color": 1}))
        .await;

    for scope in ["world", "model"] {
        let out = h
            .call(
                "export_godot",
                json!({"path": h.path("out.glb"), "scope": scope}),
            )
            .await;
        assert!(out.contains(&format!("\"scope\":\"{scope}\"")), "{out}");
    }
}

#[tokio::test]
async fn invalid_input_is_reported_not_swallowed() {
    let h = Harness::start().await;

    h.rejects(
        "set_voxel",
        json!({"x": 99, "y": 0, "z": 0, "color": 1}),
        "out of bounds",
    )
    .await;
    h.rejects(
        "set_brush",
        json!({"kind": "blob"}),
        "unknown brush kind 'blob'",
    )
    .await;
    h.rejects(
        "set_active_color",
        json!({"index": 0}),
        "index must be 1..=255",
    )
    .await;
    h.rejects("mirror_model", json!({"axis": "q"}), "unknown axis 'q'")
        .await;
    h.rejects("set_edit_mode", json!({"mode": "x"}), "unknown mode 'x'")
        .await;
    h.rejects(
        "set_active_model",
        json!({"model_id": 9}),
        "model_id out of range",
    )
    .await;
    h.rejects(
        "set_object_translation",
        json!({"node_id": 99, "x": 0, "y": 0, "z": 0}),
        "node is not a transform",
    )
    .await;
    h.rejects("load_vox", json!({"path": h.path("missing.vox")}), "rror")
        .await;
    h.rejects(
        "export_godot",
        json!({"path": h.path("a.glb"), "scope": "all"}),
        "unknown export scope",
    )
    .await;
}
