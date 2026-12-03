//! Drafts: edited copies of template and layout files, kept in the workspace until
//! the user applies them to the real file or discards them.
//!
//! Each draft is two files named after the real path: `<name>.php` with the text,
//! which the harness includes instead of the real file, and `<name>.json` with the
//! real path and the text the real file had when the draft started.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

#[derive(Debug, Serialize, Deserialize)]
struct DraftMeta {
    path: PathBuf,
    base: String,
}

#[derive(Debug, Clone)]
pub struct Draft {
    /// The real file.
    pub path: PathBuf,
    /// The real file's text when the draft started; applying checks it is unchanged.
    pub base: String,
    pub text: String,
    /// The draft's own `.php` file, which renders include instead of the real one.
    pub text_file: PathBuf,
}

pub struct DraftStore {
    dir: PathBuf,
    backups_dir: PathBuf,
}

impl DraftStore {
    pub fn new(dir: PathBuf, backups_dir: PathBuf) -> DraftStore {
        DraftStore { dir, backups_dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn exists(&self, path: &Path) -> bool {
        self.meta_file(path).exists()
    }

    pub fn get(&self, path: &Path) -> Result<Option<Draft>> {
        let meta_file = self.meta_file(path);
        if !meta_file.exists() {
            return Ok(None);
        }
        self.read(&meta_file).map(Some)
    }

    pub fn list(&self) -> Result<Vec<Draft>> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(source) => {
                return Err(Error::Io {
                    context: format!("listing {}", self.dir.display()),
                    source,
                });
            }
        };
        let mut drafts = Vec::new();
        for entry in entries {
            let entry = entry.map_err(Error::io(format!("listing {}", self.dir.display())))?;
            let file = entry.path();
            if file.extension().is_some_and(|extension| extension == "json") {
                drafts.push(self.read(&file)?);
            }
        }
        drafts.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(drafts)
    }

    /// Stores `text` as the draft of `path`; `base` is the real file's text when the draft started.
    pub fn save(&self, path: &Path, base: &str, text: &str) -> Result<Draft> {
        fs::create_dir_all(&self.dir)
            .map_err(Error::io(format!("creating {}", self.dir.display())))?;
        let text_file = self.text_file(path);
        write(&text_file, text)?;
        let meta = DraftMeta {
            path: path.to_owned(),
            base: base.to_owned(),
        };
        let meta_text = serde_json::to_string_pretty(&meta).map_err(Error::Serialize)?;
        write(&self.meta_file(path), &meta_text)?;
        Ok(Draft {
            path: path.to_owned(),
            base: base.to_owned(),
            text: text.to_owned(),
            text_file,
        })
    }

    pub fn remove(&self, path: &Path) -> Result<()> {
        for file in [self.meta_file(path), self.text_file(path)] {
            match fs::remove_file(&file) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(source) => {
                    return Err(Error::Io {
                        context: format!("removing {}", file.display()),
                        source,
                    });
                }
            }
        }
        Ok(())
    }

    /// Writes the draft to the real file, after a backup of the real file, and removes the draft.
    /// Refuses when the real file changed since the draft started, unless `force`.
    pub fn apply(&self, path: &Path, force: bool) -> Result<PathBuf> {
        let draft = self
            .get(path)?
            .ok_or_else(|| Error::NoDraft(path.to_owned()))?;
        let current = read(path)?;
        if current != draft.base && !force {
            return Err(Error::DraftConflict(path.to_owned()));
        }
        fs::create_dir_all(&self.backups_dir)
            .map_err(Error::io(format!("creating {}", self.backups_dir.display())))?;
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        let backup = self
            .backups_dir
            .join(format!("{}-{seconds}.php", file_stem(path)));
        write(&backup, &current)?;
        write(path, &draft.text)?;
        self.remove(path)?;
        Ok(backup)
    }

    fn read(&self, meta_file: &Path) -> Result<Draft> {
        let meta: DraftMeta =
            serde_json::from_str(&read(meta_file)?).map_err(|source| Error::InvalidJson {
                what: "a draft",
                source,
            })?;
        let text_file = self.text_file(&meta.path);
        Ok(Draft {
            text: read(&text_file)?,
            path: meta.path,
            base: meta.base,
            text_file,
        })
    }

    fn meta_file(&self, path: &Path) -> PathBuf {
        self.dir.join(format!("{}.json", file_stem(path)))
    }

    fn text_file(&self, path: &Path) -> PathBuf {
        self.dir.join(format!("{}.php", file_stem(path)))
    }
}

/// The real path as one reversible file name: `%` → `%25`, `/` → `%2F`.
fn file_stem(path: &Path) -> String {
    path.to_string_lossy()
        .replace('%', "%25")
        .replace('/', "%2F")
        .replace('\\', "%5C")
        .replace(':', "%3A")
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

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mail-viewer-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn apply_writes_the_draft_and_keeps_a_backup() {
        let dir = temp_dir("drafts-apply");
        let real = dir.join("mail/report.php");
        fs::create_dir_all(real.parent().unwrap()).unwrap();
        fs::write(&real, "old").unwrap();
        let store = DraftStore::new(dir.join("drafts"), dir.join("backups"));
        store.save(&real, "old", "new").unwrap();
        assert_eq!(store.list().unwrap().len(), 1);

        let backup = store.apply(&real, false).unwrap();
        let real_text = fs::read_to_string(&real).unwrap();
        let backup_text = fs::read_to_string(&backup).unwrap();
        let remaining = store.list().unwrap().len();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(real_text, "new");
        assert_eq!(backup_text, "old");
        assert_eq!(remaining, 0);
    }

    #[test]
    fn apply_refuses_when_the_real_file_changed() {
        let dir = temp_dir("drafts-conflict");
        let real = dir.join("report.php");
        fs::write(&real, "changed meanwhile").unwrap();
        let store = DraftStore::new(dir.join("drafts"), dir.join("backups"));
        store.save(&real, "old", "new").unwrap();
        let refused = store.apply(&real, false);
        let forced = store.apply(&real, true).map(|_| fs::read_to_string(&real).unwrap());
        fs::remove_dir_all(&dir).unwrap();
        assert!(matches!(refused, Err(Error::DraftConflict(_))));
        assert_eq!(forced.unwrap(), "new");
    }
}
