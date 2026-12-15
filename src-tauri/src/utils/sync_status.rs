use std::sync::atomic::{AtomicUsize, Ordering};
use tauri::Emitter;

pub const SYNC_STARTED_EVENT: &str = "sync://started";
pub const SYNC_FINISHED_EVENT: &str = "sync://finished";

static RUNNING: AtomicUsize = AtomicUsize::new(0);

/// True while any startup sync (local scrape or GReader) is in progress.
pub fn is_syncing() -> bool {
    RUNNING.load(Ordering::SeqCst) > 0
}

pub fn begin(app_handle: &tauri::AppHandle) {
    RUNNING.fetch_add(1, Ordering::SeqCst);
    if let Err(err) = app_handle.emit(SYNC_STARTED_EVENT, ()) {
        log::warn!(target: "chaski:sync", "Failed to emit sync started event: {err:?}");
    }
}

pub fn end(app_handle: &tauri::AppHandle) {
    let _ = RUNNING.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
        Some(n.saturating_sub(1))
    });
    if let Err(err) = app_handle.emit(SYNC_FINISHED_EVENT, ()) {
        log::warn!(target: "chaski:sync", "Failed to emit sync finished event: {err:?}");
    }
}
