use std::fs;
use std::path::Path;
use std::process::Command;

use merlin::services::git_context::{GitContextService, GitContextStatus};

fn run_git(repository: &Path, arguments: &[&str]) -> bool {
    Command::new("git")
        .args(arguments)
        .current_dir(repository)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn initialize_git(repository: &Path) -> bool {
    if !run_git(repository, &["init"]) {
        return false;
    }
    let _ = run_git(repository, &["config", "core.autocrlf", "false"]);
    let _ = run_git(repository, &["checkout", "-b", "main"]);
    fs::write(repository.join("guide.md"), "# Guide\n").expect("write fixture");
    run_git(repository, &["add", "."])
        && run_git(
            repository,
            &[
                "-c",
                "user.name=Merlin Test",
                "-c",
                "user.email=merlin@example.invalid",
                "commit",
                "-m",
                "initial",
            ],
        )
}

#[test]
fn reads_branch_detached_head_and_unavailable_context() {
    let repository = tempfile::tempdir().expect("temporary repository");
    if !initialize_git(repository.path()) {
        eprintln!("git context fixture skipped because git is unavailable");
        return;
    }
    let context = GitContextService::read(repository.path());
    assert_eq!(context.status, GitContextStatus::Available);
    assert!(context.head.is_some());
    assert_eq!(context.branch.as_deref(), Some("main"));

    assert!(run_git(repository.path(), &["checkout", "--detach"]));
    let detached = GitContextService::read(repository.path());
    assert_eq!(detached.status, GitContextStatus::Detached);
    assert!(detached.head.is_some());
    assert!(detached.branch.is_none());

    fs::remove_dir_all(repository.path().join(".git")).expect("remove git metadata");
    let unavailable = GitContextService::read(repository.path());
    assert_eq!(unavailable.status, GitContextStatus::Unavailable);
    assert!(unavailable.head.is_none());
    assert!(unavailable.branch.is_none());
}

#[test]
fn enclosing_repository_is_not_adopted_as_the_connected_folder_context() {
    let parent = tempfile::tempdir().expect("temporary parent");
    if !initialize_git(parent.path()) {
        eprintln!("git context fixture skipped because git is unavailable");
        return;
    }
    let nested = parent.path().join("nested-docs-folder");
    fs::create_dir(&nested).expect("create nested folder");
    let context = GitContextService::read(&nested);
    assert_eq!(
        context.status,
        GitContextStatus::Unavailable,
        "a folder without its own .git must not inherit an enclosing repository"
    );
}

#[test]
fn linked_worktree_is_read_by_the_fixed_argument_git_lookup() {
    let parent = tempfile::tempdir().expect("temporary parent");
    let repository = parent.path().join("repository");
    fs::create_dir(&repository).expect("create repository");
    if !initialize_git(&repository) {
        eprintln!("git context fixture skipped because git is unavailable");
        return;
    }
    let worktree = parent.path().join("worktree");
    if !run_git(
        &repository,
        &[
            "worktree",
            "add",
            worktree.to_str().expect("worktree path"),
            "-b",
            "linked",
        ],
    ) {
        eprintln!("worktree fixture skipped because git worktree creation failed");
        return;
    }
    let context = GitContextService::read(&worktree);
    assert_eq!(context.status, GitContextStatus::Available);
    assert_eq!(context.branch.as_deref(), Some("linked"));
    assert!(context.head.is_some());
}
