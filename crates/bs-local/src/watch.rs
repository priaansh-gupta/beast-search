//! Live filesystem watcher powered by `notify`.

use crate::error::{LocalError, Result};
use crate::security::{SecurityPolicy, is_sensitive_path};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::sync::mpsc;

/// Normalized filesystem change event kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WatchEventKind {
    /// One or more files or directories were created.
    Created,
    /// One or more files or directories were modified.
    Modified,
    /// One or more files or directories were removed.
    Removed,
    /// Other or platform-specific filesystem event.
    Other,
}

/// Filtered filesystem event emitted by [`LocalWatcher`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchEvent {
    /// Event classification.
    pub kind: WatchEventKind,
    /// Non-sensitive paths affected by this event.
    pub paths: Vec<PathBuf>,
}

/// Live filesystem watcher that enforces [`SecurityPolicy`] and filters out
/// sensitive paths before emitting events.
pub struct LocalWatcher {
    _watcher: RecommendedWatcher,
}

impl LocalWatcher {
    /// Start watching `roots` (each validated against `policy`) and return the
    /// watcher handle alongside an async receiver of filtered [`WatchEvent`]s.
    pub fn watch_roots(
        roots: &[PathBuf],
        policy: &SecurityPolicy,
    ) -> Result<(Self, mpsc::UnboundedReceiver<WatchEvent>)> {
        let mut validated = Vec::with_capacity(roots.len());
        for root in roots {
            validated.push(policy.validate_root(root)?);
        }

        let (tx, rx) = mpsc::unbounded_channel();
        let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(event) = res {
                let paths: Vec<PathBuf> = event
                    .paths
                    .into_iter()
                    .filter(|p| !is_sensitive_path(p))
                    .collect();
                if paths.is_empty() {
                    return;
                }
                let kind = match event.kind {
                    EventKind::Create(_) => WatchEventKind::Created,
                    EventKind::Modify(_) => WatchEventKind::Modified,
                    EventKind::Remove(_) => WatchEventKind::Removed,
                    _ => WatchEventKind::Other,
                };
                let _ = tx.send(WatchEvent { kind, paths });
            }
        })
        .map_err(|e| LocalError::WatchError(e.to_string()))?;

        for root in validated {
            watcher
                .watch(&root, RecursiveMode::Recursive)
                .map_err(|e| LocalError::WatchError(e.to_string()))?;
        }

        Ok((Self { _watcher: watcher }, rx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use tokio::time::{Duration, timeout};

    #[tokio::test]
    async fn watcher_rejects_unallowed_root_and_observes_allowed_file_writes() {
        let dir = tempdir().unwrap();
        let disallowed = tempdir().unwrap();
        let policy = SecurityPolicy::new(vec![dir.path().to_path_buf()]);

        assert!(LocalWatcher::watch_roots(&[disallowed.path().to_path_buf()], &policy).is_err());

        let (_watcher, mut rx) =
            LocalWatcher::watch_roots(&[dir.path().to_path_buf()], &policy).unwrap();

        let target = dir.path().join("watched_note.txt");
        std::fs::write(&target, "hello watcher").unwrap();

        let received = timeout(Duration::from_secs(3), rx.recv()).await;
        assert!(
            matches!(received, Ok(Some(_))),
            "expected filesystem event for watched_note.txt, got {received:?}"
        );
    }
}
