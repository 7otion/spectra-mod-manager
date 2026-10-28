use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::pin::pin;

use futures_util::future::{Either, select};

use crate::error::AppError;

const COPY_BUFFER: usize = 1 << 20;
const WRITE_BUFFER: usize = 1 << 20;

pub type ByteProgress<'a> = &'a mut dyn FnMut(u64) -> Result<(), AppError>;

pub struct Downloaded {
    pub bytes: u64,
    pub is_stopped: bool,
}

pub fn copy_with_progress(
    reader: &mut dyn Read,
    to: &Path,
    progress: ByteProgress,
) -> Result<File, AppError> {
    let mut file = File::create(to)?;
    let mut buffer = vec![0u8; COPY_BUFFER];
    let mut written = 0u64;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])?;
        written += read as u64;
        progress(written)?;
    }
    file.flush()?;
    Ok(file)
}

pub async fn download_to(
    mut response: reqwest::Response,
    file: File,
    stop: impl Future<Output = ()>,
    mut progress: impl FnMut(u64),
) -> Result<Downloaded, AppError> {
    let mut writer = BufWriter::with_capacity(WRITE_BUFFER, file);
    let mut stop = pin!(stop);
    let mut bytes = 0u64;
    loop {
        let chunk = match select(pin!(response.chunk()), stop.as_mut()).await {
            Either::Left((chunk, _)) => chunk?,
            Either::Right(((), _)) => {
                writer.flush()?;
                return Ok(Downloaded {
                    bytes,
                    is_stopped: true,
                });
            }
        };
        let Some(chunk) = chunk else {
            break;
        };
        writer.write_all(&chunk)?;
        bytes += chunk.len() as u64;
        progress(bytes);
    }
    writer.flush()?;
    Ok(Downloaded {
        bytes,
        is_stopped: false,
    })
}
