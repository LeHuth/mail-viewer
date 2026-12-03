//! The editing loop Claude Code runs through the MCP server: edit a template as a draft,
//! render it, and apply it to the real file. Needs a `php` binary; skipped without one.

use std::fs;
use std::process::Command;

use mail_core::mcp::handle_message;
use mail_core::{Session, Workspace};
use serde_json::{Value, json};

fn call_tool(session: &Session, name: &str, arguments: Value) -> Value {
    let message = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": name, "arguments": arguments }
    });
    handle_message(session, &message).unwrap()["result"].clone()
}

#[test]
fn a_draft_renders_and_applies_and_nothing_outside_the_templates_is_reachable() {
    if Command::new("php").arg("-v").output().is_err() {
        eprintln!("php not found; skipping");
        return;
    }
    let dir = std::env::temp_dir().join(format!("mail-viewer-drafts-test-{}", std::process::id()));
    let templates = dir.join("templates");
    fs::create_dir_all(&templates).unwrap();
    let template = templates.join("report.php");
    fs::write(&template, "<p>real text</p>").unwrap();
    let session = Session::open(Workspace::open(&dir.join("workspace")).unwrap()).unwrap();
    session
        .handle("setTemplatesDir", json!({ "path": templates }))
        .unwrap();
    session
        .handle("setSetting", json!({ "path": ["layout"], "value": "none" }))
        .unwrap();
    let template_path = template.canonicalize().unwrap();

    let edit = call_tool(
        &session,
        "edit_draft",
        json!({ "path": template_path, "old_text": "real text", "new_text": "draft text" }),
    );
    let outside = call_tool(
        &session,
        "read_file",
        json!({ "path": dir.join("workspace/settings.json") }),
    );
    let with_draft = session
        .handle("render", json!({ "template": "report.php" }))
        .unwrap();
    let without_draft = session
        .handle("render", json!({ "template": "report.php", "useDrafts": false }))
        .unwrap();
    let real_before_apply = fs::read_to_string(&template).unwrap();
    session
        .handle("applyDraft", json!({ "path": template_path }))
        .unwrap();
    let real_after_apply = fs::read_to_string(&template).unwrap();
    let drafts_after_apply = session.handle("listDrafts", Value::Null).unwrap();
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(edit["isError"], false, "{edit}");
    assert!(edit["content"][0]["text"].as_str().unwrap().contains("No syntax errors"));
    assert_eq!(outside["isError"], true);
    assert_eq!(with_draft["html"], "<p>draft text</p>");
    assert_eq!(with_draft["usedDrafts"], json!([template_path]));
    assert_eq!(without_draft["html"], "<p>real text</p>");
    assert_eq!(real_before_apply, "<p>real text</p>");
    assert_eq!(real_after_apply, "<p>draft text</p>");
    assert_eq!(drafts_after_apply, json!([]));
}
