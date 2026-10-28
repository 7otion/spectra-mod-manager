use std::fs;
use std::path::Path;

use crate::error::AppError;
use crate::files::ByteProgress;
use crate::paths::{extension_of, file_name_of};

mod rar;
mod seven_zip;
mod zip;

pub const EXTENSIONS: [&str; 3] = ["zip", "7z", "rar"];

pub struct Entry {
    pub path: String,
    pub size: u64,
}

pub trait Archive {
    fn entries(&mut self) -> Result<Vec<Entry>, AppError>;

    fn extract(&mut self, entry: &str, to: &Path, progress: ByteProgress) -> Result<(), AppError>;

    fn extract_all(
        &mut self,
        entries: &[String],
        folder: &Path,
        progress: ByteProgress,
    ) -> Result<(), AppError> {
        let mut unpacked = 0u64;
        for entry in entries {
            let destination = folder.join(file_name_of(entry));
            let base = unpacked;
            self.extract(entry, &destination, &mut |written| progress(base + written))?;
            unpacked += fs::metadata(&destination)?.len();
        }
        Ok(())
    }
}

pub fn open(path: &Path) -> Result<Box<dyn Archive>, AppError> {
    match extension_of(path).as_deref() {
        Some("zip") => Ok(Box::new(zip::Zip::open(path)?)),
        Some("7z") => Ok(Box::new(seven_zip::SevenZip::open(path)?)),
        Some("rar") => Ok(Box::new(rar::Rar::open(path))),
        _ => Err(AppError::Custom(format!(
            "{} is not a supported archive",
            path.display()
        ))),
    }
}

pub fn is_archive(path: &Path) -> bool {
    extension_of(path).is_some_and(|extension| EXTENSIONS.contains(&extension.as_str()))
}

fn normalise(path: &str) -> String {
    path.replace('\\', "/")
}

fn not_found(entry: &str) -> AppError {
    AppError::Custom(format!("{entry} is not in the archive"))
}
