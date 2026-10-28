use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::error::AppError;
use crate::games;

pub mod check_schema_update;
pub mod install_schema;
pub mod remove_schema;
pub mod schema_status;

const FOLDER: &str = "schemas";
const STAGING_SUFFIX: &str = ".download";
const SIDECAR_SUFFIX: &str = ".json";

#[derive(Clone, Serialize, Deserialize)]
pub struct InstalledSchema {
    pub etag: Option<String>,
    pub downloaded_at: u64,
    pub size_bytes: u64,
}

pub struct SchemaFiles {
    folder: PathBuf,
    name: String,
    url: String,
}

impl SchemaFiles {
    pub fn for_game(app: &AppHandle, app_id: u32) -> Result<Option<Self>, AppError> {
        let Some(source) = games::find(app_id)?.schema_source() else {
            return Ok(None);
        };
        Ok(Some(Self {
            folder: app.path().app_data_dir()?.join(FOLDER),
            name: source.file,
            url: source.url,
        }))
    }

    pub fn required(app: &AppHandle, app_id: u32) -> Result<Self, AppError> {
        Self::for_game(app, app_id)?
            .ok_or_else(|| AppError::Custom("This game has no table schema.".to_owned()))
    }

    pub fn installed_path(app: &AppHandle, app_id: u32) -> Result<Option<PathBuf>, AppError> {
        Ok(Self::for_game(app, app_id)?
            .filter(|files| files.installed().is_some())
            .map(|files| files.path()))
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn path(&self) -> PathBuf {
        self.folder.join(&self.name)
    }

    pub fn staging(&self) -> PathBuf {
        self.folder.join(format!("{}{STAGING_SUFFIX}", self.name))
    }

    pub fn sidecar(&self) -> PathBuf {
        self.folder.join(format!("{}{SIDECAR_SUFFIX}", self.name))
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn installed(&self) -> Option<InstalledSchema> {
        if !self.path().is_file() {
            return None;
        }
        let text = std::fs::read_to_string(self.sidecar()).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn record(&self, installed: &InstalledSchema) -> Result<(), AppError> {
        std::fs::write(self.sidecar(), serde_json::to_vec_pretty(installed)?)?;
        Ok(())
    }
}

pub fn client() -> Result<reqwest::Client, AppError> {
    Ok(reqwest::Client::builder()
        .user_agent("spectra-mod-manager")
        .build()?)
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default()
}
