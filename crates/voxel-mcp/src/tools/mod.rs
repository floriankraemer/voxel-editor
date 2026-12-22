//! Tool implementations, grouped by what they act on.

mod files;
mod paint;
mod volume;
mod world;

use crate::server::VoxelMcpServer;
use rmcp::handler::server::router::tool::ToolRouter;

pub(crate) fn router() -> ToolRouter<VoxelMcpServer> {
    VoxelMcpServer::paint_router()
        + VoxelMcpServer::volume_router()
        + VoxelMcpServer::world_router()
        + VoxelMcpServer::file_router()
}
