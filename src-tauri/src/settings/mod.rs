use std::collections::HashMap;
use std::path::PathBuf;

use serde::Deserialize;
use sqlx::{Row, SqliteConnection};
use tauri::{AppHandle, Manager};
use tauri_plugin_7otion_sqlite::SqliteExt;

use crate::error::AppError;

pub mod move_folder;
pub mod system_date_pattern;

const EDITOR_PATHS_COLUMN: &str = "editor_paths";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderColumn {
    ModsDir,
    DownloadsDir,
}

impl FolderColumn {
    fn name(self) -> &'static str {
        match self {
            Self::ModsDir => "mods_dir",
            Self::DownloadsDir => "downloads_dir",
        }
    }

    fn other(self) -> Self {
        match self {
            Self::ModsDir => Self::DownloadsDir,
            Self::DownloadsDir => Self::ModsDir,
        }
    }
}

pub async fn ensure_folders(app: &AppHandle) -> Result<(), AppError> {
    let defaults = app.path().app_data_dir()?;
    let folders = with_database(app, async |connection: &mut SqliteConnection| {
        let row = sqlx::query("SELECT mods_dir, downloads_dir FROM settings WHERE id = 1")
            .fetch_optional(&mut *connection)
            .await?;
        if let Some(row) = row {
            return Ok([row.try_get("mods_dir")?, row.try_get("downloads_dir")?]);
        }
        let folders = [defaults.join("mods"), defaults.join("downloads")]
            .map(|folder| folder.to_string_lossy().into_owned());
        sqlx::query("INSERT INTO settings (id, mods_dir, downloads_dir) VALUES (1, ?, ?)")
            .bind(&folders[0])
            .bind(&folders[1])
            .execute(&mut *connection)
            .await?;
        Ok(folders)
    })
    .await?;

    for folder in folders {
        std::fs::create_dir_all(folder)?;
    }
    Ok(())
}

pub async fn read_folder(app: &AppHandle, column: FolderColumn) -> Result<PathBuf, AppError> {
    read_column(app, column.name())
        .await?
        .map(PathBuf::from)
        .ok_or_else(|| AppError::Custom(format!("The settings hold no {}.", column.name())))
}

pub async fn editor_path(app: &AppHandle, editor_id: &str) -> Result<Option<PathBuf>, AppError> {
    let Some(paths) = read_column(app, EDITOR_PATHS_COLUMN).await? else {
        return Ok(None);
    };
    let paths: HashMap<String, PathBuf> = serde_json::from_str(&paths)?;
    Ok(paths.get(editor_id).cloned())
}

async fn read_column(app: &AppHandle, column: &str) -> Result<Option<String>, AppError> {
    with_database(app, async |connection: &mut SqliteConnection| {
        let sql = format!("SELECT {column} FROM settings WHERE id = 1");
        let row = sqlx::query(&sql).fetch_one(&mut *connection).await?;
        Ok(row.try_get(0)?)
    })
    .await
}

async fn with_database<T>(
    app: &AppHandle,
    work: impl AsyncFnOnce(&mut SqliteConnection) -> Result<T, AppError>,
) -> Result<T, AppError> {
    let database = app
        .sqlite()
        .load(crate::DATABASE, Some("app"), None)
        .await?;
    let result = async {
        let mut connection = database.lock().await?;
        work(&mut connection).await
    }
    .await;
    if let Err(error) = app.sqlite().release(database.id()).await {
        tracing::error!(%error, "could not release the database");
    }
    result
}
