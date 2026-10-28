use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use crate::error::AppError;

pub mod export_language_template;
pub mod install_language_pack;
pub mod list_language_packs;
pub mod read_language_file;

const MAX_ID_LENGTH: usize = 32;
const LANGUAGE_EXTENSION: &str = "toml";

struct LanguageId(String);

struct LanguagePack {
    id: LanguageId,
    table: serde_json::Value,
}

impl LanguagePack {
    fn read(path: &Path) -> Result<Self, AppError> {
        let table: toml::Table = toml::from_str(&fs::read_to_string(path)?)?;
        let id = table
            .get("language")
            .and_then(|language| language.get("id"))
            .and_then(|id| id.as_str())
            .and_then(|id| LanguageId::try_from(id.to_owned()).ok())
            .ok_or_else(|| AppError::Custom("The file has no valid language.id.".to_owned()))?;
        Ok(Self {
            id,
            table: serde_json::to_value(table)?,
        })
    }

    fn file_name(&self) -> String {
        format!("{}.{LANGUAGE_EXTENSION}", self.id)
    }
}

impl TryFrom<String> for LanguageId {
    type Error = AppError;

    fn try_from(id: String) -> Result<Self, AppError> {
        let is_valid = !id.is_empty()
            && id.len() <= MAX_ID_LENGTH
            && id
                .chars()
                .all(|letter| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_');
        if !is_valid {
            return Err(AppError::Custom(format!("{id} isn't a valid language id.")));
        }
        Ok(Self(id))
    }
}

impl fmt::Display for LanguageId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

fn languages_folder(app: &AppHandle) -> Result<PathBuf, AppError> {
    let folder = app.path().app_data_dir()?.join("languages");
    fs::create_dir_all(&folder)?;
    Ok(folder)
}
