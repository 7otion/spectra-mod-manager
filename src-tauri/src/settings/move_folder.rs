use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::Serialize;
use sqlx::SqliteConnection;
use tauri::AppHandle;

use super::{FolderColumn, read_folder};
use crate::error::AppError;
use crate::file_changes::FileChanges;
use crate::progress::ProgressReporter;

const PROGRESS_EVENT: &str = "folder-move-progress";

#[derive(Clone, Serialize)]
struct MoveProgress {
    copied: u64,
    total: u64,
}

struct Copier<'a> {
    changes: &'a mut FileChanges,
    progress: ProgressReporter,
    copied: u64,
    total: u64,
}

#[tauri::command(rename_all = "snake_case")]
pub async fn move_folder(
    app: AppHandle,
    column: FolderColumn,
    to: PathBuf,
) -> Result<Option<PathBuf>, AppError> {
    let from = read_folder(&app, column).await?;
    let other_folder = read_folder(&app, column.other()).await?;

    let changes = {
        let (app, from, to) = (app.clone(), from.clone(), to.clone());
        blocking(move || {
            check_target(&from, &to, &other_folder)?;
            stage(&app, &from, &to)
        })
        .await?
    };

    if let Err(error) = write_folder(&app, column, &to).await {
        let undone = blocking(move || Ok(changes.rollback().is_ok())).await?;
        return Err(if undone {
            error
        } else {
            incomplete(error, &from, &to)
        });
    }

    blocking(move || Ok(finish(changes, &from))).await
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(work).await?
}

async fn write_folder(app: &AppHandle, column: FolderColumn, to: &Path) -> Result<(), AppError> {
    let value = to.to_string_lossy().into_owned();
    super::with_database(app, async |connection: &mut SqliteConnection| {
        let sql = format!("UPDATE settings SET {} = ? WHERE id = 1", column.name());
        let result = sqlx::query(&sql)
            .bind(&value)
            .execute(&mut *connection)
            .await?;
        if result.rows_affected() != 1 {
            return Err(AppError::Custom(
                "The settings row is missing, so the new folder couldn't be saved.".to_owned(),
            ));
        }
        Ok(())
    })
    .await
}

fn check_target(from: &Path, to: &Path, other_folder: &Path) -> Result<(), AppError> {
    let (source, target, other_folder) = (resolve(from), resolve(to), resolve(other_folder));
    if target.starts_with(&source) || source.starts_with(&target) {
        return Err(AppError::Custom(
            "A folder can't move into itself or into one of its own folders.".to_owned(),
        ));
    }
    if target.starts_with(&other_folder) || other_folder.starts_with(&target) {
        return Err(AppError::Custom(
            "The mods and downloads folders can't be the same folder or inside each other."
                .to_owned(),
        ));
    }
    Ok(())
}

fn stage(app: &AppHandle, from: &Path, to: &Path) -> Result<FileChanges, AppError> {
    let is_new = !to.exists();
    if !is_new && fs::read_dir(to)?.next().is_some() {
        return Err(AppError::Custom(format!(
            "{} already has files in it. Choose an empty folder.",
            to.display()
        )));
    }

    let mut changes = FileChanges::new();
    if let Err(error) = move_into(app, &mut changes, from, to, is_new) {
        return Err(match changes.rollback() {
            Ok(()) => error,
            Err(_) => incomplete(error, from, to),
        });
    }
    Ok(changes)
}

fn move_into(
    app: &AppHandle,
    changes: &mut FileChanges,
    from: &Path,
    to: &Path,
    is_new: bool,
) -> Result<(), AppError> {
    if !from.exists() {
        fs::create_dir_all(to)?;
        return Ok(());
    }

    if is_new {
        match changes.rename(from, to) {
            Err(AppError::Io(error)) if error.kind() == ErrorKind::CrossesDevices => {}
            renamed => return renamed,
        }
    } else if rename_entries(changes, from, to)? {
        return Ok(());
    }

    copy(app, changes, from, to)
}

fn rename_entries(changes: &mut FileChanges, from: &Path, to: &Path) -> Result<bool, AppError> {
    let names = fs::read_dir(from)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<Result<Vec<_>, _>>()?;
    for (index, name) in names.iter().enumerate() {
        match changes.rename(&from.join(name), &to.join(name)) {
            Ok(()) => {}
            Err(AppError::Io(error)) if index == 0 && error.kind() == ErrorKind::CrossesDevices => {
                return Ok(false);
            }
            Err(error) => return Err(error),
        }
    }
    Ok(true)
}

fn copy(
    app: &AppHandle,
    changes: &mut FileChanges,
    from: &Path,
    to: &Path,
) -> Result<(), AppError> {
    let total = size_of(from)?;
    let available = fs4::available_space(existing_ancestor(to))?;
    if total > available {
        return Err(AppError::Custom(format!(
            "Not enough space on {}: the folder needs {} MB, {} MB are free.",
            to.display(),
            megabytes(total),
            megabytes(available)
        )));
    }

    fs::create_dir_all(to)?;
    let mut copier = Copier {
        changes,
        progress: ProgressReporter::new(app.clone(), PROGRESS_EVENT),
        copied: 0,
        total,
    };
    copier.copy_tree(from, to)?;
    let size = size_of(to)?;
    if size != total {
        return Err(AppError::Custom(format!(
            "The copy holds {} MB but the folder holds {} MB: it changed while it was being moved.",
            megabytes(size),
            megabytes(total)
        )));
    }
    Ok(())
}

fn finish(mut changes: FileChanges, from: &Path) -> Option<PathBuf> {
    let set_aside = changes.set_aside(from);
    let committed = changes.commit();
    let (left, error) = match (set_aside, committed) {
        (Err(error), _) => (from.to_path_buf(), error),
        (Ok(Some(aside)), Err(error)) => (aside, error),
        _ => return None,
    };
    tracing::error!(%error, "could not trash {}", left.display());
    Some(left)
}

fn incomplete(error: AppError, from: &Path, to: &Path) -> AppError {
    AppError::Custom(format!(
        "{error} It couldn't be fully undone: check {} and {}.",
        from.display(),
        to.display()
    ))
}

fn existing_ancestor(path: &Path) -> &Path {
    path.ancestors()
        .find(|ancestor| ancestor.exists())
        .unwrap_or(path)
}

fn resolve(path: &Path) -> PathBuf {
    let base = existing_ancestor(path);
    let rest = path.strip_prefix(base).unwrap_or(Path::new(""));
    base.canonicalize()
        .unwrap_or_else(|_| base.to_path_buf())
        .join(rest)
}

impl Copier<'_> {
    fn copy_tree(&mut self, from: &Path, to: &Path) -> Result<(), AppError> {
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let target = to.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                self.changes.create_dir(&target)?;
                self.copy_tree(&entry.path(), &target)?;
            } else {
                self.copy_file(&entry.path(), &target)?;
            }
        }
        Ok(())
    }

    fn copy_file(&mut self, from: &Path, to: &Path) -> Result<(), AppError> {
        let mut source = File::open(from)?;
        let base = self.copied;
        let target = self
            .changes
            .copy_with_progress(&mut source, to, &mut |written| {
                self.copied = base + written;
                self.progress.report(MoveProgress {
                    copied: self.copied,
                    total: self.total,
                });
                Ok(())
            })?;
        target.set_modified(source.metadata()?.modified()?)?;
        Ok(())
    }
}

fn size_of(folder: &Path) -> Result<u64, AppError> {
    let mut size = 0;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_symlink() {
            return Err(AppError::Custom(format!(
                "{} is a link, which can't be copied to another disk. Move it out of the folder first.",
                entry.path().display()
            )));
        }
        let metadata = entry.metadata()?;
        size += if metadata.is_dir() {
            size_of(&entry.path())?
        } else {
            metadata.len()
        };
    }
    Ok(size)
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1024.0 / 1024.0)
}
