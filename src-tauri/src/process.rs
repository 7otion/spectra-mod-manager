use std::ffi::OsStr;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::process::Command;

use crate::error::AppError;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;

#[cfg(windows)]
pub fn windowless_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

#[cfg(not(windows))]
pub fn windowless_command(_program: impl AsRef<OsStr>) -> Command {
    unimplemented!("starting a process without a window on this platform")
}

#[cfg(windows)]
pub fn spawn_detached(command: &mut Command) -> Result<(), AppError> {
    command.creation_flags(CREATE_BREAKAWAY_FROM_JOB);
    if command.spawn().is_ok() {
        return Ok(());
    }
    command.creation_flags(0);
    command.spawn()?;
    Ok(())
}

#[cfg(not(windows))]
pub fn spawn_detached(_command: &mut Command) -> Result<(), AppError> {
    unimplemented!("starting a detached process on this platform")
}

#[cfg(windows)]
pub fn is_running(process_name: &str) -> Result<bool, AppError> {
    let output = windowless_command("tasklist")
        .args([
            "/FI",
            &format!("IMAGENAME eq {process_name}"),
            "/FO",
            "CSV",
            "/NH",
        ])
        .output()?;
    let listed = String::from_utf8_lossy(&output.stdout).to_ascii_lowercase();
    Ok(listed.contains(&format!("\"{}\"", process_name.to_ascii_lowercase())))
}

#[cfg(not(windows))]
pub fn is_running(_process_name: &str) -> Result<bool, AppError> {
    unimplemented!("telling whether a process is running on this platform")
}

#[cfg(windows)]
pub fn kill(process_name: &str) -> Result<(), AppError> {
    let output = windowless_command("taskkill")
        .args(["/F", "/IM", process_name])
        .output()?;
    if output.status.success() {
        return Ok(());
    }
    Err(AppError::Custom(format!(
        "Couldn't force quit {process_name}: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    )))
}

#[cfg(not(windows))]
pub fn kill(_process_name: &str) -> Result<(), AppError> {
    unimplemented!("force quitting a process on this platform")
}
