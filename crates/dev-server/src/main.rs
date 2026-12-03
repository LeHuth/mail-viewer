//! `POST /api/<command>` with a JSON body runs the same command the Tauri app runs, and
//! `POST /mcp` is the MCP endpoint for Claude Code. Optionally serves a built frontend,
//! so the UI can be opened in any browser.
//!
//! Usage: dev-server [--port 8797] [--static dist] [--workspace workspace]

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use mail_core::{Session, Workspace};
use serde_json::{Value, json};
use tiny_http::{Header, Method, Request, Response, Server};

const USAGE: &str = "usage: dev-server [--port 8797] [--static dist] [--workspace workspace]";

struct Options {
    port: u16,
    static_root: Option<PathBuf>,
    workspace: PathBuf,
}

fn parse_options() -> Result<Options, String> {
    let mut options = Options {
        port: 8797,
        static_root: None,
        workspace: PathBuf::from("workspace"),
    };
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--port" => {
                let value = arguments.next().ok_or("--port needs a value")?;
                options.port = value.parse().map_err(|_| format!("invalid port {value}"))?;
            }
            "--static" => {
                options.static_root =
                    Some(arguments.next().ok_or("--static needs a folder")?.into())
            }
            "--workspace" => {
                options.workspace = arguments.next().ok_or("--workspace needs a folder")?.into()
            }
            unknown => return Err(format!("unknown argument {unknown}")),
        }
    }
    Ok(options)
}

fn main() -> ExitCode {
    let options = match parse_options() {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let mcp_url = format!("http://127.0.0.1:{}/mcp", options.port);
    let session = match Workspace::open(&options.workspace)
        .and_then(Session::open)
        .and_then(|session| session.with_mcp_url(mcp_url.clone()))
    {
        Ok(session) => session,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };

    let address = format!("127.0.0.1:{}", options.port);
    let server = match Server::http(&address) {
        Ok(server) => server,
        Err(error) => {
            eprintln!("cannot listen on {address}: {error}");
            return ExitCode::FAILURE;
        }
    };
    println!("workspace {}", options.workspace.display());
    println!("listening on http://{address}");
    println!("MCP endpoint {mcp_url}");
    for request in server.incoming_requests() {
        let result = if !mcp_http::is_local_request(&request, options.port) {
            request.respond(mcp_http::json_response(403, &json!({ "error": "only local requests" })))
        } else if request.url() == "/mcp" {
            mcp_http::handle_mcp(&session, request)
        } else if request.url().starts_with("/api/") {
            handle_api(&session, request)
        } else {
            serve_static(options.static_root.as_deref(), request)
        };
        if let Err(error) = result {
            eprintln!("failed to answer request: {error}");
        }
    }
    ExitCode::SUCCESS
}

fn handle_api(session: &Session, mut request: Request) -> std::io::Result<()> {
    if request.method() != &Method::Post {
        return request.respond(json_response(405, &json!({ "error": "use POST" })));
    }
    let command = request.url().trim_start_matches("/api/").to_owned();
    let mut body = String::new();
    request.as_reader().read_to_string(&mut body)?;
    let args: Value = if body.trim().is_empty() {
        Value::Null
    } else {
        match serde_json::from_str(&body) {
            Ok(args) => args,
            Err(error) => {
                return request.respond(json_response(400, &json!({ "error": error.to_string() })));
            }
        }
    };
    let response = match session.handle(&command, args) {
        Ok(value) => json_response(200, &value),
        Err(error) => json_response(422, &json!({ "error": error.to_string() })),
    };
    request.respond(response)
}

fn json_response(status: u16, value: &Value) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_data(value.to_string().into_bytes())
        .with_status_code(status)
        .with_header(header("Content-Type", "application/json"))
}

fn serve_static(root: Option<&Path>, request: Request) -> std::io::Result<()> {
    let Some(root) = root else {
        return request
            .respond(Response::from_string("no --static folder given").with_status_code(404));
    };
    let relative = request
        .url()
        .split('?')
        .next()
        .unwrap_or("/")
        .trim_start_matches('/');
    let relative = if relative.is_empty() {
        "index.html"
    } else {
        relative
    };
    let requested = Path::new(relative);
    if requested
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
    {
        return request.respond(Response::from_string("bad path").with_status_code(400));
    }
    match fs::read(root.join(requested)) {
        Ok(bytes) => {
            let response = Response::from_data(bytes)
                .with_header(header("Content-Type", content_type(requested)));
            request.respond(response)
        }
        Err(_) => request.respond(Response::from_string("not found").with_status_code(404)),
    }
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("png") => "image/png",
        _ => "application/octet-stream",
    }
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("static header is valid")
}
