//! What Claude Code may edit through the MCP server: the templates and the layout of the
//! workspace, in every language. Edits become drafts; only the user applies them.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::api::Session;
use crate::error::{Error, Result};
use crate::render::Renderer;
use crate::workspace::Layout;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FileKind {
    Template,
    Layout,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditableFile {
    pub path: PathBuf,
    pub kind: FileKind,
    /// The first language whose settings reach the file.
    pub language: String,
    pub has_draft: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftWrite {
    pub path: PathBuf,
    /// The text equals the real file, so no draft is kept.
    pub matches_real_file: bool,
    /// The output of `php -l` for the new text.
    pub lint: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftSummary {
    pub path: PathBuf,
    /// None when the file is no longer a template or layout of the workspace.
    pub kind: Option<FileKind>,
    /// The real file changed since the draft started.
    pub conflict: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftDetail {
    pub path: PathBuf,
    pub base: String,
    pub text: String,
    /// The real file now; None when it can't be read.
    pub current: Option<String>,
    pub conflict: bool,
}

impl Session {
    pub fn editable_files(&self) -> Result<Vec<EditableFile>> {
        let workspace = self.workspace();
        let drafts = workspace.drafts();
        let default_settings = workspace.settings()?;
        let mut files: Vec<EditableFile> = Vec::new();
        for language in workspace.languages(&default_settings) {
            let settings = workspace.settings_for(Some(&language))?;
            let mut candidates = Vec::new();
            if let Layout::File(layout) = settings.layout() {
                if let Ok(file) = workspace.resolve(&layout).canonicalize() {
                    candidates.push((file, FileKind::Layout));
                }
            }
            // A language without its templates folder simply adds nothing.
            if let Ok(templates) = workspace.template_files(&settings) {
                candidates.extend(templates.into_iter().map(|file| (file, FileKind::Template)));
            }
            for (path, kind) in candidates {
                if files.iter().all(|known| known.path != path) {
                    files.push(EditableFile {
                        has_draft: drafts.exists(&path),
                        path,
                        kind,
                        language: language.clone(),
                    });
                }
            }
        }
        Ok(files)
    }

    /// The draft's text if there is one and `original` is false, else the real file's.
    pub fn read_editable(&self, path: &Path, original: bool) -> Result<(EditableFile, String)> {
        let file = self.editable(path)?;
        let draft = if original {
            None
        } else {
            self.workspace().drafts().get(&file.path)?
        };
        let text = match draft {
            Some(draft) => draft.text,
            None => read(&file.path)?,
        };
        Ok((file, text))
    }

    /// Saves `text` as the draft of `path`. A text equal to the real file removes the draft.
    pub fn write_draft(&self, path: &Path, text: &str) -> Result<DraftWrite> {
        let file = self.editable(path)?;
        let drafts = self.workspace().drafts();
        let current = read(&file.path)?;
        let matches_real_file = text == current;
        if matches_real_file {
            drafts.remove(&file.path)?;
        } else {
            let base = match drafts.get(&file.path)? {
                Some(draft) => draft.base,
                None => current,
            };
            drafts.save(&file.path, &base, text)?;
        }
        let lint = Renderer::lint(&self.workspace().settings()?.php, text)?;
        Ok(DraftWrite {
            path: file.path,
            matches_real_file,
            lint,
        })
    }

    /// Replaces `old_text`, which must occur exactly once, in the draft (or the real file).
    pub fn edit_draft(&self, path: &Path, old_text: &str, new_text: &str) -> Result<DraftWrite> {
        let (file, text) = self.read_editable(path, false)?;
        let occurrences = if old_text.is_empty() {
            0
        } else {
            text.matches(old_text).count()
        };
        if occurrences != 1 {
            return Err(Error::EditMismatch(format!(
                "old_text occurs {occurrences} times in {}; it must occur exactly once",
                file.path.display()
            )));
        }
        self.write_draft(&file.path, &text.replacen(old_text, new_text, 1))
    }

    pub fn draft_summaries(&self) -> Result<Vec<DraftSummary>> {
        let editable = self.editable_files()?;
        let drafts = self.workspace().drafts().list()?;
        Ok(drafts
            .into_iter()
            .map(|draft| DraftSummary {
                kind: editable
                    .iter()
                    .find(|file| file.path == draft.path)
                    .map(|file| file.kind),
                conflict: fs::read_to_string(&draft.path).ok().as_deref() != Some(draft.base.as_str()),
                path: draft.path,
            })
            .collect())
    }

    pub fn draft_detail(&self, path: &Path) -> Result<DraftDetail> {
        let draft = self
            .workspace()
            .drafts()
            .get(path)?
            .ok_or_else(|| Error::NoDraft(path.to_owned()))?;
        let current = fs::read_to_string(&draft.path).ok();
        Ok(DraftDetail {
            conflict: current.as_deref() != Some(draft.base.as_str()),
            current,
            path: draft.path,
            base: draft.base,
            text: draft.text,
        })
    }

    /// Real path → draft file, for the harness to include drafts instead of the real files.
    pub(crate) fn draft_overrides(&self) -> Result<Value> {
        let overrides: Map<String, Value> = self
            .workspace()
            .drafts()
            .list()?
            .into_iter()
            .map(|draft| {
                (
                    draft.path.to_string_lossy().into_owned(),
                    Value::String(draft.text_file.to_string_lossy().into_owned()),
                )
            })
            .collect();
        Ok(Value::Object(overrides))
    }

    /// The editable file at `path`; anything outside the templates and the layout is refused.
    pub(crate) fn editable(&self, path: &Path) -> Result<EditableFile> {
        let canonical = path
            .canonicalize()
            .map_err(|_| Error::NotEditable(path.to_owned()))?;
        self.editable_files()?
            .into_iter()
            .find(|file| file.path == canonical)
            .ok_or_else(|| Error::NotEditable(path.to_owned()))
    }
}

fn read(file: &Path) -> Result<String> {
    fs::read_to_string(file).map_err(Error::io(format!("reading {}", file.display())))
}
