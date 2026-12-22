use crate::params::*;
use crate::server::{core_err, text, VoxelMcpServer};
use rmcp::{
    handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router,
    ErrorData as McpError,
};
use voxel_core::{BrushKind, ColorRgba, IVec3};

#[tool_router(router = paint_router, vis = "pub(super)")]
impl VoxelMcpServer {
    #[tool(
        description = "Set or erase a single voxel. color=0 erases; 1..=255 paints with palette index."
    )]
    fn set_voxel(
        &self,
        Parameters(SetVoxelParams { x, y, z, color }): Parameters<SetVoxelParams>,
    ) -> Result<CallToolResult, McpError> {
        self.state
            .project
            .set_voxel(x, y, z, color)
            .map_err(core_err)?;
        self.commit(format!("set ({x},{y},{z}) = {color}"))
    }

    #[tool(description = "Erase a single voxel (same as set_voxel with color 0)")]
    fn erase_voxel(
        &self,
        Parameters(Vec3Params { x, y, z }): Parameters<Vec3Params>,
    ) -> Result<CallToolResult, McpError> {
        self.state.project.erase_voxel(x, y, z).map_err(core_err)?;
        self.commit(format!("erased ({x},{y},{z})"))
    }

    #[tool(description = "Fill an axis-aligned box with a palette color (inclusive bounds)")]
    fn fill_box(
        &self,
        Parameters(p): Parameters<FillBoxParams>,
    ) -> Result<CallToolResult, McpError> {
        let n = self
            .state
            .project
            .fill_box(
                IVec3::new(p.min_x, p.min_y, p.min_z),
                IVec3::new(p.max_x, p.max_y, p.max_z),
                p.color,
            )
            .map_err(core_err)?;
        self.commit(format!("fill_box changed {n} voxels"))
    }

    #[tool(description = "Fill a sphere centered at (x,y,z) with given radius and palette color")]
    fn fill_sphere(
        &self,
        Parameters(p): Parameters<FillSphereParams>,
    ) -> Result<CallToolResult, McpError> {
        let n = self
            .state
            .project
            .fill_sphere(IVec3::new(p.x, p.y, p.z), p.radius, p.color)
            .map_err(core_err)?;
        self.commit(format!("fill_sphere changed {n} voxels"))
    }

    #[tool(description = "Flood-fill connected region of same color starting at (x,y,z)")]
    fn flood_fill(
        &self,
        Parameters(p): Parameters<FloodFillParams>,
    ) -> Result<CallToolResult, McpError> {
        let n = self
            .state
            .project
            .flood_fill(IVec3::new(p.x, p.y, p.z), p.color)
            .map_err(core_err)?;
        self.commit(format!("flood_fill changed {n} voxels"))
    }

    #[tool(description = "Apply the current brush (kind/radius/mirror + active color) at a point")]
    fn apply_brush(
        &self,
        Parameters(p): Parameters<ApplyBrushParams>,
    ) -> Result<CallToolResult, McpError> {
        let n = self
            .state
            .project
            .apply_brush(IVec3::new(p.x, p.y, p.z))
            .map_err(core_err)?;
        self.commit(format!("apply_brush changed {n} voxels"))
    }

    #[tool(
        description = "Configure brush: kind=voxel|box|sphere|erase|flood_fill, optional mirror axes"
    )]
    fn set_brush(
        &self,
        Parameters(p): Parameters<BrushParams>,
    ) -> Result<CallToolResult, McpError> {
        let kind: BrushKind = p.kind.parse().map_err(core_err)?;
        self.state.project.set_brush(kind, p.radius, p.mirror());
        Ok(text(format!(
            "brush kind={} radius={} mirror=({},{},{})",
            p.kind, p.radius, p.mirror_x, p.mirror_y, p.mirror_z
        )))
    }

    #[tool(description = "Set active paint color (palette index 1..=255)")]
    fn set_active_color(
        &self,
        Parameters(ActiveColorParams { index }): Parameters<ActiveColorParams>,
    ) -> Result<CallToolResult, McpError> {
        if index == 0 {
            return Err(McpError::invalid_params("index must be 1..=255", None));
        }
        self.state.project.set_active_color(index);
        Ok(text(format!("active color = {index}")))
    }

    #[tool(description = "Set a palette RGBA color at index 1..=255")]
    fn set_palette_color(
        &self,
        Parameters(p): Parameters<PaletteColorParams>,
    ) -> Result<CallToolResult, McpError> {
        self.state
            .project
            .set_palette_color(p.index, ColorRgba::new(p.r, p.g, p.b, p.a))
            .map_err(core_err)?;
        self.commit(format!(
            "palette[{}] = rgba({},{},{},{})",
            p.index, p.r, p.g, p.b, p.a
        ))
    }

    #[tool(description = "Get palette color RGBA at index")]
    fn get_palette_color(
        &self,
        Parameters(ActiveColorParams { index }): Parameters<ActiveColorParams>,
    ) -> Result<CallToolResult, McpError> {
        let c = self.state.project.with_inner(|p| p.palette.get(index));
        Ok(text(format!(
            "palette[{index}] = rgba({},{},{},{})",
            c.r, c.g, c.b, c.a
        )))
    }
}
