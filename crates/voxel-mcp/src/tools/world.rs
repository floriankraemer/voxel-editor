use crate::params::*;
use crate::server::{core_err, text, VoxelMcpServer};
use rmcp::{
    handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router,
    ErrorData as McpError,
};
use voxel_core::{EditMode, IVec3};

#[tool_router(router = world_router, vis = "pub(super)")]
impl VoxelMcpServer {
    #[tool(description = "List world objects: id, name, translation, model_id")]
    fn list_objects(&self) -> Result<CallToolResult, McpError> {
        let info = self.state.project.info_json();
        Ok(text(info["objects"].to_string()))
    }

    #[tool(description = "Select a world object by transform node id (also sets active model)")]
    fn select_object(
        &self,
        Parameters(NodeIdParams { node_id }): Parameters<NodeIdParams>,
    ) -> Result<CallToolResult, McpError> {
        self.state.project.select_node(Some(node_id));
        Ok(text(format!("selected node {node_id}")))
    }

    #[tool(description = "Set active model index for voxel paint tools")]
    fn set_active_model(
        &self,
        Parameters(ModelIdParams { model_id }): Parameters<ModelIdParams>,
    ) -> Result<CallToolResult, McpError> {
        if !self.state.project.set_active_model(model_id as usize) {
            return Err(McpError::invalid_params("model_id out of range", None));
        }
        Ok(text(format!("active model = {model_id}")))
    }

    #[tool(description = "Set world edit mode: model | world")]
    fn set_edit_mode(
        &self,
        Parameters(EditModeParams { mode }): Parameters<EditModeParams>,
    ) -> Result<CallToolResult, McpError> {
        let parsed: EditMode = mode.parse().map_err(core_err)?;
        self.state.project.set_edit_mode(parsed);
        Ok(text(format!("edit_mode = {mode}")))
    }

    #[tool(description = "Translate a world object (transform node) to x,y,z")]
    fn set_object_translation(
        &self,
        Parameters(p): Parameters<ObjectTranslationParams>,
    ) -> Result<CallToolResult, McpError> {
        if !self
            .state
            .project
            .set_object_translation(p.node_id, IVec3::new(p.x, p.y, p.z))
        {
            return Err(McpError::invalid_params("node is not a transform", None));
        }
        self.commit(format!("node {} → ({},{},{})", p.node_id, p.x, p.y, p.z))
    }

    #[tool(description = "Add a new empty object (default 32³) at translation")]
    fn add_object(
        &self,
        Parameters(p): Parameters<AddObjectParams>,
    ) -> Result<CallToolResult, McpError> {
        let size = if p.size == 0 { 32 } else { p.size };
        let id = self
            .state
            .project
            .add_object(&p.name, size, IVec3::new(p.x, p.y, p.z))
            .map_err(core_err)?;
        self.commit(format!("added object node_id={id}"))
    }

    #[tool(description = "Duplicate the active model as a new world object at translation")]
    fn duplicate_object(
        &self,
        Parameters(p): Parameters<AddObjectParams>,
    ) -> Result<CallToolResult, McpError> {
        let id = self
            .state
            .project
            .duplicate_active_object(&p.name, IVec3::new(p.x, p.y, p.z))
            .map_err(core_err)?;
        self.commit(format!("duplicated → node_id={id}"))
    }
}
