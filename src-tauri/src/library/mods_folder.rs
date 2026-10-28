use std::path::{Path, PathBuf};

use tauri::AppHandle;

use crate::error::AppError;
use crate::games::GameSupport;
use crate::settings::{self, FolderColumn};

const INVALID_NAME_CHARS: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
const FALLBACK_NAME: &str = "mod";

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
