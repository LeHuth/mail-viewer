//! Runs the PHP harness (`php/harness.php`) on one template.

use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};

const HARNESS: &str = include_str!("../php/harness.php");
const BUILTIN_LAYOUT: &str = include_str!("../php/layout.php");
/// The harness stops itself after 10 s of CPU time; this also stops a template that sleeps or blocks.
const TIMEOUT: Duration = Duration::from_secs(15);
/// Gives each renderer its own scripts folder, so dropping one cannot delete another's.
static RENDERER_COUNT: AtomicUsize = AtomicUsize::new(0);

/// What the harness reads on stdin. Paths are absolute.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderRequest {
    pub template: PathBuf,
    pub templates_dir: PathBuf,
    pub layout: Option<PathBuf>,
    pub language: String,
    pub messages_dir: Option<PathBuf>,
    pub base_url: String,
    pub theme: Value,
    pub constants: Value,
    pub class_constants: Value,
    pub static_methods: Value,
    pub params: Value,
    pub models: Value,
    pub variables: Value,
    pub aliases: Value,
    /// Real file → draft file; the harness includes the draft instead.
    pub overrides: Value,
}

/// A PHP warning or notice, a missing fixture value ("stub"), or the error that stopped rendering.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub level: String,
    pub message: String,
    /// Relative to the templates folder.
    pub file: Option<String>,
    pub line: Option<u32>,
    pub count: u32,
    /// The value that would resolve the issue, which the UI offers to add.
    pub fix: Option<Fix>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FixTarget {
    Fixture,
    Settings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fix {
    pub target: FixTarget,
    /// JSON path in the target: object keys and array indices.
    pub path: Vec<Value>,
    /// Defaults to the missing name itself, so the preview shows where it is used.
    pub value: Value,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderOutput {
    /// Everything rendered before an error, too.
    pub html: String,
    pub warnings: Vec<Issue>,
    pub error: Option<Issue>,
    #[serde(default)]
    pub duration_ms: u64,
    /// The real files whose drafts this render included.
    #[serde(default)]
    pub used_drafts: Vec<String>,
}

/// PHP needs the harness and the built-in layout as files, so they live in a temp folder.
pub struct Renderer {
    scripts_dir: PathBuf,
}

impl Renderer {
    pub fn new() -> Result<Renderer> {
        let number = RENDERER_COUNT.fetch_add(1, Ordering::Relaxed);
        let renderer = Renderer {
            scripts_dir: std::env::temp_dir()
                .join(format!("mail-viewer-{}-{number}", std::process::id())),
        };
        renderer.write_scripts()?;
        Ok(renderer)
    }

    pub fn builtin_layout(&self) -> PathBuf {
        self.scripts_dir.join("layout.php")
    }

    fn harness(&self) -> PathBuf {
        self.scripts_dir.join("harness.php")
    }

    fn write_scripts(&self) -> Result<()> {
        fs::create_dir_all(&self.scripts_dir)
            .map_err(Error::io(format!("creating {}", self.scripts_dir.display())))?;
        for (file, content) in [(self.harness(), HARNESS), (self.builtin_layout(), BUILTIN_LAYOUT)] {
            fs::write(&file, content).map_err(Error::io(format!("writing {}", file.display())))?;
        }
        Ok(())
    }

    pub fn render(&self, php: &str, request: &RenderRequest) -> Result<RenderOutput> {
        // A temp cleaner may have removed the scripts since startup.
        if !self.harness().exists() || !self.builtin_layout().exists() {
            self.write_scripts()?;
        }
        let input = serde_json::to_vec(request).map_err(Error::Serialize)?;
        let started = Instant::now();
        let mut child = Command::new(php)
            .args(["-d", "display_errors=stderr", "-d", "xdebug.mode=off"])
            .arg(self.harness())
            .current_dir(&request.templates_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| Error::Php(format!("could not start {php}: {error}")))?;

        let mut stdin = child.stdin.take().expect("stdin is piped");
        // Writing on its own thread: php may fill its stdout pipe before it reads all of stdin.
        let writer = thread::spawn(move || stdin.write_all(&input));
        let stdout = read_in_background(child.stdout.take().expect("stdout is piped"));
        let stderr = read_in_background(child.stderr.take().expect("stderr is piped"));

        while child.try_wait().map_err(Error::io("waiting for php"))?.is_none() {
            if started.elapsed() > TIMEOUT {
                // The process is stopped either way; a failed kill means it just exited.
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error::RenderTimeout(TIMEOUT.as_secs()));
            }
            thread::sleep(Duration::from_millis(10));
        }
        // A failed write means php exited before reading its input; its output says why.
        let _ = writer.join();
        let stdout = stdout.join().unwrap_or_default();
        let stderr = stderr.join().unwrap_or_default();

        let mut output: RenderOutput = serde_json::from_slice(&stdout)
            .map_err(|_| Error::Php(php_failure(&stdout, &stderr)))?;
        output.duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        Ok(output)
    }

    /// `php -l` on `source`: "No syntax errors detected…" or the parse error.
    pub fn lint(php: &str, source: &str) -> Result<String> {
        let mut child = Command::new(php)
            .args(["-d", "xdebug.mode=off", "-l"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| Error::Php(format!("could not start {php}: {error}")))?;
        let mut stdin = child.stdin.take().expect("stdin is piped");
        let input = source.as_bytes().to_vec();
        let writer = thread::spawn(move || stdin.write_all(&input));
        let output = child.wait_with_output().map_err(Error::io("running php -l"))?;
        // A failed write means php exited early; its output says why.
        let _ = writer.join();
        let lines: Vec<String> = [&output.stderr, &output.stdout]
            .iter()
            .map(|bytes| String::from_utf8_lossy(bytes).trim().to_owned())
            .filter(|text| !text.is_empty())
            .collect();
        Ok(lines.join("\n"))
    }

    pub fn php_version(php: &str) -> Result<String> {
        let output = Command::new(php)
            .args(["-r", "echo PHP_VERSION;"])
            .output()
            .map_err(|error| Error::Php(format!("could not start {php}: {error}")))?;
        if !output.status.success() {
            return Err(Error::Php(php_failure(&output.stdout, &output.stderr)));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        // Only temp copies of embedded files; nothing is lost if this fails.
        let _ = fs::remove_dir_all(&self.scripts_dir);
    }
}

fn read_in_background(mut pipe: impl Read + Send + 'static) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buffer = Vec::new();
        // A read error leaves the output short, and parsing it then reports the failure.
        let _ = pipe.read_to_end(&mut buffer);
        buffer
    })
}

fn php_failure(stdout: &[u8], stderr: &[u8]) -> String {
    let message = [stderr, stdout]
        .iter()
        .map(|bytes| String::from_utf8_lossy(bytes).trim().to_owned())
        .find(|text| !text.is_empty())
        .unwrap_or_else(|| "no output".to_owned());
    format!("php failed: {message}")
}
