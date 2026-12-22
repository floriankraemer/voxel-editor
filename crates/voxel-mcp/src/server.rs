use crate::state::VoxelMcpState;
use crate::tools;
use rmcp::{
    handler::server::router::tool::ToolRouter,
    model::{
        CallToolResult, Content, Implementation, ProtocolVersion, ServerCapabilities, ServerInfo,
    },
    tool_handler, ErrorData as McpError, ServerHandler,
};

#[derive(Clone)]
pub struct VoxelMcpServer {
    pub(crate) state: VoxelMcpState,
    tool_router: ToolRouter<Self>,
}

impl VoxelMcpServer {
    pub fn new(state: VoxelMcpState) -> Self {
        Self {
            state,
            tool_router: tools::router(),
        }
    }

    /// Persist the document so the GUI picks the change up, then report it.
    pub(crate) fn commit(&self, message: impl Into<String>) -> Result<CallToolResult, McpError> {
        self.state.persist()?;
        Ok(text(message))
    }
}

#[tool_handler]
impl ServerHandler for VoxelMcpServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            protocol_version: ProtocolVersion::V_2025_03_26,
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            server_info: Implementation {
                name: "voxel-mcp-server".into(),
                title: Some("Voxel Editor MCP".into()),
                version: env!("CARGO_PKG_VERSION").into(),
                website_url: None,
                icons: None,
            },
            instructions: Some(
                "Voxel editor MCP (MagicaVoxel-compatible .vox) with Model + World modes. \
                 Coordinates: X right, Y depth, Z up. Colors are palette indices 1..=255. \
                 Use set_edit_mode/list_objects/add_object/set_object_translation for the world editor. \
                 Voxel paint tools (set_voxel, fill_*) operate on the active model and persist the .vox; \
                 the GUI auto-reloads that file. After generating, call export_godot to write a Godot 4 .glb."
                    .into(),
            ),
        }
    }
}

pub(crate) fn text(s: impl Into<String>) -> CallToolResult {
    CallToolResult::success(vec![Content::text(s.into())])
}

pub(crate) fn core_err(e: voxel_core::CoreError) -> McpError {
    McpError::invalid_params(e.to_string(), None)
}

pub(crate) fn internal(e: impl std::fmt::Display) -> McpError {
    McpError::internal_error(e.to_string(), None)
}
