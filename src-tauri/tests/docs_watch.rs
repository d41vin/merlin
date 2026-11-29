use std::fs;
use std::sync::mpsc::channel;
use std::time::Duration;

use merlin::services::docs_watch::{DocsWatchKind, DocsWatcherService};

#[test]
fn watcher_emits_a_content_free_hint_for_external_changes() {
    let root = tempfile::tempdir().expect("temporary docs root");
    let (sender, receiver) = channel();
    let mut service = DocsWatcherService::new();
    service
        .start("project-id", root.path(), move |event| {
            let _ = sender.send(event);
        })
        .expect("start watcher");

    fs::write(root.path().join("guide.md"), b"# Guide\n").expect("write watched file");
    let event = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("watcher event");
    assert_eq!(event.project_id, "project-id");
    assert_eq!(event.kind, DocsWatchKind::Changed);
    service.stop();
    service.stop();
}

#[test]
fn watcher_start_replaces_an_existing_session_and_stop_is_safe() {
    let first = tempfile::tempdir().expect("first root");
    let second = tempfile::tempdir().expect("second root");
    let mut service = DocsWatcherService::new();
    service
        .start("first", first.path(), |_| {})
        .expect("start first watcher");
    service
        .start("second", second.path(), |_| {})
        .expect("replace watcher");
    service.stop();
    service.stop();
}
