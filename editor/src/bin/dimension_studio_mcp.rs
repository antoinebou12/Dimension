//! MCP server for Dimension Studio over standard input and output (`dimension-studio-mcp`).
//!
//! An MCP client starts this program; see `editor/README.md` for the settings of a client.

/// Answers until the client closes the input.
#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::io::Result<()> {
    editor::mcp::serve(std::io::stdin().lock(), std::io::stdout().lock())
}

/// A browser has no processes, but `cargo build --target wasm32-unknown-unknown` builds this too.
#[cfg(target_arch = "wasm32")]
fn main() {}
