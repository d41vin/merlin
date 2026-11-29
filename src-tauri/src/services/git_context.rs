use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Serialize;

const GIT_TIMEOUT: Duration = Duration::from_secs(2);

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
        if !head_output.0 {
            return GitContext::unavailable();
        }
        let head = head_output.1.trim().to_owned();
        if !is_valid_commit_id(&head) {
            return GitContext::unavailable();
        }
        let branch = match run_git(repository, &["symbolic-ref", "--quiet", "--short", "HEAD"]) {
            Some((true, output)) => normalize_branch(&output),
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

fn run_git(repository: &Path, args: &[&str]) -> Option<(bool, String)> {
    let mut command = Command::new("git");
    command
        .args(args)
        .current_dir(repository)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_PAGER", "cat")
        // Do not let an enclosing repository or a caller-provided Git environment define the
        // context of a folder that is not itself a worktree root.
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR");
    if let Some(parent) = repository.parent() {
        command.env("GIT_CEILING_DIRECTORIES", parent);
    }
    let mut child = command.spawn().ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let output = child.wait_with_output().ok()?;
                let text = String::from_utf8_lossy(&output.stdout).into_owned();
                return Some((status.success(), text));
            }
            Ok(None) if started.elapsed() < GIT_TIMEOUT => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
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
