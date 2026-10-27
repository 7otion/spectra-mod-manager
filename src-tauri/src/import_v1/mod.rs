use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{ConnectOptions, Row, SqliteConnection};

use crate::error::AppError;

pub mod find_v1_data;
pub mod move_v1_mod;
pub mod read_v1_data;

pub const V1_FOLDER_NAME: &str = "com.tw-mod-organizer";
pub const V1_DATABASE: &str = "twmodorganizer.db";
const SEPARATOR_PREFIX: &str = "separator_";

#[derive(Serialize)]
pub struct V1Data {
    profiles: Vec<V1Profile>,
    local_mods: Vec<V1LocalMod>,
    metas: Vec<V1Meta>,
    nexus_api_key: Option<String>,
}

#[derive(Serialize)]
pub struct V1Profile {
    name: String,
    entries: Vec<V1Entry>,
}

#[derive(Serialize)]
pub struct V1Entry {
    id: String,
    title: String,
    enabled: bool,
    separator: Option<V1Separator>,
}

#[derive(Serialize, Clone)]
pub struct V1Separator {
    background_color: Option<String>,
    text_color: Option<String>,
    collapsed: bool,
}

#[derive(Serialize)]
pub struct V1LocalMod {
    id: String,
    folder: PathBuf,
    title: String,
    categories: Vec<String>,
    entries: Vec<PathBuf>,
    size_bytes: u64,
}

#[derive(Serialize)]
pub struct V1Meta {
    id: String,
    title: Option<String>,
    categories: Vec<String>,
}

#[derive(Deserialize)]
struct OrderItem {
    mod_id: String,
    order: u32,
    #[serde(default)]
    title: String,
}

#[derive(Deserialize)]
struct ActivationItem {
    mod_id: String,
    is_active: bool,
}

#[derive(Deserialize)]
struct SeparatorItem {
    identifier: String,
    title: String,
    background_color: Option<String>,
    text_color: Option<String>,
    #[serde(default)]
    collapsed: bool,
}

#[derive(Deserialize)]
struct MetaItem {
    mod_id: String,
    title: Option<String>,
    categories: Option<String>,
}

#[derive(Deserialize)]
struct LocalMeta {
    title: Option<String>,
    mod_file: Option<String>,
    preview_url: Option<String>,
    categories: Option<String>,
}

pub struct V1Source {
    root: PathBuf,
}

impl V1Source {
    pub fn at(root: &Path) -> Result<Self, AppError> {
        if !root.join(V1_DATABASE).is_file() {
            return Err(AppError::Custom("no_v1_database".to_owned()));
        }
        Ok(Self {
            root: root.to_path_buf(),
        })
    }

    pub async fn read(&self, app_id: u32) -> Result<V1Data, AppError> {
        let mut connection = SqliteConnectOptions::new()
            .filename(self.root.join(V1_DATABASE))
            .read_only(true)
            .immutable(true)
            .connect()
            .await?;
        let (mods_folder, nexus_api_key) = self.settings(&mut connection).await?;
        let profiles = self.profiles(&mut connection, app_id).await?;
        let metas = self.metas(&mut connection, app_id).await?;
        let local_mods = self.local_mods(&mods_folder, app_id)?;
        Ok(V1Data {
            profiles,
            local_mods,
            metas,
            nexus_api_key,
        })
    }

    async fn settings(
        &self,
        connection: &mut SqliteConnection,
    ) -> Result<(PathBuf, Option<String>), AppError> {
        let row =
            sqlx::query("SELECT mod_installation_path, nexus_api_key FROM settings WHERE id = 1")
                .fetch_optional(&mut *connection)
                .await?;
        let Some(row) = row else {
            return Ok((self.root.join("mods"), None));
        };
        let mods_folder: String = row.try_get("mod_installation_path")?;
        let mods_folder = if mods_folder.is_empty() {
            self.root.join("mods")
        } else {
            PathBuf::from(mods_folder)
        };
        let nexus_api_key: Option<String> = row.try_get("nexus_api_key")?;
        Ok((
            mods_folder,
            nexus_api_key.filter(|key| !key.trim().is_empty()),
        ))
    }

    async fn profiles(
        &self,
        connection: &mut SqliteConnection,
        app_id: u32,
    ) -> Result<Vec<V1Profile>, AppError> {
        let rows = sqlx::query("SELECT id, name FROM profiles WHERE app_id = ? ORDER BY id")
            .bind(app_id)
            .fetch_all(&mut *connection)
            .await?;
        let mut profiles = Vec::new();
        for row in rows {
            let profile_id: i64 = row.try_get("id")?;
            let name: String = row.try_get("name")?;
            let order: Vec<OrderItem> = Self::blob(connection, "mod_orders", profile_id).await?;
            let activations: Vec<ActivationItem> =
                Self::blob(connection, "mod_activations", profile_id).await?;
            let separators: Vec<SeparatorItem> =
                Self::blob(connection, "mod_separators", profile_id).await?;
            profiles.push(V1Profile {
                name,
                entries: Self::entries(order, &activations, &separators),
            });
        }
        Ok(profiles)
    }

    fn entries(
        mut order: Vec<OrderItem>,
        activations: &[ActivationItem],
        separators: &[SeparatorItem],
    ) -> Vec<V1Entry> {
        order.sort_by_key(|item| item.order);
        let active: HashMap<&str, bool> = activations
            .iter()
            .map(|item| (item.mod_id.as_str(), item.is_active))
            .collect();
        let separators: HashMap<&str, &SeparatorItem> = separators
            .iter()
            .map(|item| (item.identifier.as_str(), item))
            .collect();
        order
            .into_iter()
            .map(|item| {
                let separator = item
                    .mod_id
                    .starts_with(SEPARATOR_PREFIX)
                    .then(|| separators.get(item.mod_id.as_str()).copied());
                match separator {
                    Some(found) => V1Entry {
                        title: found
                            .map(|separator| separator.title.clone())
                            .unwrap_or(item.title),
                        enabled: true,
                        separator: Some(V1Separator {
                            background_color: found.and_then(|s| s.background_color.clone()),
                            text_color: found.and_then(|s| s.text_color.clone()),
                            collapsed: found.is_some_and(|s| s.collapsed),
                        }),
                        id: item.mod_id,
                    },
                    None => V1Entry {
                        enabled: active.get(item.mod_id.as_str()).copied().unwrap_or(false),
                        title: item.title,
                        separator: None,
                        id: item.mod_id,
                    },
                }
            })
            .collect()
    }

    async fn metas(
        &self,
        connection: &mut SqliteConnection,
        app_id: u32,
    ) -> Result<Vec<V1Meta>, AppError> {
        let rows = sqlx::query("SELECT data FROM mod_metas WHERE app_id = ?")
            .bind(app_id)
            .fetch_all(&mut *connection)
            .await?;
        let mut metas = Vec::new();
        for row in rows {
            let data: Option<String> = row.try_get("data")?;
            let items: Vec<MetaItem> = Self::parse(data);
            for item in items {
                let title = item.title.filter(|title| !title.trim().is_empty());
                let categories = Self::categories(item.categories.as_deref());
                if title.is_none() && categories.is_empty() {
                    continue;
                }
                metas.push(V1Meta {
                    id: item.mod_id,
                    title,
                    categories,
                });
            }
        }
        Ok(metas)
    }

    fn local_mods(&self, mods_folder: &Path, app_id: u32) -> Result<Vec<V1LocalMod>, AppError> {
        let folder = mods_folder.join(app_id.to_string());
        if !folder.is_dir() {
            return Ok(Vec::new());
        }
        let mut mods = Vec::new();
        for entry in fs::read_dir(&folder)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(meta) = Self::local_meta(&path) else {
                continue;
            };
            let Some(pack) = meta
                .mod_file
                .as_deref()
                .map(|name| path.join(name))
                .filter(|pack| pack.is_file())
            else {
                continue;
            };
            let mut entries = vec![pack.clone()];
            if let Some(preview) = meta
                .preview_url
                .as_deref()
                .filter(|name| !name.is_empty() && !name.contains("://"))
                .map(|name| path.join(name))
                .filter(|preview| preview.is_file())
            {
                entries.push(preview);
            }
            let id = entry.file_name().to_string_lossy().into_owned();
            let title = meta
                .title
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| {
                    crate::paths::stem_of(&pack.file_name().unwrap_or_default().to_string_lossy())
                        .to_owned()
                });
            mods.push(V1LocalMod {
                size_bytes: fs::metadata(&pack)?.len(),
                id,
                folder: path,
                title,
                categories: Self::categories(meta.categories.as_deref()),
                entries,
            });
        }
        mods.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        Ok(mods)
    }

    fn local_meta(folder: &Path) -> Option<LocalMeta> {
        let text = fs::read_to_string(folder.join("meta.json")).ok()?;
        serde_json::from_str(&text).ok()
    }

    async fn blob<T: for<'de> Deserialize<'de>>(
        connection: &mut SqliteConnection,
        table: &str,
        profile_id: i64,
    ) -> Result<Vec<T>, AppError> {
        let row = sqlx::query(&format!("SELECT data FROM {table} WHERE profile_id = ?"))
            .bind(profile_id)
            .fetch_optional(&mut *connection)
            .await?;
        let data: Option<String> = match row {
            Some(row) => row.try_get("data")?,
            None => None,
        };
        Ok(Self::parse(data))
    }

    fn parse<T: for<'de> Deserialize<'de>>(data: Option<String>) -> Vec<T> {
        data.and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn categories(text: Option<&str>) -> Vec<String> {
        text.unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect()
    }
}
