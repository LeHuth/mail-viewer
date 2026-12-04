use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{context}: {source}")]
    Io {
        context: String,
        source: std::io::Error,
    },
    #[error("no templates folder is set")]
    NoTemplatesDir,
    #[error("templates folder {0} does not exist")]
    MissingTemplatesDir(PathBuf),
    #[error("invalid template path {0}")]
    InvalidTemplatePath(String),
    #[error("template {0} does not exist")]
    MissingTemplate(PathBuf),
    #[error("layout {0} does not exist")]
    MissingLayout(PathBuf),
    #[error("{what} is not valid JSON: {source}")]
    InvalidJson {
        what: &'static str,
        source: serde_json::Error,
    },
    #[error("invalid settings: {0}")]
    InvalidSettings(String),
    #[error("invalid fixture: {0}")]
    InvalidFixture(&'static str),
    #[error("{0} is not a template or the layout of this workspace")]
    NotEditable(PathBuf),
    #[error("there is no draft of {0}")]
    NoDraft(PathBuf),
    #[error("{0} changed since the draft started; discard the draft or apply it anyway")]
    DraftConflict(PathBuf),
    #[error("{0}")]
    EditMismatch(String),
    #[error("{0}")]
    Php(String),
    #[error("rendering took longer than {0} seconds and was stopped")]
    RenderTimeout(u64),
    #[error("no Chromium-based browser found (Chrome, Chromium or Edge); set browser in the settings")]
    NoBrowser,
    #[error("JPG export failed: {0}")]
    Export(String),
    #[error("the browser took longer than {0} seconds and was stopped")]
    ExportTimeout(u64),
    #[error("unknown command {0}")]
    UnknownCommand(String),
    #[error("invalid arguments for {command}: {source}")]
    InvalidArguments {
        command: String,
        source: serde_json::Error,
    },
    #[error("could not serialize the response: {0}")]
    Serialize(serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// For `map_err`: wraps an I/O error with what was being done.
    pub(crate) fn io(context: impl Into<String>) -> impl FnOnce(std::io::Error) -> Error {
        let context = context.into();
        move |source| Error::Io { context, source }
    }
}
