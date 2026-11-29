//! Confined relative-path helpers shared by Docs reading, backup, and editing.

use std::io::Write;
use std::path::{Component, Path, PathBuf};

use uuid::Uuid;

use crate::error::{AppError, AppErrorCode};
use crate::filesystem::hash::sha256_file;
use crate::filesystem::path::RegisteredRoot;

pub(crate) const MAX_RELATIVE_PATH_LENGTH: usize = 1_024;
const GIT_DIRECTORY_NAME: &str = ".git";
const STAGING_PREFIX: &str = ".merlin-edit-";
const STAGING_SUFFIX: &str = ".staged";

/// Returns a normalized `/`-separated relative path or rejects the value.
pub(crate) fn normalize_relative_path(value: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty()
        || value.len() > MAX_RELATIVE_PATH_LENGTH
        || value.chars().any(char::is_control)
    {
        return Err(path_error("relative path is invalid"));
    }
    let path = Path::new(value);
    if path.is_absolute() {
        return Err(path_error(
            "relative path must stay inside its registered root",
        ));
    }
    let mut components = Vec::new();
    for component in path.components() {
        let Component::Normal(part) = component else {
            return Err(path_error(
                "relative path must stay inside its registered root",
            ));
        };
        let part = part
            .to_str()
            .ok_or_else(|| path_error("relative path is not valid Unicode"))?;
        if part.eq_ignore_ascii_case(GIT_DIRECTORY_NAME) {
            return Err(path_error("relative path points into Git internals"));
        }
        components.push(part.to_owned());
    }
    if components.is_empty() {
        return Err(path_error("relative path is invalid"));
    }
    Ok(components.join("/"))
}

pub(crate) fn confined_regular_file(
    root: &RegisteredRoot,
    relative_path: &str,
) -> Result<PathBuf, AppError> {
    let relative_path = normalize_relative_path(relative_path)?;
    if has_link_component(root.path(), &relative_path) {
        return Err(path_error(
            "path crosses a symbolic link or junction that Merlin does not follow",
        ));
    }
    root.resolve_existing_file(Path::new(&relative_path))
}

/// Resolves a destination below `root`, creating missing plain parent directories.
pub(crate) fn destination_in_root(root: &Path, relative_path: &str) -> Result<PathBuf, AppError> {
    let relative_path = normalize_relative_path(relative_path)?;
    let parts: Vec<&str> = relative_path.split('/').collect();
    let file_name = parts
        .last()
        .ok_or_else(|| path_error("relative path is invalid"))?;
    let parent = ensure_directory_chain(root, &parts[..parts.len() - 1])?;
    Ok(parent.join(file_name))
}

pub(crate) fn ensure_directory_chain(root: &Path, parts: &[&str]) -> Result<PathBuf, AppError> {
    let mut current = root.to_path_buf();
    for part in parts {
        current.push(part);
        match std::fs::symlink_metadata(&current) {
            Ok(metadata) => {
                if is_link_like(&metadata) || !metadata.is_dir() {
                    return Err(path_error(
                        "a path component is not a plain directory inside the registered root",
                    ));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                std::fs::create_dir(&current)
                    .map_err(|error| AppError::io("create a confined directory", &error))?;
                let metadata = std::fs::symlink_metadata(&current)
                    .map_err(|error| AppError::io("inspect a confined directory", &error))?;
                if is_link_like(&metadata) || !metadata.is_dir() {
                    return Err(path_error(
                        "a path component is not a plain directory inside the registered root",
                    ));
                }
            }
            Err(error) => {
                return Err(AppError::io(
                    "inspect a confined directory component",
                    &error,
                ))
            }
        }
    }
    let canonical = std::fs::canonicalize(&current)
        .map_err(|error| AppError::io("canonicalize a confined directory", &error))?;
    if !canonical.starts_with(root) {
        return Err(path_error("path escapes its registered root"));
    }
    Ok(canonical)
}

pub(crate) fn ensure_plain_directory(path: &Path) -> Result<(), AppError> {
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|_| AppError::new(AppErrorCode::PathUnavailable, "directory is unavailable"))?;
    if is_link_like(&metadata) || !metadata.is_dir() {
        return Err(path_error("path is not a plain directory"));
    }
    Ok(())
}

/// Writes bytes to a same-directory staging file and verifies its SHA-256 digest.
pub(crate) fn stage_bytes(destination: &Path, bytes: &[u8]) -> Result<PathBuf, AppError> {
    let parent = destination
        .parent()
        .ok_or_else(|| path_error("destination has no parent directory"))?;
    let staging = parent.join(format!(
        "{STAGING_PREFIX}{}{STAGING_SUFFIX}",
        Uuid::new_v4()
    ));
    let outcome = (|| -> Result<(), AppError> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staging)
            .map_err(|error| AppError::io("create an editor staging file", &error))?;
        file.write_all(bytes)
            .map_err(|error| AppError::io("write an editor staging file", &error))?;
        file.sync_all()
            .map_err(|error| AppError::io("flush an editor staging file", &error))?;
        drop(file);
        let expected = crate::filesystem::hash::sha256_bytes(bytes);
        if sha256_file(&staging)? != expected {
            return Err(path_error("staged content did not verify against its hash"));
        }
        Ok(())
    })();
    if let Err(error) = outcome {
        let _ = std::fs::remove_file(&staging);
        return Err(error);
    }
    Ok(staging)
}

pub(crate) fn has_link_component(root: &Path, relative_path: &str) -> bool {
    let mut current = root.to_path_buf();
    for component in relative_path.split('/') {
        current.push(component);
        match std::fs::symlink_metadata(&current) {
            Ok(metadata) if is_link_like(&metadata) => return true,
            Ok(_) => {}
            Err(_) => return false,
        }
    }
    false
}

/// Merlin-owned temporary or recovery files never become Docs documents or propagate.
pub(crate) fn is_internal_auxiliary_name(name: &str) -> bool {
    name.starts_with(".merlin-") && (name.ends_with(".staged") || name.ends_with(".snapshot"))
}

pub(crate) fn is_link_like(metadata: &std::fs::Metadata) -> bool {
    let file_type = metadata.file_type();
    if file_type.is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileTypeExt;
        if file_type.is_symlink_dir() || file_type.is_symlink_file() {
            return true;
        }
    }
    false
}

fn path_error(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::PathOutsideRoot, message)
}
