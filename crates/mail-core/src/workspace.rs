//! The workspace folder: `settings.json` and one fixture per template under `fixtures/`.
//! The templates themselves stay where they are; the settings point at their folder.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::drafts::DraftStore;
use crate::error::{Error, Result};
use crate::fixture::parse_fixture;

const SETTINGS_FILE: &str = "settings.json";
/// Stands for the render language in `templatesDir`, `layout`, and `aliases`.
const LANGUAGE_PLACEHOLDER: &str = "{language}";
const FIXTURES_DIR: &str = "fixtures";
const DRAFTS_DIR: &str = "drafts";
const BACKUPS_DIR: &str = "backups";
const DEFAULT_SETTINGS: &str = include_str!("../defaults/settings.json");
/// Never hold mail views but can be large, so listing skips them.
const SKIPPED_DIRS: [&str; 2] = ["vendor", "node_modules"];

/// Relative paths in the settings are relative to the workspace folder.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub templates_dir: Option<PathBuf>,
    /// "builtin", "none", or the path of a layout file that echoes `$content`.
    pub layout: String,
    pub language: String,
    /// A Yii messages folder (`<language>/<category>.php`) for `Yii::t`.
    pub messages_dir: Option<PathBuf>,
    pub base_url: String,
    pub php: String,
    /// `ThemeStyle::get(group, key)` reads `theme[group][key]`.
    pub theme: Value,
    pub constants: Value,
    pub class_constants: Value,
    /// Return values of static calls on stubbed classes: `staticMethods[class][method]`.
    pub static_methods: Value,
    pub params: Value,
    /// Model records for every template; a fixture's `models` override them per class.
    pub models: Value,
    /// Folders of Yii path alias roots (`application`, `webroot`, …) for `Yii::getPathOfAlias`.
    pub aliases: Value,
    /// The bearer token that the MCP endpoint requires.
    pub mcp_token: Option<String>,
    /// The Chromium-based browser that JPG export runs headless; None looks for one on the PATH.
    pub browser: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            templates_dir: None,
            layout: "builtin".to_owned(),
            language: "de".to_owned(),
            messages_dir: None,
            base_url: String::new(),
            php: "php".to_owned(),
            theme: Value::Null,
            constants: Value::Null,
            class_constants: Value::Null,
            static_methods: Value::Null,
            params: Value::Null,
            models: Value::Null,
            aliases: Value::Null,
            mcp_token: None,
            browser: None,
        }
    }
}

pub enum Layout {
    Builtin,
    Bare,
    File(PathBuf),
}

impl Settings {
    /// These settings for one language: `{language}` in the path settings becomes `language`,
    /// so `messages/{language}/mail` follows the language switch.
    pub fn for_language(&self, language: &str) -> Settings {
        let substitute = |path: &Path| {
            PathBuf::from(path.to_string_lossy().replace(LANGUAGE_PLACEHOLDER, language))
        };
        Settings {
            templates_dir: self.templates_dir.as_deref().map(substitute),
            layout: self.layout.replace(LANGUAGE_PLACEHOLDER, language),
            language: language.to_owned(),
            aliases: substitute_language(&self.aliases, language),
            ..self.clone()
        }
    }

    pub fn layout(&self) -> Layout {
        match self.layout.as_str() {
            "builtin" | "" => Layout::Builtin,
            "none" => Layout::Bare,
            path => Layout::File(PathBuf::from(path)),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateEntry {
    /// Relative to the templates folder, with `/` separators.
    pub path: String,
    pub has_fixture: bool,
    pub has_draft: bool,
}

pub struct Workspace {
    dir: PathBuf,
}

impl Workspace {
    /// Opens the folder, creating it with default settings if needed.
    pub fn open(dir: &Path) -> Result<Workspace> {
        fs::create_dir_all(dir.join(FIXTURES_DIR))
            .map_err(Error::io(format!("creating workspace {}", dir.display())))?;
        let dir = dir
            .canonicalize()
            .map_err(Error::io(format!("opening workspace {}", dir.display())))?;
        let settings_file = dir.join(SETTINGS_FILE);
        if !settings_file.exists() {
            write(&settings_file, DEFAULT_SETTINGS)?;
        }
        Ok(Workspace { dir })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn resolve(&self, path: &Path) -> PathBuf {
        self.dir.join(path)
    }

    pub fn settings_text(&self) -> Result<String> {
        read(&self.dir.join(SETTINGS_FILE))
    }

    /// The settings for their own language.
    pub fn settings(&self) -> Result<Settings> {
        self.settings_for(None)
    }

    /// The settings for `language`, or for their own language without one.
    pub fn settings_for(&self, language: Option<&str>) -> Result<Settings> {
        let settings = parse_settings(&self.settings_text()?)?;
        let language = language.map_or_else(|| settings.language.clone(), str::to_owned);
        Ok(settings.for_language(&language))
    }

    pub fn save_settings_text(&self, text: &str) -> Result<()> {
        parse_settings(text)?;
        write(&self.dir.join(SETTINGS_FILE), text)
    }

    pub fn set_templates_dir(&self, templates_dir: &Path) -> Result<()> {
        self.set_setting(
            &["templatesDir".to_owned()],
            Value::String(templates_dir.to_string_lossy().into_owned()),
        )
    }

    /// Sets the value at `path`, creating the objects on the way. The rest of the
    /// file keeps its key order; its formatting becomes serde_json's.
    pub fn set_setting(&self, path: &[String], value: Value) -> Result<()> {
        let (key, parents) = path
            .split_last()
            .ok_or_else(|| Error::InvalidSettings("the settings path is empty".to_owned()))?;
        let mut settings: Value =
            serde_json::from_str(&self.settings_text()?).map_err(|source| Error::InvalidJson {
                what: "settings.json",
                source,
            })?;
        let mut object = settings.as_object_mut().ok_or_else(|| {
            Error::InvalidSettings("settings.json must contain a JSON object".to_owned())
        })?;
        for parent in parents {
            let child = object
                .entry(parent.clone())
                .or_insert_with(|| Value::Object(Map::new()));
            if child.is_null() {
                *child = Value::Object(Map::new());
            }
            object = child
                .as_object_mut()
                .ok_or_else(|| Error::InvalidSettings(format!("\"{parent}\" is not an object")))?;
        }
        object.insert(key.clone(), value);
        let text = serde_json::to_string_pretty(&settings).map_err(Error::Serialize)? + "\n";
        self.save_settings_text(&text)
    }

    pub fn templates_dir(&self, settings: &Settings) -> Result<PathBuf> {
        let configured = settings
            .templates_dir
            .as_deref()
            .ok_or(Error::NoTemplatesDir)?;
        let dir = self.resolve(configured);
        dir.canonicalize()
            .map_err(|_| Error::MissingTemplatesDir(dir))
    }

    pub fn template_file(&self, settings: &Settings, template: &str) -> Result<PathBuf> {
        let file = self
            .templates_dir(settings)?
            .join(checked_template_path(template)?);
        if file.is_file() {
            Ok(file)
        } else {
            Err(Error::MissingTemplate(file))
        }
    }

    pub fn list_templates(&self, settings: &Settings) -> Result<Vec<TemplateEntry>> {
        let root = self.templates_dir(settings)?;
        let drafts = self.drafts();
        let mut paths = Vec::new();
        collect_templates(&root, &root, &mut paths)?;
        paths.sort();
        Ok(paths
            .into_iter()
            .map(|path| TemplateEntry {
                has_fixture: self.fixture_file(&path).is_ok_and(|file| file.exists()),
                has_draft: drafts.exists(&root.join(&path)),
                path,
            })
            .collect())
    }

    /// The absolute paths of every template in the templates folder.
    pub fn template_files(&self, settings: &Settings) -> Result<Vec<PathBuf>> {
        let root = self.templates_dir(settings)?;
        let mut paths = Vec::new();
        collect_templates(&root, &root, &mut paths)?;
        Ok(paths.iter().map(|path| root.join(path)).collect())
    }

    pub fn drafts(&self) -> DraftStore {
        DraftStore::new(self.dir.join(DRAFTS_DIR), self.dir.join(BACKUPS_DIR))
    }

    /// The token from the settings, generated and saved on first use.
    pub fn ensure_mcp_token(&self) -> Result<String> {
        if let Some(token) = self.settings()?.mcp_token.filter(|token| !token.is_empty()) {
            return Ok(token);
        }
        let token = random_token();
        self.set_setting(&["mcpToken".to_owned()], Value::String(token.clone()))?;
        Ok(token)
    }

    pub fn read_fixture(&self, template: &str) -> Result<Option<String>> {
        let file = self.fixture_file(template)?;
        match fs::read_to_string(&file) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(Error::Io {
                context: format!("reading {}", file.display()),
                source,
            }),
        }
    }

    pub fn save_fixture(&self, template: &str, text: &str) -> Result<()> {
        parse_fixture(text)?;
        let file = self.fixture_file(template)?;
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent).map_err(Error::io(format!("creating {}", parent.display())))?;
        }
        write(&file, text)
    }

    /// The settings language plus every language folder in the messages folder.
    pub fn languages(&self, settings: &Settings) -> Vec<String> {
        let mut languages = vec![settings.language.clone()];
        if let Some(messages_dir) = &settings.messages_dir {
            if let Ok(entries) = fs::read_dir(self.resolve(messages_dir)) {
                languages.extend(
                    entries
                        .flatten()
                        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                        .filter_map(|entry| entry.file_name().to_str().map(str::to_owned)),
                );
            }
        }
        languages.sort();
        languages.dedup();
        languages
    }

    /// Changes whenever a file that affects the preview changes: the settings, the
    /// layout, the template's fixture, or any template (partials included).
    pub fn fingerprint(&self, settings: &Settings, template: Option<&str>) -> Result<String> {
        let mut files = vec![self.dir.join(SETTINGS_FILE)];
        if let Some(template) = template {
            files.push(self.fixture_file(template)?);
        }
        if let Layout::File(layout) = settings.layout() {
            files.push(self.resolve(&layout));
        }
        if let Ok(templates) = self.template_files(settings) {
            files.extend(templates);
        }
        // Drafts that Claude Code writes through the MCP server show up in the preview.
        if let Ok(entries) = fs::read_dir(self.drafts().dir()) {
            let mut draft_files: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
            // read_dir has no fixed order, and the fingerprint must not change without a change.
            draft_files.sort();
            files.extend(draft_files);
        }
        let mut hasher = DefaultHasher::new();
        for file in &files {
            file.hash(&mut hasher);
            if let Ok(metadata) = fs::metadata(file) {
                metadata.len().hash(&mut hasher);
                metadata
                    .modified()
                    .ok()
                    .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
                    .hash(&mut hasher);
            }
        }
        Ok(format!("{:016x}", hasher.finish()))
    }

    fn fixture_file(&self, template: &str) -> Result<PathBuf> {
        let relative = checked_template_path(template)?;
        Ok(self
            .dir
            .join(FIXTURES_DIR)
            .join(relative.with_extension("json")))
    }
}

/// 128 bits from the OS-seeded keys of std's `RandomState`; enough for a token that only
/// keeps other local processes and web pages away from a localhost endpoint.
fn random_token() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::BuildHasher;
    (0..2)
        .map(|part: u64| {
            let mut hasher = RandomState::new().build_hasher();
            hasher.write_u64(part);
            format!("{:016x}", hasher.finish())
        })
        .collect()
}

fn substitute_language(value: &Value, language: &str) -> Value {
    match value {
        Value::String(text) => Value::String(text.replace(LANGUAGE_PLACEHOLDER, language)),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| substitute_language(item, language))
                .collect(),
        ),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, item)| (key.clone(), substitute_language(item, language)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn parse_settings(text: &str) -> Result<Settings> {
    serde_json::from_str(text).map_err(|source| Error::InvalidJson {
        what: "settings.json",
        source,
    })
}

/// Template paths come from the UI; only plain relative `.php` paths may reach the file system.
fn checked_template_path(template: &str) -> Result<PathBuf> {
    let path = Path::new(template);
    let is_plain_relative = path
        .components()
        .all(|component| matches!(component, Component::Normal(_)));
    if is_plain_relative && path.extension().is_some_and(|extension| extension == "php") {
        Ok(path.to_path_buf())
    } else {
        Err(Error::InvalidTemplatePath(template.to_owned()))
    }
}

fn collect_templates(root: &Path, dir: &Path, found: &mut Vec<String>) -> Result<()> {
    let entries = fs::read_dir(dir).map_err(Error::io(format!("listing {}", dir.display())))?;
    for entry in entries {
        let entry = entry.map_err(Error::io(format!("listing {}", dir.display())))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        // file_type does not follow symlinks, so a linked folder cannot make this loop.
        let kind = entry
            .file_type()
            .map_err(Error::io(format!("reading {}", entry.path().display())))?;
        let path = entry.path();
        if kind.is_dir() && !SKIPPED_DIRS.contains(&&*name) {
            collect_templates(root, &path, found)?;
        } else if kind.is_file() && name.ends_with(".php") {
            let relative = path.strip_prefix(root).unwrap_or(path.as_path());
            let parts: Vec<_> = relative
                .components()
                .map(|component| component.as_os_str().to_string_lossy())
                .collect();
            found.push(parts.join("/"));
        }
    }
    Ok(())
}

fn read(file: &Path) -> Result<String> {
    fs::read_to_string(file).map_err(Error::io(format!("reading {}", file.display())))
}

fn write(file: &Path, text: &str) -> Result<()> {
    fs::write(file, text).map_err(Error::io(format!("writing {}", file.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_paths_must_stay_inside_the_folder() {
        assert!(checked_template_path("mail/report.php").is_ok());
        assert!(checked_template_path("../secrets.php").is_err());
        assert!(checked_template_path("/etc/report.php").is_err());
        assert!(checked_template_path("mail/report.json").is_err());
        assert!(checked_template_path("").is_err());
    }

    #[test]
    fn set_setting_creates_the_objects_on_the_path() {
        let dir = std::env::temp_dir().join(format!("mail-viewer-test-{}", std::process::id()));
        let workspace = Workspace::open(&dir).unwrap();
        workspace
            .save_settings_text(r#"{"php": "php8", "theme": null}"#)
            .unwrap();
        let path = ["theme", "email", "linkColor"].map(str::to_owned);
        workspace
            .set_setting(&path, Value::String("linkColor".to_owned()))
            .unwrap();
        let settings: Value = serde_json::from_str(&workspace.settings_text().unwrap()).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            settings,
            serde_json::json!({ "php": "php8", "theme": { "email": { "linkColor": "linkColor" } } })
        );
    }

    #[test]
    fn language_placeholder_follows_the_language() {
        let settings = parse_settings(
            r#"{"templatesDir": "messages/{language}/mail", "layout": "messages/{language}/layout.php", "language": "pt", "aliases": {"application": ["a/{language}", "b"]}}"#,
        )
        .unwrap();
        let english = settings.for_language("en");
        assert_eq!(english.templates_dir, Some(PathBuf::from("messages/en/mail")));
        assert_eq!(english.layout, "messages/en/layout.php");
        assert_eq!(english.language, "en");
        assert_eq!(english.aliases, serde_json::json!({ "application": ["a/en", "b"] }));
    }

    #[test]
    fn missing_settings_fields_take_defaults() {
        let settings = parse_settings(r#"{"templatesDir": "views"}"#).unwrap();
        assert_eq!(settings.php, "php");
        assert!(matches!(settings.layout(), Layout::Builtin));
    }
}
