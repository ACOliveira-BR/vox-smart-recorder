use super::is_supported_audio;
use anyhow::Result;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;

pub fn spawn_watch_folder(folder: PathBuf, tx_new_file: mpsc::UnboundedSender<PathBuf>) -> Result<RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
        if let Ok(event) = res {
            if matches!(event.kind, EventKind::Create(_)) {
                for path in event.paths {
                    if path.is_file() && is_supported_audio(&path) {
                        let _ = tx_new_file.send(path);
                    }
                }
            }
        }
    })?;

    watcher.watch(Path::new(&folder), RecursiveMode::NonRecursive)?;
    Ok(watcher)
}
