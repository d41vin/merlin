use std::path::Path;

use serde::Serialize;

use crate::services::git_process::run_git;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GitContextStatus {
    Available,
    Detached,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitContext {
    pub head: Option<String>,
    pub branch: Option<String>,
    pub status: GitContextStatus,
}

impl GitContext {
    pub fn unavailable() -> Self {
        Self {
            head: None,
            branch: None,
            status: GitContextStatus::Unavailable,
        }
    }
}

pub struct GitContextService;

impl GitContextService {
    /// Reads HEAD and branch with fixed-argument, read-only Git commands. No shell, no network,
    /// no user-controlled arguments, and no mutation of the repository.
    pub fn read(repository: &Path) -> GitContext {
        if !repository.is_dir() {
            return GitContext::unavailable();
        }
        let Some(head_output) = run_git(repository, &["rev-parse", "--verify", "HEAD"]) else {
            return GitContext::unavailable();
        };
        if !head_output.success {
            return GitContext::unavailable();
        }
        let head = head_output.stdout.trim().to_owned();
        if !is_valid_commit_id(&head) {
            return GitContext::unavailable();
        }
        let branch = match run_git(repository, &["symbolic-ref", "--quiet", "--short", "HEAD"]) {
            Some(output) if output.success => normalize_branch(&output.stdout),
            _ => None,
        };
        let status = if branch.is_some() {
            GitContextStatus::Available
        } else {
            GitContextStatus::Detached
        };
        GitContext {
            head: Some(head),
            branch,
            status,
        }
    }
}

fn is_valid_commit_id(value: &str) -> bool {
    (value.len() == 40 || value.len() == 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn normalize_branch(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty()
        || value.len() > 255
        || value.chars().any(|character| character.is_control())
    {
        return None;
    }
    Some(value.to_owned())
}
