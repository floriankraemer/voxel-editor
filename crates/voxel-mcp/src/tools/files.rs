use crate::params::*;
use crate::server::{internal, text, VoxelMcpServer};
use rmcp::{
    handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router,
    ErrorData as McpError,
};
use std::path::{Path, PathBuf};
use voxel_export::{ExportScope, GodotExport};
use voxel_vox::{load_path, save_path};

#[tool_router(router = file_router, vis = "pub(super)")]
impl VoxelMcpServer {
    #[tool(description = "Save current project to a .vox path")]
    fn save_vox(
        &self,
        Parameters(PathParams { path }): Parameters<PathParams>,
    ) -> Result<CallToolResult, McpError> {
        let path = PathBuf::from(path);
        save_path(&self.state.project, &path).map_err(internal)?;
        *self.state.path.lock() = path.clone();
        Ok(text(format!("saved {}", path.display())))
    }

    #[tool(description = "Load a MagicaVoxel .vox file into the editor session")]
    fn load_vox(
        &self,
        Parameters(PathParams { path }): Parameters<PathParams>,
    ) -> Result<CallToolResult, McpError> {
        let path = PathBuf::from(path);
        self.replace_project_from(&path)?;
        *self.state.path.lock() = path.clone();
        Ok(text(format!("loaded {}", path.display())))
    }

    #[tool(
        description = "Reload the bound .vox from disk into this MCP session. The GUI watches the same file and auto-reloads after generate/save — the user does not need to click Reload."
    )]
    fn reload(&self) -> Result<CallToolResult, McpError> {
        let path = self.state.path.lock().clone();
        self.replace_project_from(&path)?;
        Ok(text(format!("reloaded {}", path.display())))
    }

    #[tool(
        description = "Export for Godot 4: writes a .glb (glTF 2.0, Y-up, vertex colors, unlit) plus a .tscn wrapper. 1 voxel = 1 Godot unit. MagicaVoxel Z-up is converted to Godot Y-up. scope: world (all objects, default) or model (active model only). Drop the .glb into a Godot project; if the .tscn is in a subfolder, fix its res:// path or instance the .glb directly."
    )]
    fn export_godot(
        &self,
        Parameters(p): Parameters<ExportGodotParams>,
    ) -> Result<CallToolResult, McpError> {
        let scope = voxel_export::ExportScope::parse(&p.scope)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let out =
            voxel_export::export_godot(&self.state.project, &p.path, scope).map_err(internal)?;
        Ok(text(export_report(&out, scope)))
    }

    fn replace_project_from(&self, path: &Path) -> Result<(), McpError> {
        let loaded = load_path(path).map_err(internal)?;
        self.state.project.replace_with(&loaded);
        Ok(())
    }
}

fn export_report(out: &GodotExport, scope: ExportScope) -> String {
    serde_json::json!({
        "glb": out.glb_path.display().to_string(),
        "tscn": out.tscn_path.display().to_string(),
        "scope": match scope {
            ExportScope::World => "world",
            ExportScope::ActiveModel => "model",
        },
        "meshes": out.meshes,
        "vertices": out.vertices,
        "triangles": out.triangles,
        "note": "Godot 4: instance the .glb (vertex colors). 1 voxel = 1 unit. Z-up → Y-up."
    })
    .to_string()
}
