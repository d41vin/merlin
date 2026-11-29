use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::error::AppError;
use crate::filesystem::path::RegisteredRoot;
use crate::filesystem::watcher::{RootWatcher, WatchHint};

const IDLE_TIMEOUT: Duration = Duration::from_millis(500);
const DEBOUNCE_WINDOW: Duration = Duration::from_millis(400);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DocsWatchKind {
    Changed,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocsWatchEvent {
    pub project_id: String,
    pub kind: DocsWatchKind,
}

pub struct DocsWatcherService {
    session: Option<WatchSession>,
}

struct WatchSession {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Default for DocsWatcherService {
    fn default() -> Self {
        Self::new()
    }
}

impl DocsWatcherService {
    pub fn new() -> Self {
        Self { session: None }
    }

    pub fn start<F>(&mut self, project_id: &str, root: &Path, callback: F) -> Result<(), AppError>
    where
        F: Fn(DocsWatchEvent) + Send + 'static,
    {
        self.stop();
        let registered = RegisteredRoot::register(root)?;
        let watcher = RootWatcher::watch_recursive(&registered)?;
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let project_id = project_id.to_owned();
        let thread = std::thread::spawn(move || {
            run_watcher(watcher, project_id, thread_stop, callback);
        });
        self.session = Some(WatchSession {
            stop,
            thread: Some(thread),
        });
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(mut session) = self.session.take() {
            session.stop.store(true, Ordering::Relaxed);
            if let Some(thread) = session.thread.take() {
                let _ = thread.join();
            }
        }
    }
}

impl Drop for DocsWatcherService {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_watcher<F>(watcher: RootWatcher, project_id: String, stop: Arc<AtomicBool>, callback: F)
where
    F: Fn(DocsWatchEvent),
{
    loop {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        match watcher.recv_timeout(IDLE_TIMEOUT) {
            Ok(first) => {
                let mut kind = first;
                let deadline = Instant::now() + DEBOUNCE_WINDOW;
                loop {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        break;
                    }
                    match watcher.recv_timeout(remaining) {
                        Ok(next) => {
                            if next == WatchHint::WatcherError {
                                kind = WatchHint::WatcherError;
                            }
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                callback(DocsWatchEvent {
                    project_id: project_id.clone(),
                    kind: if kind == WatchHint::WatcherError {
                        DocsWatchKind::Error
                    } else {
                        DocsWatchKind::Changed
                    },
                });
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}
