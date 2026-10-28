use std::fs;
use std::path::{Path, PathBuf};

use tauri::AppHandle;

use crate::error::AppError;
use crate::games::{self, GameSupport};
use crate::paths::file_name_string;
use crate::settings::{self, FolderColumn};
use crate::time::millis_now;

const INVALID_NAME_CHARS: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
const FALLBACK_NAME: &str = "mod";
const STAGING_PREFIX: &str = ".installing-";

pub struct ModsFolder {
    path: PathBuf,
}

impl ModsFolder {
    pub async fn of(app: &AppHandle, game: &dyn GameSupport) -> Result<Self, AppError> {
        let mods_dir = settings::read_folder(app, FolderColumn::ModsDir).await?;
        Ok(Self {
            path: mods_dir.join(game.mods_folder_name()),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn resolve(&self, stored: &Path) -> PathBuf {
        if stored.is_absolute() {
            stored.to_path_buf()
        } else {
            self.path.join(stored)
        }
    }

    pub fn stored(&self, folder: &Path) -> PathBuf {
        match (folder.parent(), folder.file_name()) {
            (Some(parent), Some(name)) if parent == self.path => PathBuf::from(name),
            _ => folder.to_path_buf(),
        }
    }

    pub fn new_mod_folder(&self, name: &str) -> PathBuf {
        let name = Self::sanitise(name);
        let first = self.path.join(&name);
        if !first.exists() {
            return first;
        }
        let mut counter = 2;
        loop {
            let candidate = self.path.join(format!("{name} ({counter})"));
            if !candidate.exists() {
                return candidate;
            }
            counter += 1;
        }
    }

    pub fn holds(&self, folder: &Path) -> Result<bool, AppError> {
        let path = self.path.canonicalize()?;
        Ok(folder.canonicalize()?.parent() == Some(path.as_path()))
    }

    pub fn new_staging_folder(&self, index: usize) -> PathBuf {
        self.path
            .join(format!("{STAGING_PREFIX}{}-{index}", millis_now()))
    }

    pub async fn trash_leftover_staging(app: &AppHandle) {
        for game in games::GAMES {
            let leftovers = match ModsFolder::of(app, game).await {
                Ok(folder) => folder.leftover_staging(),
                Err(error) => Err(error),
            };
            let trashed = leftovers.and_then(|leftovers| {
                if !leftovers.is_empty() {
                    tracing::info!(count = leftovers.len(), "trashing leftover install staging");
                    trash::delete_all(&leftovers)?;
                }
                Ok(())
            });
            if let Err(error) = trashed {
                tracing::warn!("couldn't clean up install staging: {error}");
            }
        }
    }

    fn leftover_staging(&self) -> Result<Vec<PathBuf>, AppError> {
        let Ok(entries) = fs::read_dir(&self.path) else {
            return Ok(Vec::new());
        };
        let mut leftovers = Vec::new();
        for entry in entries {
            let path = entry?.path();
            if path.is_dir() && file_name_string(&path).starts_with(STAGING_PREFIX) {
                leftovers.push(path);
            }
        }
        Ok(leftovers)
    }

    fn sanitise(name: &str) -> String {
        let cleaned: String = name
            .chars()
            .map(|character| {
                if INVALID_NAME_CHARS.contains(&character) || character.is_control() {
                    '_'
                } else {
                    character
                }
            })
            .collect();
        let trimmed = cleaned.trim().trim_matches('.').trim();
        if trimmed.is_empty() {
            FALLBACK_NAME.to_owned()
        } else {
            trimmed.to_owned()
        }
    }
}
