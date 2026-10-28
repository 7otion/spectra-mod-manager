use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use sevenz_rust2::{ArchiveReader, Password};

use super::{Archive, Entry, normalise, not_found};
use crate::error::AppError;
use crate::files::{ByteProgress, copy_with_progress};
use crate::paths::file_name_of;

pub struct SevenZip {
    reader: ArchiveReader<File>,
}

impl SevenZip {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        Ok(Self {
            reader: ArchiveReader::open(path, Password::empty())?,
        })
    }

    fn unpack(
        &mut self,
        mut wanted: HashMap<String, PathBuf>,
        progress: ByteProgress,
    ) -> Result<(), AppError> {
        let mut unpacked = 0u64;
        let mut failure = None;
        self.reader.for_each_entries(|file, reader| {
            if wanted.is_empty() || failure.is_some() {
                return Ok(false);
            }
            let destination = if file.is_directory() {
                None
            } else {
                wanted.remove(&normalise(file.name()))
            };
            let Some(destination) = destination else {
                io::copy(reader, &mut io::sink())?;
                return Ok(true);
            };
            let base = unpacked;
            let copied = copy_with_progress(reader, &destination, &mut |written| {
                unpacked = base + written;
                progress(unpacked)
            });
            if let Err(error) = copied {
                failure = Some(error);
                return Ok(false);
            }
            Ok(!wanted.is_empty())
        })?;
        if let Some(error) = failure {
            return Err(error);
        }
        match wanted.into_keys().next() {
            Some(entry) => Err(not_found(&entry)),
            None => Ok(()),
        }
    }
}

impl Archive for SevenZip {
    fn entries(&mut self) -> Result<Vec<Entry>, AppError> {
        Ok(self
            .reader
            .archive()
            .files
            .iter()
            .filter(|file| !file.is_directory())
            .map(|file| Entry {
                path: normalise(file.name()),
                size: file.size(),
            })
            .collect())
    }

    fn extract(&mut self, entry: &str, to: &Path, progress: ByteProgress) -> Result<(), AppError> {
        self.unpack(
            HashMap::from([(entry.to_owned(), to.to_path_buf())]),
            progress,
        )
    }

    fn extract_all(
        &mut self,
        entries: &[String],
        folder: &Path,
        progress: ByteProgress,
    ) -> Result<(), AppError> {
        let wanted = entries
            .iter()
            .map(|entry| (entry.clone(), folder.join(file_name_of(entry))))
            .collect();
        self.unpack(wanted, progress)
    }
}
