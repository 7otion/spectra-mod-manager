use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use super::mods_folder::ModsFolder;
use crate::blocking;
use crate::cancel_slot::CancelSlot;
use crate::error::AppError;
use crate::games::{self, GameSupport, ModProblem, ModSource};
use crate::paths::file_name_string;
use crate::progress::ProgressReporter;
use crate::s7forge::workshop::{self, StateRoute, WorkshopStateItem};
use crate::time::unix_seconds;

const PROGRESS_EVENT: &str = "library-scan-progress";

#[derive(Serialize)]
pub struct LibraryScan {
    steam_view: SteamView,
    mods: Vec<LibraryMod>,
    pending_details: Vec<String>,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum SteamView {
    Subscriptions,
    WorkshopFolder,
    Unreachable,
}

#[derive(Deserialize)]
pub struct KnownMod {
    source_ref: String,
    installed_updated_at: Option<u64>,
    remote_updated_at: Option<u64>,
    size_bytes: Option<u64>,
}

#[derive(Serialize)]
struct LibraryMod {
    source: ScanSource,
    source_ref: String,
    folder: Option<PathBuf>,
    game_files: Vec<String>,
    title: Option<String>,
    preview_file: Option<PathBuf>,
    size_bytes: Option<u64>,
    problem: Option<ModProblem>,
    installed_updated_at: Option<u64>,
    added_at: Option<u64>,
    unchanged: bool,
    download_pending: bool,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum ScanSource {
    Steam,
    Local,
}

#[derive(Clone, Serialize)]
struct ScanProgress {
    app_id: u32,
    done: usize,
    total: usize,
}

struct ScanCounter {
    reporter: ProgressReporter,
    app_id: u32,
    total: usize,
    done: AtomicUsize,
}

enum Job {
    State {
        item: WorkshopStateItem,
        is_changed: bool,
    },
    Local {
        source_ref: String,
        name: String,
        folder: PathBuf,
    },
}

pub type LibraryScans = CancelSlot<u32>;

struct SteamState {
    route: StateRoute,
    items: Vec<WorkshopStateItem>,
    changed: HashSet<u64>,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn scan_library(
    app: AppHandle,
    scans: State<'_, LibraryScans>,
    app_id: u32,
    full: bool,
    known: Vec<KnownMod>,
) -> Result<Option<LibraryScan>, AppError> {
    let started = Instant::now();
    let cancel = scans.start(app_id);
    let game = games::find(app_id)?;
    let mods_folder = ModsFolder::of(&app, game).await?;
    let steam = if game.info().has_source(ModSource::Workshop) {
        steam_state(&app, app_id, &known).await
    } else {
        None
    };
    let steam_view = match &steam {
        Some(SteamState {
            route: StateRoute::Folder,
            ..
        }) => SteamView::WorkshopFolder,
        Some(_) => SteamView::Subscriptions,
        None => SteamView::Unreachable,
    };
    tracing::info!(
        app_id,
        full,
        elapsed_ms = started.elapsed().as_millis() as u64,
        "steam source ready"
    );

    let scan = blocking::run({
        let cancel = cancel.clone();
        move || {
            fs::create_dir_all(mods_folder.path())?;
            let mut jobs: Vec<Job> = match steam {
                Some(SteamState { items, changed, .. }) => items
                    .into_iter()
                    .map(|item| Job::State {
                        is_changed: changed.contains(&item.item_id),
                        item,
                    })
                    .collect(),
                None => Vec::new(),
            };
            for (name, folder) in subfolders(mods_folder.path())? {
                jobs.push(Job::Local {
                    source_ref: game.local_source_ref(&name),
                    name,
                    folder,
                });
            }
            let pending_details = jobs
                .iter()
                .filter_map(|job| match job {
                    Job::State { item, is_changed } if full || *is_changed => {
                        Some(item.item_id.to_string())
                    }
                    _ => None,
                })
                .collect();

            let progress = ScanCounter::start(app, app_id, jobs.len());
            let mods: Vec<Option<LibraryMod>> = jobs
                .into_par_iter()
                .map(|job| {
                    if cancel.is_cancelled() {
                        return None;
                    }
                    let library_mod = match job {
                        Job::State { item, is_changed } => state_mod(game, item, is_changed),
                        Job::Local {
                            source_ref,
                            name,
                            folder,
                        } => read_mod(game, ScanSource::Local, source_ref, &folder, name.into()),
                    };
                    progress.done();
                    Some(library_mod)
                })
                .collect();
            if cancel.is_cancelled() {
                return Ok(None);
            }
            Ok(Some(LibraryScan {
                steam_view,
                mods: mods.into_iter().flatten().collect(),
                pending_details,
            }))
        }
    })
    .await;
    scans.finish(&cancel);
    tracing::info!(
        app_id,
        elapsed_ms = started.elapsed().as_millis() as u64,
        "library scan built"
    );
    if cancel.is_cancelled() {
        return Ok(None);
    }
    scan
}

async fn steam_state(app: &AppHandle, app_id: u32, known: &[KnownMod]) -> Option<SteamState> {
    let state = workshop::workshop_state(app, app_id)
        .await
        .inspect_err(|error| tracing::debug!(app_id, "no workshop state: {error}"))
        .ok()?;
    let fingerprints: HashMap<&str, &KnownMod> = known
        .iter()
        .map(|mod_| (mod_.source_ref.as_str(), mod_))
        .collect();
    let changed: HashSet<u64> = state
        .items
        .iter()
        .filter(|item| {
            fingerprints
                .get(item.item_id.to_string().as_str())
                .is_none_or(|known| known.differs_from(item))
        })
        .map(|item| item.item_id)
        .collect();
    tracing::debug!(
        app_id,
        "{} of {} subscriptions changed",
        changed.len(),
        state.items.len()
    );
    Some(SteamState {
        route: state.route,
        items: state.items,
        changed,
    })
}

impl KnownMod {
    fn differs_from(&self, item: &WorkshopStateItem) -> bool {
        self.installed_updated_at != item.installed_time_updated
            || self.size_bytes != item.size_on_disk
            || item
                .latest_time_updated
                .is_some_and(|latest| self.remote_updated_at != Some(latest))
            || (item.latest_time_updated.is_none() && item.needs_update)
    }
}

impl ScanCounter {
    fn start(app: AppHandle, app_id: u32, total: usize) -> Self {
        let counter = Self {
            reporter: ProgressReporter::new(app, PROGRESS_EVENT),
            app_id,
            total,
            done: AtomicUsize::new(0),
        };
        counter.reporter.emit(counter.progress_of(0));
        counter
    }

    fn done(&self) {
        let done = self.done.fetch_add(1, Ordering::SeqCst) + 1;
        if done == self.total {
            self.reporter.emit(self.progress_of(done));
        } else {
            self.reporter.report(self.progress_of(done));
        }
    }

    fn progress_of(&self, done: usize) -> ScanProgress {
        ScanProgress {
            app_id: self.app_id,
            done,
            total: self.total,
        }
    }
}

fn state_mod(game: &dyn GameSupport, item: WorkshopStateItem, is_changed: bool) -> LibraryMod {
    let source_ref = item.item_id.to_string();
    if !is_changed {
        return LibraryMod {
            source: ScanSource::Steam,
            source_ref,
            folder: item.folder,
            game_files: Vec::new(),
            title: None,
            preview_file: None,
            size_bytes: item.size_on_disk,
            problem: None,
            installed_updated_at: item.installed_time_updated,
            added_at: None,
            unchanged: true,
            download_pending: item.download_pending,
        };
    }
    let files = match item
        .folder
        .filter(|folder| item.installed && folder.is_dir())
    {
        Some(folder) => read_mod(game, ScanSource::Steam, source_ref, &folder, folder.clone()),
        None => without_files(
            ScanSource::Steam,
            source_ref,
            None,
            ModProblem::NotDownloaded,
        ),
    };
    LibraryMod {
        size_bytes: item.size_on_disk.or(files.size_bytes),
        installed_updated_at: item.installed_time_updated,
        download_pending: item.download_pending,
        ..files
    }
}

fn read_mod(
    game: &dyn GameSupport,
    source: ScanSource,
    source_ref: String,
    folder: &Path,
    stored: PathBuf,
) -> LibraryMod {
    match game.mod_info(folder) {
        Ok(info) => LibraryMod {
            source,
            source_ref,
            added_at: match source {
                ScanSource::Local => created_at(folder),
                ScanSource::Steam => None,
            },
            folder: Some(stored),
            game_files: info.game_files,
            title: Some(info.title),
            preview_file: info.preview_file,
            size_bytes: Some(info.size_bytes),
            problem: info.problem,
            installed_updated_at: None,
            unchanged: false,
            download_pending: false,
        },
        Err(error) => {
            tracing::warn!(folder = %folder.display(), "can't read the mod folder: {error}");
            without_files(
                source,
                source_ref,
                Some(stored),
                ModProblem::UnreadableFolder,
            )
        }
    }
}

fn without_files(
    source: ScanSource,
    source_ref: String,
    folder: Option<PathBuf>,
    problem: ModProblem,
) -> LibraryMod {
    LibraryMod {
        source,
        source_ref,
        folder,
        game_files: Vec::new(),
        title: None,
        preview_file: None,
        size_bytes: None,
        problem: Some(problem),
        installed_updated_at: None,
        added_at: None,
        unchanged: false,
        download_pending: false,
    }
}

fn subfolders(folder: &Path) -> Result<Vec<(String, PathBuf)>, AppError> {
    let mut folders = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path();
        let name = file_name_string(&path);
        if !name.starts_with('.') {
            folders.push((name, path));
        }
    }
    Ok(folders)
}

fn created_at(folder: &Path) -> Option<u64> {
    fs::metadata(folder)
        .and_then(|metadata| metadata.created())
        .ok()
        .and_then(unix_seconds)
}
