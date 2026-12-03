//! A Model Context Protocol server over the `Session`: Claude Code reads the templates
//! and the layout and writes drafts through it, without access to the file system.
//! JSON-RPC 2.0 messages in, responses out; the HTTP transport lives in the mcp-http crate.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::api::{RenderArgs, Session};
use crate::editing::FileKind;
use crate::error::{Error, Result};
use crate::render::{Issue, RenderOutput};

const PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "Mail Viewer renders the Yii 1 mail templates of the SHARC portal with \
stubbed framework classes and a JSON fixture. Through these tools you can read the templates and \
the mail layout and write drafts of them. Drafts never touch the real files: the user reviews \
each draft as a diff in the app and applies or discards it. The app's preview shows drafts as \
soon as you write them. Typical loop: list_files, read_file, edit_draft (or write_draft), render \
to check errors and warnings, repeat. Only templates and the layout are reachable.";

/// The answer to one JSON-RPC message; None for notifications, which get no answer.
pub fn handle_message(session: &Session, message: &Value) -> Option<Value> {
    let id = message.get("id")?.clone();
    let method = message.get("method").and_then(Value::as_str)?;
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => Ok(initialize(&params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => Ok(call_tool(session, &params)),
        unknown => Err(format!("method not found: {unknown}")),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(message) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": message }
        }),
    })
}

fn initialize(params: &Value) -> Value {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    let version = requested
        .filter(|version| PROTOCOL_VERSIONS.contains(version))
        .unwrap_or(PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "mail-viewer", "version": env!("CARGO_PKG_VERSION") },
        "instructions": INSTRUCTIONS
    })
}

fn tool_definitions() -> Value {
    let path = json!({ "type": "string", "description": "Absolute path, as list_files returns it." });
    json!([
        {
            "name": "list_files",
            "description": "Lists the templates and the layout you can read and draft, with their language and whether a draft exists.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "read_file",
            "description": "Returns a template or the layout: the draft if one exists, else the real file. Set original to read the real file anyway.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": path,
                    "original": { "type": "boolean", "description": "Read the real file even if a draft exists." }
                },
                "required": ["path"]
            }
        },
        {
            "name": "write_draft",
            "description": "Saves the full new text of a template or the layout as a draft and returns `php -l` output. The real file is not changed; the user applies drafts in the app.",
            "inputSchema": {
                "type": "object",
                "properties": { "path": path, "text": { "type": "string" } },
                "required": ["path", "text"]
            }
        },
        {
            "name": "edit_draft",
            "description": "Replaces old_text, which must occur exactly once, in the draft (or in the real file when there is no draft yet), saves the result as a draft, and returns `php -l` output.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": path,
                    "old_text": { "type": "string" },
                    "new_text": { "type": "string" }
                },
                "required": ["path", "old_text", "new_text"]
            }
        },
        {
            "name": "render",
            "description": "Renders a template with its saved fixture, the layout, and every draft, and returns the PHP error, the warnings (missing fixture values, stubs), and optionally the HTML.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": path,
                    "language": { "type": "string", "description": "Defaults to the template's language." },
                    "include_html": { "type": "boolean", "description": "Also return the rendered HTML. It is long; leave it off unless you need it." }
                },
                "required": ["path"]
            }
        },
        {
            "name": "list_drafts",
            "description": "Lists the drafts waiting for the user, and whether the real file changed since a draft started.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "discard_draft",
            "description": "Throws a draft away. The real file is not touched.",
            "inputSchema": {
                "type": "object",
                "properties": { "path": path },
                "required": ["path"]
            }
        }
    ])
}

#[derive(Deserialize)]
struct PathInput {
    path: PathBuf,
}

#[derive(Deserialize)]
struct ReadInput {
    path: PathBuf,
    #[serde(default)]
    original: bool,
}

#[derive(Deserialize)]
struct WriteInput {
    path: PathBuf,
    text: String,
}

#[derive(Deserialize)]
struct EditInput {
    path: PathBuf,
    old_text: String,
    new_text: String,
}

#[derive(Deserialize)]
struct RenderInput {
    path: PathBuf,
    language: Option<String>,
    #[serde(default)]
    include_html: bool,
}

/// Tool failures are results with `isError`, so the model sees the message and can react.
fn call_tool(session: &Session, params: &Value) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
    match run_tool(session, name, arguments) {
        Ok(texts) => json!({
            "content": texts.into_iter().map(|text| json!({ "type": "text", "text": text })).collect::<Vec<_>>(),
            "isError": false
        }),
        Err(error) => json!({
            "content": [{ "type": "text", "text": error.to_string() }],
            "isError": true
        }),
    }
}

fn run_tool(session: &Session, name: &str, arguments: Value) -> Result<Vec<String>> {
    match name {
        "list_files" => Ok(vec![pretty(&session.editable_files()?)?]),
        "read_file" => {
            let input: ReadInput = input(name, arguments)?;
            let (file, text) = session.read_editable(&input.path, input.original)?;
            let source = if file.has_draft && !input.original { "draft" } else { "real file" };
            Ok(vec![format!("{} ({source}):", file.path.display()), text])
        }
        "write_draft" => {
            let input: WriteInput = input(name, arguments)?;
            Ok(vec![draft_report(&session.write_draft(&input.path, &input.text)?)])
        }
        "edit_draft" => {
            let input: EditInput = input(name, arguments)?;
            let write = session.edit_draft(&input.path, &input.old_text, &input.new_text)?;
            Ok(vec![draft_report(&write)])
        }
        "render" => {
            let input: RenderInput = input(name, arguments)?;
            let output = render_file(session, &input.path, input.language)?;
            let mut texts = vec![render_report(&output)];
            if input.include_html {
                texts.push(output.html);
            }
            Ok(texts)
        }
        "list_drafts" => Ok(vec![pretty(&session.draft_summaries()?)?]),
        "discard_draft" => {
            let input: PathInput = input(name, arguments)?;
            let file = session.editable(&input.path)?;
            session.workspace().drafts().remove(&file.path)?;
            Ok(vec![format!("Discarded the draft of {}.", file.path.display())])
        }
        unknown => Err(Error::UnknownCommand(format!("tool {unknown}"))),
    }
}

fn render_file(session: &Session, path: &Path, language: Option<String>) -> Result<RenderOutput> {
    let file = session.editable(path)?;
    if file.kind != FileKind::Template {
        return Err(Error::EditMismatch(
            "the layout renders with every template; render a template instead".to_owned(),
        ));
    }
    let language = language.unwrap_or(file.language);
    let settings = session.workspace().settings_for(Some(&language))?;
    let templates_dir = session.workspace().templates_dir(&settings)?;
    let relative = file
        .path
        .strip_prefix(&templates_dir)
        .map_err(|_| Error::NotEditable(file.path.clone()))?;
    let template = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    session.render(RenderArgs {
        template,
        language: Some(language),
        fixture: None,
        use_drafts: Some(true),
    })
}

fn draft_report(write: &crate::editing::DraftWrite) -> String {
    let saved = if write.matches_real_file {
        format!("{} now matches the real file, so no draft is kept.", write.path.display())
    } else {
        format!(
            "Saved a draft of {}. The app's preview shows it; the user applies it from the Drafts view.",
            write.path.display()
        )
    };
    format!("{saved}\nphp -l: {}", write.lint)
}

fn render_report(output: &RenderOutput) -> String {
    let mut lines = vec![format!(
        "Rendered in {} ms, {} characters of HTML.",
        output.duration_ms,
        output.html.len()
    )];
    if !output.used_drafts.is_empty() {
        lines.push(format!("Drafts used: {}", output.used_drafts.join(", ")));
    }
    match &output.error {
        Some(error) => lines.push(format!("Error: {}", issue_line(error))),
        None => lines.push("No error.".to_owned()),
    }
    if output.warnings.is_empty() {
        lines.push("No warnings.".to_owned());
    } else {
        lines.push(format!("{} warnings:", output.warnings.len()));
        lines.extend(output.warnings.iter().map(|warning| format!("- {}", issue_line(warning))));
    }
    lines.join("\n")
}

fn issue_line(issue: &Issue) -> String {
    let location = match (&issue.file, issue.line) {
        (Some(file), Some(line)) => format!(" ({file}:{line})"),
        (Some(file), None) => format!(" ({file})"),
        _ => String::new(),
    };
    let count = if issue.count > 1 { format!(" ×{}", issue.count) } else { String::new() };
    format!("[{}] {}{location}{count}", issue.level, issue.message)
}

fn input<T: DeserializeOwned>(tool: &str, arguments: Value) -> Result<T> {
    serde_json::from_value(arguments).map_err(|source| Error::InvalidArguments {
        command: tool.to_owned(),
        source,
    })
}

fn pretty<T: serde::Serialize>(value: &T) -> Result<String> {
    serde_json::to_string_pretty(value).map_err(Error::Serialize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notifications_get_no_answer() {
        let workspace_dir = std::env::temp_dir().join(format!("mail-viewer-mcp-{}", std::process::id()));
        let session = Session::open(crate::Workspace::open(&workspace_dir).unwrap()).unwrap();
        let notification = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        let initialize = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } });
        let tools = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" });
        let outside = json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "read_file", "arguments": { "path": "/etc/passwd" } } });

        let notification_answer = handle_message(&session, &notification);
        let initialize_answer = handle_message(&session, &initialize).unwrap();
        let tools_answer = handle_message(&session, &tools).unwrap();
        let outside_answer = handle_message(&session, &outside).unwrap();
        std::fs::remove_dir_all(&workspace_dir).unwrap();

        assert!(notification_answer.is_none());
        assert_eq!(initialize_answer["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(tools_answer["result"]["tools"].as_array().unwrap().len(), 7);
        assert_eq!(outside_answer["result"]["isError"], true);
    }
}
