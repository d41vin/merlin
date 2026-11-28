//! Same-directory atomic file publication primitives.
//!
//! These helpers only move files that already live in the destination directory. They do not copy
//! across volumes and they never delete a pre-existing destination that was not explicitly
//! validated by the caller.

use std::path::Path;

use crate::error::{AppError, AppErrorCode};

/// Atomically replace an existing destination with a prepared same-directory staging file.
pub(crate) fn replace_file(staging: &Path, destination: &Path) -> Result<(), AppError> {
    replace_file_impl(staging, destination)
}

/// Atomically publish a new destination. Fails rather than replacing an existing file.
pub(crate) fn publish_new_file(staging: &Path, destination: &Path) -> Result<(), AppError> {
    publish_new_file_impl(staging, destination)
}

#[cfg(windows)]
fn replace_file_impl(staging: &Path, destination: &Path) -> Result<(), AppError> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    let staging_wide = wide_null(staging)?;
    let destination_wide = wide_null(destination)?;
    // SAFETY: both paths are NUL-terminated UTF-16 and live through the call. Both files are in
    // the destination directory, so this same-volume MoveFileExW replaces the destination
    // atomically without a shell or an intermediate cross-volume copy.
    unsafe {
        MoveFileExW(
            PCWSTR(staging_wide.as_ptr()),
            PCWSTR(destination_wide.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    }
    .map_err(|_| AppError::new(AppErrorCode::Io, "atomic same-directory replacement failed"))?;
    Ok(())
}

#[cfg(not(windows))]
fn replace_file_impl(staging: &Path, destination: &Path) -> Result<(), AppError> {
    // std::fs::rename maps to rename(2) on supported Unix targets. Same-directory renaming
    // replaces the destination atomically there.
    std::fs::rename(staging, destination)
        .map_err(|error| AppError::io("atomically replace the destination", &error))
}

#[cfg(windows)]
fn publish_new_file_impl(staging: &Path, destination: &Path) -> Result<(), AppError> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_WRITE_THROUGH};

    let staging_wide = wide_null(staging)?;
    let destination_wide = wide_null(destination)?;
    // SAFETY: both paths are NUL-terminated UTF-16 and live through the call. Omitting
    // MOVEFILE_REPLACE_EXISTING makes the call fail when the destination appeared concurrently.
    unsafe {
        MoveFileExW(
            PCWSTR(staging_wide.as_ptr()),
            PCWSTR(destination_wide.as_ptr()),
            MOVEFILE_WRITE_THROUGH,
        )
    }
    .map_err(|_| AppError::new(AppErrorCode::Io, "atomic new-file publication failed"))?;
    Ok(())
}

#[cfg(not(windows))]
fn publish_new_file_impl(staging: &Path, destination: &Path) -> Result<(), AppError> {
    // A hard link is atomic and fails if the destination exists. Remove the staging name only
    // after the destination link is durable.
    std::fs::hard_link(staging, destination)
        .map_err(|error| AppError::io("publish a new destination file", &error))?;
    std::fs::remove_file(staging)
        .map_err(|error| AppError::io("remove the published staging file", &error))
}

#[cfg(windows)]
fn wide_null(path: &Path) -> Result<Vec<u16>, AppError> {
    use std::os::windows::ffi::OsStrExt;

    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    if wide.contains(&0) {
        return Err(AppError::new(
            AppErrorCode::PathUnavailable,
            "filesystem path contains an interior NUL",
        ));
    }
    wide.push(0);
    Ok(wide)
}
