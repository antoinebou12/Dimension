//! Stdio JSON-RPC 2.0 MCP server binary for Dimension Studio (`dimension-studio-mcp`).

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    use editor::StudioMcpServer;
    use std::io::{self, BufRead, Write};

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut server = StudioMcpServer::new();

    for line in stdin.lock().lines() {
        let Ok(raw) = line else { break };
        if let Some(reply) = server.handle_message(&raw)
            && (writeln!(out, "{reply}").is_err() || out.flush().is_err())
        {
            break;
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {}
