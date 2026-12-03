//! Thin Tauri shell: one `call` command forwards to mail-core's `Session`,
//! the same entry point the dev server uses.

use std::path::PathBuf;
use std::sync::Arc;

use mail_core::{Session, Workspace};
use serde_json::Value;
use tauri::Manager;

/// Async so Tauri keeps it off the main thread; a render waits for php.
#[tauri::command]
async fn call(
    session: tauri::State<'_, Arc<Session>>,
    command: String,
    args: Value,
) -> Result<Value, String> {
    let session = Arc::clone(&session);
    tauri::async_runtime::spawn_blocking(move || {
        session
            .handle(&command, args)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("command failed: {error}"))?
}

/// `MAIL_VIEWER_MCP_PORT`, else the dev server's port, so Claude Code's MCP config fits both.
fn mcp_port() -> u16 {
    std::env::var("MAIL_VIEWER_MCP_PORT")
        .ok()
        .and_then(|port| port.parse().ok())
        .unwrap_or(mcp_http::DEFAULT_PORT)
}

/// `MAIL_VIEWER_WORKSPACE` wins. Debug builds use the repository's `workspace`
/// folder with the example; release builds keep one in the app data folder.
fn workspace_dir(app: &tauri::App) -> tauri::Result<PathBuf> {
    if let Some(dir) = std::env::var_os("MAIL_VIEWER_WORKSPACE") {
        return Ok(dir.into());
    }
    if cfg!(debug_assertions) {
        return Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../workspace"));
    }
    Ok(app.path().app_data_dir()?.join("workspace"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let port = mcp_port();
            let session = Session::open(Workspace::open(&workspace_dir(app)?)?)?
                .with_mcp_url(format!("http://127.0.0.1:{port}/mcp"))?;
            let session = Arc::new(session);
            // Without the MCP server (port taken, e.g. by the dev server) the app still works.
            if let Err(message) = mcp_http::spawn(Arc::clone(&session), port) {
                eprintln!("MCP server not started: {message}");
            }
            app.manage(session);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("error while running the Tauri application");
}
