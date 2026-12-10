//! Model Context Protocol (MCP) server for encoderCraft.
//!
//! Enables AI coding agents and autonomous pair programmers to submit transcode jobs,
//! inspect render queue status, list factory presets, and probe media metadata.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod bridge;
pub mod roots;
pub mod server;
pub mod tools;

pub use bridge::{Bridge, McpBridgeServer};
pub use roots::AutomationRoots;
pub use server::McpServer;
pub use tools::{call_tool, call_tool_with_roots, list_tools};
