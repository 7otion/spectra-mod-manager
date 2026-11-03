use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use tauri::{AppHandle, Manager};

use crate::blocking;
use crate::error::AppError;
#[cfg(windows)]
use crate::process::windowless_command;

pub mod install_s7forge;
pub mod latest_s7forge_version;
pub mod s7forge_installed;
pub mod s7forge_version;
pub mod steam;
pub mod workshop;

const LATEST_RELEASE: &str = "https://api.github.com/repos/7otion/s7forge/releases/latest";
const CACHE_ENV: &str = "S7FORGE_CACHE_DIR";
#[cfg(windows)]
const EXE: &str = "s7forge.exe";
#[cfg(windows)]
const STEAM_API: &str = "steam_api64.dll";
const VERSION_ATTEMPTS: u32 = 3;
const VERSION_RETRY_DELAY: Duration = Duration::from_millis(700);

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
}

struct S7forgeArgs {
    args: Vec<String>,
}

impl Release {
    fn version(&self) -> String {
        self.tag_name.trim_start_matches('v').to_owned()
    }
}

impl S7forgeArgs {
    fn new(command: &str) -> Self {
        Self {
            args: vec![command.to_owned()],
        }
    }

    fn app_id(self, app_id: u32) -> Self {
        self.with("--app-id", app_id.to_string())
    }

    fn item_id(self, item_id: u64) -> Self {
        self.with("--item-id", item_id.to_string())
    }

    fn item_ids(self, item_ids: &[u64]) -> Self {
        let ids: Vec<String> = item_ids.iter().map(u64::to_string).collect();
        self.with("--item-ids", ids.join(","))
    }

    fn with(mut self, flag: &str, value: String) -> Self {
        self.args.push(flag.to_owned());
        self.args.push(value);
        self
    }

    fn into_args(self) -> Vec<String> {
        self.args
    }
}

fn client() -> Result<reqwest::Client, AppError> {
    Ok(reqwest::Client::builder()
        .user_agent("spectra-mod-manager")
        .build()?)
}

async fn latest_release(client: &reqwest::Client) -> Result<Release, AppError> {
    Ok(client
        .get(LATEST_RELEASE)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

#[cfg(windows)]
fn assets() -> [&'static str; 2] {
    [EXE, STEAM_API]
}

#[cfg(not(windows))]
fn assets() -> [&'static str; 2] {
    unimplemented!("s7forge release assets for this platform")
}

#[cfg(windows)]
fn command(folder: &Path) -> Command {
    windowless_command(folder.join(EXE))
}

#[cfg(not(windows))]
fn command(_folder: &Path) -> Command {
    unimplemented!("running s7forge on this platform")
}

fn folder(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(app.path().app_data_dir()?.join("s7forge"))
}

async fn run<T: DeserializeOwned>(app: &AppHandle, args: S7forgeArgs) -> Result<T, AppError> {
    let folder = folder(app)?;
    let cache = app.path().app_cache_dir()?.join("s7forge");
    let output = blocking::run(move || {
        Ok(command(&folder)
            .args(args.into_args())
            .env(CACHE_ENV, cache)
            .output()?)
    })
    .await?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Custom(
            message.trim().trim_start_matches("Error: ").to_owned(),
        ));
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn version_in(folder: &Path) -> Result<String, String> {
    let output = command(folder)
        .arg("--version")
        .output()
        .map_err(|error| format!("{EXE} didn't start: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "{EXE} exited with {} {}",
            output.status,
            stderr.trim()
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .trim()
        .strip_prefix("s7forge ")
        .map(str::to_owned)
        .ok_or_else(|| format!("{EXE} printed no version: {}", stdout.trim()))
}

async fn installed_version(folder: PathBuf) -> Result<String, AppError> {
    blocking::run(move || {
        let mut failure = String::new();
        for attempt in 1..=VERSION_ATTEMPTS {
            match version_in(&folder) {
                Ok(version) => return Ok(version),
                Err(error) => {
                    tracing::warn!(attempt, folder = %folder.display(), "{error}");
                    failure = error;
                }
            }
            if attempt < VERSION_ATTEMPTS {
                std::thread::sleep(VERSION_RETRY_DELAY);
            }
        }
        Err(AppError::Custom(failure))
    })
    .await
}
