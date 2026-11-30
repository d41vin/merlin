use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub(crate) const GIT_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BoundedProcessOutput {
    pub(crate) success: bool,
    pub(crate) stdout: String,
}

/// Runs a direct process without a shell and enforces a bounded lifetime. Stdout is captured as
/// lossy UTF-8; stderr is drained but discarded so failures cannot leak content.
pub(crate) fn run_bounded_process(
    mut command: Command,
    timeout: Duration,
) -> Option<BoundedProcessOutput> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let output = child.wait_with_output().ok()?;
                return Some(BoundedProcessOutput {
                    success: status.success(),
                    stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
                });
            }
            Ok(None) if started.elapsed() < timeout => {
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

pub(crate) fn run_git(repository: &Path, args: &[&str]) -> Option<BoundedProcessOutput> {
    run_bounded_process(git_command(repository, args), GIT_TIMEOUT)
}

fn git_command(repository: &Path, args: &[&str]) -> Command {
    let mut command = Command::new("git");
    command
        .args(args)
        .current_dir(repository)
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
    command
}

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::time::{Duration, Instant};

    use super::run_bounded_process;

    #[test]
    #[cfg(windows)]
    fn bounded_process_runner_terminates_a_long_running_system_process() {
        let mut command = Command::new("ping");
        command.args(["-n", "10", "127.0.0.1"]);
        let started = Instant::now();
        let output = run_bounded_process(command, Duration::from_millis(100));
        assert!(output.is_none());
        assert!(started.elapsed() < Duration::from_secs(3));
    }
}
