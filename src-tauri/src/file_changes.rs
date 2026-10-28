use std::ffi::OsString;
use std::fs::File;
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};

use crate::error::AppError;
use crate::files::{self, ByteProgress};

enum Change {
    Copied(PathBuf),
    Renamed { from: PathBuf, to: PathBuf },
    SetAside { path: PathBuf, aside: PathBuf },
    CreatedDir(PathBuf),
}

#[derive(Default)]
pub struct FileChanges {
    done: Vec<Change>,
}

impl FileChanges {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn copy(&mut self, from: &Path, to: &Path) -> Result<(), AppError> {
        prepare(to)?;
        let copied = std::fs::copy(from, to).map(drop).map_err(AppError::from);
        self.record_copy(to, copied)
    }

    pub fn copy_with_progress(
        &mut self,
        reader: &mut dyn Read,
        to: &Path,
        progress: ByteProgress,
    ) -> Result<File, AppError> {
        prepare(to)?;
        let copied = files::copy_with_progress(reader, to, progress);
        self.record_copy(to, copied)
    }

    pub fn rename(&mut self, from: &Path, to: &Path) -> Result<(), AppError> {
        prepare(to)?;
        std::fs::rename(from, to)?;
        self.done.push(Change::Renamed {
            from: from.to_path_buf(),
            to: to.to_path_buf(),
        });
        Ok(())
    }

    pub fn set_aside(&mut self, path: &Path) -> Result<Option<PathBuf>, AppError> {
        if !is_taken(path) {
            return Ok(None);
        }
        let aside = aside(path);
        std::fs::rename(path, &aside)?;
        self.done.push(Change::SetAside {
            path: path.to_path_buf(),
            aside: aside.clone(),
        });
        Ok(Some(aside))
    }

    pub fn create_dir(&mut self, dir: &Path) -> Result<(), AppError> {
        std::fs::create_dir(dir)?;
        self.done.push(Change::CreatedDir(dir.to_path_buf()));
        Ok(())
    }

    pub fn commit(mut self) -> Result<(), AppError> {
        let set_aside = std::mem::take(&mut self.done)
            .into_iter()
            .filter_map(|change| match change {
                Change::SetAside { aside, .. } => Some(aside),
                _ => None,
            })
            .collect();
        trash_outermost(set_aside)
    }

    pub fn rollback(mut self) -> Result<(), AppError> {
        self.undo()
    }

    fn record_copy<T>(&mut self, to: &Path, copied: Result<T, AppError>) -> Result<T, AppError> {
        if is_taken(to) {
            self.done.push(Change::Copied(to.to_path_buf()));
        }
        copied
    }

    fn undo(&mut self) -> Result<(), AppError> {
        let mut failure = None;
        let mut created = Vec::new();
        while let Some(change) = self.done.pop() {
            let undone = match change {
                Change::Copied(path) | Change::CreatedDir(path) => {
                    created.push(path);
                    continue;
                }
                Change::Renamed { from, to } => move_back(&to, &from),
                Change::SetAside { path, aside } => move_back(&aside, &path),
            };
            note_failure(&mut failure, undone);
        }
        note_failure(&mut failure, trash_outermost(created));
        failure.map_or(Ok(()), Err)
    }
}

impl Drop for FileChanges {
    fn drop(&mut self) {
        let _ = self.undo();
    }
}

fn note_failure(failure: &mut Option<AppError>, result: Result<(), AppError>) {
    if let Err(error) = result {
        tracing::error!(%error, "could not take back a file change");
        failure.get_or_insert(error);
    }
}

fn move_back(from: &Path, to: &Path) -> Result<(), AppError> {
    ensure_free(to)?;
    std::fs::rename(from, to)?;
    Ok(())
}

fn trash_outermost(mut paths: Vec<PathBuf>) -> Result<(), AppError> {
    paths.sort();
    let mut outermost: Vec<PathBuf> = Vec::with_capacity(paths.len());
    for path in paths {
        if outermost.last().is_some_and(|last| path.starts_with(last)) {
            continue;
        }
        outermost.push(path);
    }
    outermost.retain(|path| is_taken(path));
    if outermost.is_empty() {
        return Ok(());
    }
    trash::delete_all(&outermost)?;
    Ok(())
}

fn prepare(to: &Path) -> Result<(), AppError> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    ensure_free(to)
}

fn ensure_free(path: &Path) -> Result<(), AppError> {
    if is_taken(path) {
        return Err(io::Error::new(
            ErrorKind::AlreadyExists,
            format!("{} already exists", path.display()),
        )
        .into());
    }
    Ok(())
}

fn is_taken(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

fn aside(path: &Path) -> PathBuf {
    let mut counter = 1;
    loop {
        let mut name = OsString::from(path.as_os_str());
        name.push(".aside");
        if counter > 1 {
            name.push(format!("-{counter}"));
        }
        let aside = PathBuf::from(name);
        if !is_taken(&aside) {
            return aside;
        }
        counter += 1;
    }
}
