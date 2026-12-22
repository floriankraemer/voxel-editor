//! MCP server exposing MagicaVoxel-like voxel editing tools.

mod params;
mod server;
mod state;
mod tools;

pub use server::VoxelMcpServer;
pub use state::{ensure_project_file, VoxelMcpState};
