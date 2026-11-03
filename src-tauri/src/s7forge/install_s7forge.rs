use serde::Serialize;
use tauri::AppHandle;

use crate::error::AppError;
use crate::file_changes::FileChanges;
use crate::files;
use crate::progress::ProgressReporter;

const PROGRESS_EVENT: &str = "s7forge-download-progress";

#[derive(Clone, Serialize)]
struct AssetDownloadProgress {
    received: u64,
    total: u64,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn install_s7forge(app: AppHandle) -> Result<String, AppError> {
    let client = super::client()?;
    let release = super::latest_release(&client).await?;
    let version = release.version();
    let assets = super::assets()
        .iter()
        .map(|name| {
            release
                .assets
                .iter()
                .find(|asset| asset.name == *name)
                .ok_or_else(|| {
                    AppError::Custom(format!("The latest s7forge release has no {name}."))
                })
        })
        .collect::<Result<Vec<_>, _>>()?;

    let folder = super::folder(&app)?;
    let staging = folder.join("download");
    if staging.exists() {
        trash::delete(&staging)?;
    }
    std::fs::create_dir_all(&staging)?;

    let total = assets.iter().map(|asset| asset.size).sum();
    let progress = ProgressReporter::new(app.clone(), PROGRESS_EVENT);
    let mut received = 0;
    for asset in &assets {
        let response = client
            .get(&asset.browser_download_url)
            .send()
            .await?
            .error_for_status()?;
        let file = std::fs::File::create(staging.join(&asset.name))?;
        let base = received;
        let written = files::download_to(response, file, std::future::pending(), |bytes| {
            progress.report(AssetDownloadProgress {
                received: base + bytes,
                total,
            })
        })
        .await?
        .bytes;
        received = base + written;
        if written != asset.size {
            return Err(AppError::Custom(format!(
                "{} arrived incomplete: {written} of {} bytes.",
                asset.name, asset.size
            )));
        }
    }
    progress.emit(AssetDownloadProgress { received, total });

    let reported = super::installed_version(staging.clone())
        .await
        .map_err(|error| {
            AppError::Custom(format!("The downloaded s7forge couldn't start: {error}"))
        })?;
    if reported != version {
        return Err(AppError::Custom(format!(
            "The downloaded s7forge reports version {reported}, but the release is {version}."
        )));
    }

    let mut changes = FileChanges::new();
    for name in super::assets() {
        let installed = folder.join(name);
        changes.set_aside(&installed)?;
        changes.rename(&staging.join(name), &installed)?;
    }
    changes.commit()?;
    std::fs::remove_dir(&staging)?;
    Ok(version)
}
