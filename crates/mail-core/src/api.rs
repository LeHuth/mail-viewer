//! The one command surface of the app. The Tauri shell and the dev server both
//! forward `(command, JSON args)` here, so the UI talks to the same code either way.

use std::fs;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::fixture::{fixture_skeleton, parse_fixture};
use crate::render::{RenderOutput, RenderRequest, Renderer};
use crate::snapshot::ExportArgs;
use crate::workspace::{Layout, TemplateEntry, Workspace};

pub struct Session {
    workspace: Workspace,
    renderer: Renderer,
    /// Where the host serves the MCP endpoint, for the UI to show; None without one.
    mcp_url: Option<String>,
}

#[derive(Deserialize)]
struct TemplateArgs {
    template: String,
}

#[derive(Deserialize)]
struct PathArgs {
    path: PathBuf,
}

#[derive(Deserialize)]
struct SettingArgs {
    path: Vec<String>,
    value: Value,
}

#[derive(Deserialize)]
struct TextArgs {
    text: String,
}

#[derive(Deserialize)]
struct SaveFixtureArgs {
    template: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RenderArgs {
    pub(crate) template: String,
    /// Overrides the fixture and settings language.
    pub(crate) language: Option<String>,
    /// Unsaved fixture text from the editor; without it the saved fixture is used.
    pub(crate) fixture: Option<String>,
    /// Render drafts instead of the real files they edit; true when absent.
    pub(crate) use_drafts: Option<bool>,
}

#[derive(Deserialize)]
struct DraftArgs {
    path: PathBuf,
}

#[derive(Deserialize)]
struct ApplyDraftArgs {
    path: PathBuf,
    #[serde(default)]
    force: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct FingerprintArgs {
    template: Option<String>,
    /// The language picked in the UI, which decides the folders behind `{language}`.
    language: Option<String>,
}

/// Problems are fields rather than errors, so the UI can show what works and what doesn't.
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Status {
    workspace_dir: PathBuf,
    settings_error: Option<String>,
    templates_dir: Option<PathBuf>,
    templates_dir_error: Option<String>,
    language: String,
    languages: Vec<String>,
    php_version: Option<String>,
    php_error: Option<String>,
    mcp_url: Option<String>,
    mcp_token: Option<String>,
}

#[derive(Serialize)]
struct FixtureText {
    text: String,
    /// False when the text is a skeleton built from the template's annotations.
    saved: bool,
}

impl Session {
    pub fn open(workspace: Workspace) -> Result<Session> {
        Ok(Session {
            workspace,
            renderer: Renderer::new()?,
            mcp_url: None,
        })
    }

    /// Records where the host serves the MCP endpoint and makes sure a token exists for it.
    pub fn with_mcp_url(mut self, url: String) -> Result<Session> {
        self.workspace.ensure_mcp_token()?;
        self.mcp_url = Some(url);
        Ok(self)
    }

    pub fn workspace(&self) -> &Workspace {
        &self.workspace
    }

    pub fn mcp_token(&self) -> Result<String> {
        self.workspace.ensure_mcp_token()
    }

    pub fn handle(&self, command: &str, args: Value) -> Result<Value> {
        match command {
            "status" => to_json(self.status()),
            "listTemplates" => to_json(self.list_templates()?),
            "setTemplatesDir" => {
                let args: PathArgs = parse(command, args)?;
                if !args.path.is_dir() {
                    return Err(Error::MissingTemplatesDir(args.path));
                }
                self.workspace.set_templates_dir(&args.path)?;
                Ok(Value::Null)
            }
            "getFixture" => {
                let args: TemplateArgs = parse(command, args)?;
                to_json(self.fixture_text(&args.template)?)
            }
            "saveFixture" => {
                let args: SaveFixtureArgs = parse(command, args)?;
                self.workspace.save_fixture(&args.template, &args.text)?;
                Ok(Value::Null)
            }
            "render" => {
                let args: RenderArgs = parse(command, args)?;
                to_json(self.render(args)?)
            }
            "exportJpg" => {
                let args: ExportArgs = parse(command, args)?;
                to_json(self.export_jpg(args)?)
            }
            "getSettings" => Ok(json!({ "text": self.workspace.settings_text()? })),
            "saveSettings" => {
                let args: TextArgs = parse(command, args)?;
                self.workspace.save_settings_text(&args.text)?;
                Ok(Value::Null)
            }
            "setSetting" => {
                let args: SettingArgs = parse(command, args)?;
                self.workspace.set_setting(&args.path, args.value)?;
                Ok(Value::Null)
            }
            "listDrafts" => to_json(self.draft_summaries()?),
            "getDraft" => {
                let args: DraftArgs = parse(command, args)?;
                to_json(self.draft_detail(&args.path)?)
            }
            "applyDraft" => {
                let args: ApplyDraftArgs = parse(command, args)?;
                let backup = self.workspace.drafts().apply(&args.path, args.force)?;
                Ok(json!({ "backup": backup }))
            }
            "discardDraft" => {
                let args: DraftArgs = parse(command, args)?;
                self.workspace.drafts().remove(&args.path)?;
                Ok(Value::Null)
            }
            "fingerprint" => {
                let args: FingerprintArgs = parse(command, args)?;
                let settings = self.workspace.settings_for(args.language.as_deref())?;
                to_json(
                    self.workspace
                        .fingerprint(&settings, args.template.as_deref())?,
                )
            }
            unknown => Err(Error::UnknownCommand(unknown.to_owned())),
        }
    }

    fn status(&self) -> Status {
        let mut status = Status {
            workspace_dir: self.workspace.dir().to_owned(),
            mcp_url: self.mcp_url.clone(),
            ..Status::default()
        };
        let settings = match self.workspace.settings() {
            Ok(settings) => settings,
            Err(error) => {
                status.settings_error = Some(error.to_string());
                return status;
            }
        };
        match self.workspace.templates_dir(&settings) {
            Ok(dir) => status.templates_dir = Some(dir),
            Err(Error::NoTemplatesDir) => {}
            Err(error) => status.templates_dir_error = Some(error.to_string()),
        }
        match Renderer::php_version(&settings.php) {
            Ok(version) => status.php_version = Some(version),
            Err(error) => status.php_error = Some(error.to_string()),
        }
        if self.mcp_url.is_some() {
            status.mcp_token = settings.mcp_token.clone();
        }
        status.languages = self.workspace.languages(&settings);
        status.language = settings.language;
        status
    }

    fn list_templates(&self) -> Result<Vec<TemplateEntry>> {
        let settings = self.workspace.settings()?;
        if settings.templates_dir.is_none() {
            return Ok(Vec::new());
        }
        self.workspace.list_templates(&settings)
    }

    fn fixture_text(&self, template: &str) -> Result<FixtureText> {
        if let Some(text) = self.workspace.read_fixture(template)? {
            return Ok(FixtureText { text, saved: true });
        }
        let settings = self.workspace.settings()?;
        let file = self.workspace.template_file(&settings, template)?;
        let source =
            fs::read_to_string(&file).map_err(Error::io(format!("reading {}", file.display())))?;
        Ok(FixtureText {
            text: fixture_skeleton(&source),
            saved: false,
        })
    }

    pub(crate) fn render(&self, args: RenderArgs) -> Result<RenderOutput> {
        let fixture_text = match args.fixture {
            Some(text) => text,
            None => self.fixture_text(&args.template)?.text,
        };
        let fixture = parse_fixture(&fixture_text)?;
        let language = args.language.as_deref().or(fixture.language.as_deref());
        let settings = self.workspace.settings_for(language)?;
        let templates_dir = self.workspace.templates_dir(&settings)?;
        let template = self.workspace.template_file(&settings, &args.template)?;
        let layout = match settings.layout() {
            Layout::Builtin => Some(self.renderer.builtin_layout()),
            Layout::Bare => None,
            Layout::File(path) => {
                let file = self.workspace.resolve(&path);
                if !file.is_file() {
                    return Err(Error::MissingLayout(file));
                }
                Some(file)
            }
        };
        let request = RenderRequest {
            template,
            templates_dir,
            layout,
            language: settings.language.clone(),
            messages_dir: settings
                .messages_dir
                .as_deref()
                .map(|dir| self.workspace.resolve(dir)),
            base_url: settings.base_url.clone(),
            theme: settings.theme.clone(),
            constants: settings.constants.clone(),
            class_constants: settings.class_constants.clone(),
            static_methods: settings.static_methods.clone(),
            params: settings.params.clone(),
            models: merge_objects(settings.models.clone(), fixture.models),
            variables: fixture.variables,
            aliases: self.resolved_aliases(&settings.aliases),
            overrides: if args.use_drafts.unwrap_or(true) {
                self.draft_overrides()?
            } else {
                Value::Object(Default::default())
            },
        };
        self.renderer.render(&settings.php, &request)
    }

    /// Alias folders may be relative to the workspace, like every path in the settings.
    /// Each alias is one folder or a list of folders.
    fn resolved_aliases(&self, aliases: &Value) -> Value {
        let Value::Object(aliases) = aliases else {
            return aliases.clone();
        };
        let resolved = aliases
            .iter()
            .map(|(root, folders)| (root.clone(), self.resolved_folders(folders)));
        Value::Object(resolved.collect())
    }

    fn resolved_folders(&self, folders: &Value) -> Value {
        match folders {
            Value::String(path) => Value::String(
                self.workspace
                    .resolve(Path::new(path))
                    .to_string_lossy()
                    .into_owned(),
            ),
            Value::Array(list) => {
                Value::Array(list.iter().map(|folder| self.resolved_folders(folder)).collect())
            }
            other => other.clone(),
        }
    }
}

/// The overlay's keys replace the base's.
fn merge_objects(base: Value, overlay: Value) -> Value {
    match (base, overlay) {
        (Value::Object(mut base), Value::Object(overlay)) => {
            base.extend(overlay);
            Value::Object(base)
        }
        (base, Value::Null) => base,
        (_, overlay) => overlay,
    }
}

fn parse<T: DeserializeOwned>(command: &str, args: Value) -> Result<T> {
    let args = if args.is_null() {
        Value::Object(Default::default())
    } else {
        args
    };
    serde_json::from_value(args).map_err(|source| Error::InvalidArguments {
        command: command.to_owned(),
        source,
    })
}

fn to_json<T: Serialize>(value: T) -> Result<Value> {
    serde_json::to_value(value).map_err(Error::Serialize)
}
