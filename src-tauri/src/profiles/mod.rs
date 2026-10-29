use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::AppError;

pub mod parse_shared_profile;
pub mod read_shared_profile;
pub mod write_shared_profile;

const FORMAT: &str = "spectra-profile";
const VERSION: u32 = 1;
const MAX_FILE_BYTES: u64 = 16 << 20;

#[derive(Serialize, Deserialize)]
pub struct SharedProfile {
    format: String,
    version: u32,
    game_id: u32,
    name: String,
    entries: Vec<SharedEntry>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum SharedEntry {
    Mod(SharedMod),
    Separator(SharedSeparator),
    Group(SharedGroup),
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum SharedGroupEntry {
    Mod(SharedMod),
    Separator(SharedSeparator),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SharedModSource {
    Steam,
    Nexus,
    Manual,
    Base,
}

#[derive(Serialize, Deserialize)]
struct SharedMod {
    source: SharedModSource,
    source_ref: String,
    game_ref: Option<String>,
    title: String,
    custom_title: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    nexus_mod_id: Option<i64>,
    nexus_file_id: Option<i64>,
    page_url: Option<String>,
    enabled: bool,
}

#[derive(Serialize, Deserialize)]
struct SharedSeparator {
    title: String,
    background_color: Option<String>,
    text_color: Option<String>,
    collapsed: bool,
}

#[derive(Serialize, Deserialize)]
struct SharedGroup {
    name: String,
    color: Option<String>,
    collapsed: bool,
    entries: Vec<SharedGroupEntry>,
}

impl SharedProfile {
    fn parse(text: &str) -> Result<Self, AppError> {
        let profile: Self = serde_json::from_str(text)?;
        if profile.format != FORMAT {
            return Err(AppError::Custom("not_shared_profile".to_owned()));
        }
        if profile.version > VERSION {
            return Err(AppError::Custom("newer_shared_profile".to_owned()));
        }
        Ok(profile)
    }

    fn read(path: &Path) -> Result<Self, AppError> {
        if fs::metadata(path)?.len() > MAX_FILE_BYTES {
            return Err(AppError::Custom("not_shared_profile".to_owned()));
        }
        Self::parse(&fs::read_to_string(path)?)
    }

    fn write(&self, destination: &Path) -> Result<(), AppError> {
        if destination.exists() {
            trash::delete(destination)?;
        }
        fs::write(destination, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }
}
