use crate::params::*;
use crate::server::{core_err, text, VoxelMcpServer};
use rmcp::{
    handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router,
    ErrorData as McpError,
};
use voxel_core::Axis;

#[tool_router(router = volume_router, vis = "pub(super)")]
impl VoxelMcpServer {
    #[tool(description = "Get current model size, voxel count, active color, and brush settings")]
    fn get_scene_info(&self) -> Result<CallToolResult, McpError> {
        let info = self.state.project.info_json();
        let path = self.state.path.lock().display().to_string();
        Ok(text(format!("path: {path}\n{info}")))
    }

    #[tool(
        description = "List occupied voxels of the active model as JSON. Large models may be truncated."
    )]
    fn list_voxels(&self) -> Result<CallToolResult, McpError> {
        let snap = self.state.project.snapshot();
        let mut list = Vec::new();
        for (x, y, z, c) in snap.model().iter_occupied().take(8_000) {
            list.push(serde_json::json!({"x": x, "y": y, "z": z, "color": c}));
        }
        let truncated = snap.model().voxel_count() > list.len();
        Ok(text(
            serde_json::json!({
                "voxels": list,
                "truncated": truncated,
                "total": snap.model().voxel_count(),
                "active_model": snap.active_model,
            })
            .to_string(),
        ))
    }

    #[tool(description = "Clear all voxels in the model")]
    fn clear_model(&self) -> Result<CallToolResult, McpError> {
        self.state.project.clear();
        self.commit("model cleared")
    }

    #[tool(description = "Resize model (1..=256 per axis). Content is clipped/padded.")]
    fn resize_model(
        &self,
        Parameters(p): Parameters<ResizeParams>,
    ) -> Result<CallToolResult, McpError> {
        self.state
            .project
            .resize(p.size_x, p.size_y, p.size_z)
            .map_err(core_err)?;
        self.commit(format!("resized to {}x{}x{}", p.size_x, p.size_y, p.size_z))
    }

    #[tool(description = "Mirror entire model on axis x, y, or z")]
    fn mirror_model(
        &self,
        Parameters(MirrorParams { axis }): Parameters<MirrorParams>,
    ) -> Result<CallToolResult, McpError> {
        let parsed: Axis = axis.parse().map_err(core_err)?;
        self.state.project.mirror(parsed).map_err(core_err)?;
        self.commit(format!("mirrored on {axis}"))
    }
}
