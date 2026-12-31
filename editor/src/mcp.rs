//! Model Context Protocol (MCP) server, so that an AI can build scenes and look at them.
//!
//! A client starts the program `dimension-studio-mcp` and writes one JSON-RPC 2.0 message per line to its
//! standard input. The answers come back on the standard output, one per line. [`McpServer`] turns
//! one line into its answer and knows nothing about processes, so tests can call it directly;
//! [`serve`] connects it to a reader and a writer.
//!
//! Two generations of the protocol are in use, and this server speaks both:
//!
//! - **2026-07-28** has no handshake. Every request names its version in `params._meta`.
//! - **2025-11-25**, **2025-06-18** and **2024-11-05** open with `initialize`, and the requests after
//!   it have no version of their own.
//!
//! Several scenes can be open at once. `new_scene` and `load_preset` return a `scene_id`, and a tool
//! that gets none works on the scene that was opened last. The server reads no files, and writes one
//! only if a call names it with `output_path`.
//!
//! Left out: subscriptions, prompts, progress messages, and the revision 2025-03-26, which needs
//! batches.
//!
//! Source: "Model Context Protocol specification", revisions 2026-07-28, 2025-11-25
//! and 2024-11-05,
//! <https://modelcontextprotocol.io/specification>.

mod adapter;
mod params;
mod tools;

use parse::json::{Map, Value, json};
use std::io::{self, BufRead, Read, Write};
use tools::{Output, Scenes};

/// The revision without a handshake.
pub const PROTOCOL_VERSION: &str = "2026-07-28";

/// The revisions that open with `initialize`, newest first.
pub const HANDSHAKE_VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2024-11-05"];

/// Longest message in bytes that [`serve`] reads.
pub const LONGEST_MESSAGE: usize = 16 * 1024 * 1024;

/// JSON-RPC error codes that the server uses.
mod code {
    pub(super) const PARSE: i32 = -32700;
    pub(super) const INVALID_REQUEST: i32 = -32600;
    pub(super) const METHOD_NOT_FOUND: i32 = -32601;
    pub(super) const INVALID_PARAMS: i32 = -32602;
    /// Before 2026-07-28 only.
    pub(super) const RESOURCE_NOT_FOUND: i32 = -32002;
    pub(super) const UNSUPPORTED_VERSION: i32 = -32022;
}

const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const META_SERVER: &str = "io.modelcontextprotocol/serverInfo";

const INSTRUCTIONS: &str = "Build and simulate 3D and 2D physics scenes. Start with new_scene or \
    load_preset; both open a scene of its own, and the other tools work on the one that was opened \
    last, or on the one with the given scene_id. Units are m, kg, s and degrees; y is up and the \
    floor is at y = 0. edit_scene changes a scene with a list of commands. studio_schema with a kind \
    lists the properties that such an object has, and get_node shows them with their values. \
    water becomes any liquid with water.liquid, and terrain any land with shape.land and sculpt. Run \
    step_simulation, and look at a 3D scene with render_screenshot. Scenes live as long as this \
    process: keep one with export_scene. import_asset opens such a file again, and Dimension Studio \
    does so too.";

struct RpcError {
    code: i32,
    message: String,
    data: Option<Value>,
}

impl RpcError {
    fn new(code: i32, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    fn with(mut self, data: Value) -> Self {
        self.data = Some(data);
        self
    }
}

/// Which rules a request follows.
#[derive(Clone, Copy, PartialEq)]
enum Era {
    /// 2026-07-28: every request stands on its own.
    Stateless,
    /// Up to 2025-11-25: after `initialize`.
    Handshake,
}

/// The server: it takes one message and gives the answer.
///
/// # Examples
///
/// ```
/// use editor::mcp::McpServer;
///
/// let mut server = McpServer::new();
/// let answer = server.handle(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#);
/// assert_eq!(answer.as_deref(), Some(r#"{"id":1,"jsonrpc":"2.0","result":{}}"#));
/// // A notification has no id and gets no answer.
/// assert_eq!(server.handle(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#), None);
/// ```
#[derive(Default)]
pub struct McpServer {
    scenes: Scenes,
    /// Whether the client opened with `initialize`.
    handshake: bool,
}

impl McpServer {
    /// Creates a server with one open scene.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Answers one message. Notifications get no answer.
    ///
    /// The answer is one line of JSON without a line break at its end.
    pub fn handle(&mut self, message: &str) -> Option<String> {
        let (id, result) = match read_message(message) {
            Ok(None) => return None,
            Ok(Some((id, method, params))) => (Some(id), self.call(&method, &params)),
            Err((id, error)) => (id, Err(error)),
        };
        let mut answer = json!({"jsonrpc": "2.0"});
        // Without an id, the message was so broken that it could not be read.
        if let Some(id) = id {
            answer["id"] = id;
        }
        match result {
            Ok(result) => answer["result"] = result,
            Err(e) => {
                answer["error"] = json!({"code": e.code, "message": e.message});
                if let Some(data) = e.data {
                    answer["error"]["data"] = data;
                }
            }
        }
        Some(answer.to_string())
    }

    fn call(&mut self, method: &str, params: &Map) -> Result<Value, RpcError> {
        if method == "initialize" {
            return self.initialize(params);
        }
        let era = self.era(method, params)?;
        // How long a client may keep the answer: these lists are always the same.
        let mut keep = Some(json!({"ttlMs": 3_600_000, "cacheScope": "public"}));
        let mut result = match method {
            "ping" if era == Era::Handshake => return Ok(json!({})),
            "server/discover" if era == Era::Stateless => {
                let versions = supported_versions();
                json!({
                    "supportedVersions": versions,
                    "capabilities": capabilities(),
                    "instructions": INSTRUCTIONS,
                })
            }
            "tools/list" => {
                only_page(params)?;
                json!({"tools": tools::list()})
            }
            "resources/list" => {
                only_page(params)?;
                json!({"resources": tools::resources()})
            }
            "resources/templates/list" => {
                only_page(params)?;
                json!({"resourceTemplates": tools::resource_templates()})
            }
            "resources/read" => {
                let uri = params.get("uri").and_then(Value::as_str);
                let uri = uri.ok_or_else(|| invalid("'uri' has to be a text"))?;
                let Some((text, fixed)) = self.scenes.resource(uri) else {
                    let code = match era {
                        Era::Stateless => code::INVALID_PARAMS,
                        Era::Handshake => code::RESOURCE_NOT_FOUND,
                    };
                    let error = RpcError::new(code, "Resource not found");
                    return Err(error.with(json!({"uri": uri})));
                };
                if !fixed {
                    keep = Some(json!({"ttlMs": 0, "cacheScope": "private"}));
                }
                json!({"contents": [{"uri": uri, "mimeType": "application/json", "text": text}]})
            }
            "tools/call" => {
                keep = None;
                self.call_tool(params)?
            }
            _ => {
                let error = RpcError::new(code::METHOD_NOT_FOUND, "Method not found");
                return Err(error.with(json!({"method": method})));
            }
        };
        if era == Era::Stateless {
            result["resultType"] = "complete".into();
            result["_meta"] = json!({META_SERVER: server_info()});
            for (key, value) in keep.iter().filter_map(Value::as_object).flatten() {
                result[key] = value.clone();
            }
        }
        Ok(result)
    }

    /// Opens the older protocol. An unknown version gets the newest one that this server knows.
    fn initialize(&mut self, params: &Map) -> Result<Value, RpcError> {
        let asked = params.get("protocolVersion");
        let known = HANDSHAKE_VERSIONS
            .into_iter()
            .find(|v| asked == Some(&json!(v)));
        self.handshake = true;
        Ok(json!({
            "protocolVersion": known.unwrap_or(HANDSHAKE_VERSIONS[0]),
            "capabilities": capabilities(),
            "serverInfo": server_info(),
            "instructions": INSTRUCTIONS,
        }))
    }

    fn era(&self, method: &str, params: &Map) -> Result<Era, RpcError> {
        let meta = params.get("_meta").and_then(Value::as_object);
        match meta.and_then(|m| m.get(META_VERSION)) {
            Some(Value::String(version)) if version == PROTOCOL_VERSION => {
                let capabilities = meta.and_then(|m| m.get(META_CAPABILITIES));
                if capabilities.is_some_and(Value::is_object) {
                    Ok(Era::Stateless)
                } else {
                    Err(invalid(&format!(
                        "_meta needs the object '{META_CAPABILITIES}'"
                    )))
                }
            }
            Some(Value::String(version)) => {
                let error =
                    RpcError::new(code::UNSUPPORTED_VERSION, "Unsupported protocol version");
                let supported = supported_versions();
                Err(error.with(json!({"supported": supported, "requested": version})))
            }
            Some(_) => Err(invalid(&format!("'{META_VERSION}' has to be a text"))),
            None if self.handshake || method == "ping" => Ok(Era::Handshake),
            None => Err(invalid(&format!(
                "params._meta needs '{META_VERSION}'. Clients up to {} send 'initialize' first.",
                HANDSHAKE_VERSIONS[0]
            ))),
        }
    }

    fn call_tool(&mut self, params: &Map) -> Result<Value, RpcError> {
        let name = params.get("name").and_then(Value::as_str);
        let name = name.ok_or_else(|| invalid("'name' has to be a text"))?;
        let none = Map::new();
        let arguments = match params.get("arguments") {
            None => &none,
            Some(Value::Object(given)) => given,
            Some(_) => return Err(invalid("'arguments' has to be an object")),
        };
        let tool = tools::find(name).ok_or_else(|| invalid(&format!("Unknown tool: {name}")))?;
        // Wrong arguments are an answer of the tool: the model reads it and tries again.
        Ok(match self.scenes.run(tool, arguments) {
            Ok(Output { value, png }) => {
                let mut content = vec![json!({"type": "text", "text": value.to_string()})];
                if let Some(png) = png {
                    let data = exchange::base64::encode(&png);
                    content.push(json!({"type": "image", "data": data, "mimeType": "image/png"}));
                }
                json!({"content": content, "isError": false})
            }
            Err(problem) => {
                json!({"content": [{"type": "text", "text": problem}], "isError": true})
            }
        })
    }
}

/// Reads messages line by line and writes the answers, until the input ends.
///
/// # Errors
///
/// Only if reading or writing fails. A broken message gets an answer that says so.
pub fn serve(mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut server = McpServer::new();
    let mut line = Vec::new();
    loop {
        line.clear();
        let most = LONGEST_MESSAGE as u64 + 1;
        if input.by_ref().take(most).read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        let answer = if line.len() > LONGEST_MESSAGE && line.last() != Some(&b'\n') {
            skip_line(&mut input)?;
            let text = format!("a message has at most {LONGEST_MESSAGE} bytes");
            Some(json!({"jsonrpc": "2.0", "error": {"code": code::INVALID_REQUEST, "message": text}}).to_string())
        } else {
            let text = String::from_utf8_lossy(&line);
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            server.handle(text)
        };
        if let Some(answer) = answer {
            writeln!(output, "{answer}")?;
            output.flush()?;
        }
    }
}

fn skip_line(input: &mut impl BufRead) -> io::Result<()> {
    loop {
        let part = input.fill_buf()?;
        let end = part.iter().position(|&b| b == b'\n');
        let (used, done) = (
            end.map_or(part.len(), |i| i + 1),
            end.is_some() || part.is_empty(),
        );
        input.consume(used);
        if done {
            return Ok(());
        }
    }
}

type Request = (Value, String, Map);

/// The id, method and parameters of a request; nothing for a message that needs no answer.
fn read_message(text: &str) -> Result<Option<Request>, (Option<Value>, RpcError)> {
    let bad = |text: &str| RpcError::new(code::INVALID_REQUEST, text);
    let message: Value = parse::json::from_str(text).map_err(|e| {
        let error = RpcError::new(code::PARSE, "Parse error: Invalid JSON");
        (None, error.with(json!({"reason": e.to_string()})))
    })?;
    let Value::Object(mut message) = message else {
        let text = "a message is one JSON object; this protocol has no batches";
        return Err((None, bad(text)));
    };
    let id = match message.remove("id") {
        Some(id) if id.is_string() || id.as_i64().is_some() => Some(id),
        None => None,
        Some(_) => return Err((None, bad("'id' has to be a text or a whole number"))),
    };
    if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err((id, bad("'jsonrpc' has to be \"2.0\"")));
    }
    let method = match message.remove("method") {
        Some(Value::String(method)) => method,
        // An answer to a request. This server sends none, so there is nothing to do.
        None if message.contains_key("result") || message.contains_key("error") => return Ok(None),
        _ => return Err((id, bad("'method' has to be a text"))),
    };
    let Some(id) = id else {
        return Ok(None);
    };
    match message.remove("params") {
        None => Ok(Some((id, method, Map::new()))),
        Some(Value::Object(params)) => Ok(Some((id, method, params))),
        Some(_) => Err((Some(id), invalid("'params' has to be an object"))),
    }
}

/// Every list fits on one page, so there is no cursor that a client could have.
fn only_page(params: &Map) -> Result<(), RpcError> {
    match params.get("cursor") {
        None => Ok(()),
        Some(_) => Err(invalid("Invalid cursor")),
    }
}

fn invalid(message: &str) -> RpcError {
    RpcError::new(code::INVALID_PARAMS, message)
}

fn supported_versions() -> Vec<&'static str> {
    let mut versions = vec![PROTOCOL_VERSION];
    versions.extend(HANDSHAKE_VERSIONS);
    versions
}

fn capabilities() -> Value {
    json!({"tools": {}, "resources": {}})
}

fn server_info() -> Value {
    json!({
        "name": "dimension-studio-mcp",
        "title": "Dimension Studio",
        "version": env!("CARGO_PKG_VERSION"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_is_too_long_is_refused_and_the_next_one_works() {
        let mut input = vec![b'x'; LONGEST_MESSAGE + 100];
        input.extend_from_slice(b"\n{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"}\n");
        let mut output = Vec::new();
        serve(input.as_slice(), &mut output).unwrap();
        let answers: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| parse::json::from_str(line).unwrap())
            .collect();
        assert_eq!(answers[0]["error"]["code"], code::INVALID_REQUEST);
        assert_eq!(answers[1], json!({"jsonrpc": "2.0", "id": 7, "result": {}}));
        assert_eq!(answers.len(), 2);
    }
}
