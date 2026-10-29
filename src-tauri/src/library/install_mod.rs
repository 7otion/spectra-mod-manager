use std::fs::{self, File};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use super::mods_folder::ModsFolder;
use crate::archive;
use crate::blocking;
use crate::cancel_slot::{CancelFlag, CancelSlot};
use crate::error::AppError;
use crate::file_changes::FileChanges;
use crate::files;
use crate::games::{self, GameSupport, ModProblem};
use crate::progress::ProgressReporter;

const PROGRESS_EVENT: &str = "install-progress";

#[derive(Deserialize)]
pub struct InstallRequest {
    source: PathBuf,
    mods: Vec<ModToInstall>,
}

#[derive(Deserialize)]
pub struct ModToInstall {
    name: String,
    entries: Vec<String>,
    size_bytes: u64,
    replace_folder: Option<PathBuf>,
}

#[derive(Default, Serialize)]
pub struct InstallResult {
    installed: Vec<PathBuf>,
    problem: Option<InstallProblem>,
    cancelled: bool,
}

#[derive(Serialize)]
pub struct InstallProblem {
    name: String,
    problem: ModProblem,
}

#[derive(Clone, Serialize)]
pub struct InstallProgress {
    index: usize,
    total: usize,
    name: String,
    step: InstallStep,
    done: u64,
    total_bytes: u64,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallStep {
    Unpacking,
    Copying,
    Checking,
    Adding,
}

pub type Installs = CancelSlot<()>;

struct Install {
    progress: ProgressReporter,
    game: &'static dyn GameSupport,
    source: PathBuf,
    mods_folder: ModsFolder,
    cancel: CancelFlag,
    total: usize,
}

struct StagingFolder {
    folder: PathBuf,
    changes: FileChanges,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn install_mod(
    app: AppHandle,
    installs: State<'_, Installs>,
    app_id: u32,
    request: InstallRequest,
) -> Result<InstallResult, AppError> {
    let cancel = installs.start_one();
    let game = games::find(app_id)?;
    let mods_folder = ModsFolder::of(&app, game).await?;
    fs::create_dir_all(mods_folder.path())?;
    let install = Install {
        progress: ProgressReporter::new(app, PROGRESS_EVENT),
        game,
        source: request.source,
        mods_folder,
        cancel: cancel.clone(),
        total: request.mods.len(),
    };
    let result = blocking::run(move || install.run(request.mods)).await;
    installs.finish(&cancel);
    result
}

impl Install {
    fn run(&self, mods: Vec<ModToInstall>) -> Result<InstallResult, AppError> {
        let mut result = InstallResult::default();
        for (index, item) in mods.into_iter().enumerate() {
            let mut staged = StagingFolder::create(self.mods_folder.new_staging_folder(index))?;
            match self.install_one(index, &item, &mut staged) {
                Ok(Some(folder)) => {
                    staged.commit()?;
                    result.installed.push(self.mods_folder.stored(&folder));
                }
                Ok(None) => {
                    let problem = self.problem_of(&staged);
                    staged.discard()?;
                    result.problem = Some(InstallProblem {
                        name: item.name,
                        problem,
                    });
                    return Ok(result);
                }
                Err(error) => {
                    staged.discard()?;
                    if self.cancel.is_cancelled() {
                        result.cancelled = true;
                        return Ok(result);
                    }
                    return Err(error);
                }
            }
        }
        Ok(result)
    }

    fn install_one(
        &self,
        index: usize,
        item: &ModToInstall,
        staged: &mut StagingFolder,
    ) -> Result<Option<PathBuf>, AppError> {
        if archive::is_archive(&self.source) {
            let mut report =
                self.reporter(index, &item.name, InstallStep::Unpacking, item.size_bytes);
            archive::open(&self.source)?.extract_all(&item.entries, &staged.folder, &mut report)?;
        } else {
            let mut report =
                self.reporter(index, &item.name, InstallStep::Copying, item.size_bytes);
            let mut copied = 0u64;
            for entry in &item.entries {
                let path = Path::new(entry);
                let destination = staged.folder.join(path.file_name().unwrap_or_default());
                let base = copied;
                let mut progress = |written: u64| report(base + written);
                let file =
                    files::copy_with_progress(&mut File::open(path)?, &destination, &mut progress)?;
                copied += file.metadata()?.len();
            }
        }
        self.report(index, &item.name, InstallStep::Checking, 0, 0);
        self.check_cancelled()?;
        if self.game.mod_info(&staged.folder)?.problem.is_some() {
            return Ok(None);
        }
        self.report(index, &item.name, InstallStep::Adding, 0, 0);
        self.check_cancelled()?;
        let folder = match &item.replace_folder {
            Some(existing) => {
                let existing = self.mods_folder.resolve(existing);
                if !self.mods_folder.holds(&existing)? {
                    return Err(AppError::Custom(format!(
                        "{} isn't a mod folder inside the mods folder, so it can't be replaced",
                        existing.display()
                    )));
                }
                staged.replace_into(&existing)?
            }
            None => {
                let folder = self.mods_folder.new_mod_folder(&item.name);
                staged.move_to(&folder)?;
                folder
            }
        };
        Ok(Some(folder))
    }

    fn problem_of(&self, staged: &StagingFolder) -> ModProblem {
        self.game
            .mod_info(&staged.folder)
            .ok()
            .and_then(|info| info.problem)
            .unwrap_or(ModProblem::UnreadableFolder)
    }

    fn reporter<'a>(
        &'a self,
        index: usize,
        name: &'a str,
        step: InstallStep,
        total: u64,
    ) -> impl FnMut(u64) -> Result<(), AppError> + 'a {
        self.report(index, name, step, 0, total);
        move |done| {
            self.check_cancelled()?;
            let progress = self.progress_of(index, name, step, done, total);
            if done >= total {
                self.progress.emit(progress);
            } else {
                self.progress.report(progress);
            }
            Ok(())
        }
    }

    fn report(&self, index: usize, name: &str, step: InstallStep, done: u64, total_bytes: u64) {
        self.progress
            .emit(self.progress_of(index, name, step, done, total_bytes));
    }

    fn progress_of(
        &self,
        index: usize,
        name: &str,
        step: InstallStep,
        done: u64,
        total_bytes: u64,
    ) -> InstallProgress {
        InstallProgress {
            index,
            total: self.total,
            name: name.to_owned(),
            step,
            done,
            total_bytes,
        }
    }

    fn check_cancelled(&self) -> Result<(), AppError> {
        if self.cancel.is_cancelled() {
            return Err(AppError::Custom("The install was cancelled".to_owned()));
        }
        Ok(())
    }
}

impl StagingFolder {
    fn create(folder: PathBuf) -> Result<Self, AppError> {
        let mut changes = FileChanges::new();
        changes.create_dir(&folder)?;
        Ok(Self { folder, changes })
    }

    fn move_to(&mut self, folder: &Path) -> Result<(), AppError> {
        self.changes.rename(&self.folder, folder)
    }

    fn replace_into(&mut self, existing: &Path) -> Result<PathBuf, AppError> {
        let incoming: Vec<PathBuf> = fs::read_dir(&self.folder)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<_, _>>()?;
        let keep: Vec<_> = incoming
            .iter()
            .filter_map(|path| path.file_name().map(|name| name.to_os_string()))
            .collect();
        let mut outgoing = Vec::new();
        for entry in fs::read_dir(existing)? {
            let path = entry?.path();
            let is_same_kind = path.extension().is_some_and(|extension| {
                incoming
                    .iter()
                    .any(|new| new.extension() == Some(extension))
            });
            let is_overwritten = path
                .file_name()
                .is_some_and(|name| keep.iter().any(|kept| kept == name));
            if path.is_file() && (is_same_kind || is_overwritten) {
                outgoing.push(path);
            }
        }
        for path in outgoing {
            self.changes.set_aside(&path)?;
        }
        for path in incoming {
            let Some(name) = path.file_name() else {
                continue;
            };
            self.changes.rename(&path, &existing.join(name))?;
        }
        fs::remove_dir(&self.folder)?;
        Ok(existing.to_path_buf())
    }

    fn commit(self) -> Result<(), AppError> {
        self.changes.commit()
    }

    fn discard(self) -> Result<(), AppError> {
        self.changes.rollback()
    }
}
