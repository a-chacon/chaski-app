//! Update checks run here, on a timer, instead of in the webview: the window can stay hidden in
//! the tray for days, and checking on focus sent several requests to GitHub at every launch.
//! The webview only hears about an update through `UPDATE_AVAILABLE_EVENT` and asks the user.

use serde::Serialize;
use tauri::{command, AppHandle};

#[cfg(desktop)]
use std::time::Duration;
#[cfg(desktop)]
use tauri::{Emitter, Manager};
#[cfg(desktop)]
use tauri_plugin_updater::{Update, UpdaterExt};
#[cfg(desktop)]
use tokio::sync::Mutex;

#[cfg(desktop)]
pub const UPDATE_AVAILABLE_EVENT: &str = "updater://update-available";

/// Wait after a login-item start, so the first check doesn't add to the load of a booting system.
#[cfg(desktop)]
const AUTOSTART_DELAY: Duration = Duration::from_secs(60 * 60);
/// Wait after a start by the user, plus up to `STARTUP_JITTER_SECS`.
#[cfg(desktop)]
const STARTUP_DELAY: Duration = Duration::from_secs(60);
#[cfg(desktop)]
const STARTUP_JITTER_SECS: u64 = 120;
#[cfg(desktop)]
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
}

/// The newest update found by the loop, and its package once the user asked to download it.
#[cfg(desktop)]
#[derive(Default)]
pub struct PendingUpdate {
    update: Mutex<Option<Update>>,
    package: Mutex<Option<Vec<u8>>>,
}

#[cfg(desktop)]
fn info(update: &Update) -> UpdateInfo {
    UpdateInfo {
        version: update.version.clone(),
        current_version: update.current_version.clone(),
    }
}

#[cfg(desktop)]
fn startup_delay(autostarted: bool) -> Duration {
    if autostarted {
        return AUTOSTART_DELAY;
    }
    // Enough to spread checks apart; not worth a dependency on `rand`.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    STARTUP_DELAY + Duration::from_secs(nanos % STARTUP_JITTER_SECS)
}

/// Checks once after a startup delay, then every `CHECK_INTERVAL` while the app runs.
#[cfg(desktop)]
pub fn spawn_update_check_loop(app: AppHandle, autostarted: bool) {
    app.manage(PendingUpdate::default());

    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(startup_delay(autostarted)).await;
        loop {
            check_once(&app).await;
            tokio::time::sleep(CHECK_INTERVAL).await;
        }
    });
}

#[cfg(desktop)]
async fn check_once(app: &AppHandle) {
    let checked = match app.updater() {
        Ok(updater) => updater.check().await,
        Err(e) => Err(e),
    };
    let update = match checked {
        Ok(Some(update)) => update,
        Ok(None) => return,
        Err(e) => {
            log::warn!(target: "chaski:updater", "Update check failed: {}", e);
            return;
        }
    };

    let pending = app.state::<PendingUpdate>();
    let mut current = pending.update.lock().await;
    // The user already heard about this version: don't ask again every interval.
    if current.as_ref().map(|u| &u.version) == Some(&update.version) {
        return;
    }
    let info = info(&update);
    *current = Some(update);
    *pending.package.lock().await = None;
    drop(current);

    log::info!(target: "chaski:updater", "Update {} available", info.version);
    let _ = app.emit(UPDATE_AVAILABLE_EVENT, info);
}

/// The update found by the last check, if any. Doesn't contact the server.
#[command]
pub async fn pending_update(app: AppHandle) -> Option<UpdateInfo> {
    #[cfg(desktop)]
    {
        let pending = app.try_state::<PendingUpdate>()?;
        let update = pending.update.lock().await;
        update.as_ref().map(info)
    }
    #[cfg(not(desktop))]
    {
        let _ = app;
        None
    }
}

/// Downloads the pending update and keeps the package until `install_update`.
#[command]
pub async fn download_update(app: AppHandle) -> Result<(), String> {
    #[cfg(desktop)]
    {
        let pending = app
            .try_state::<PendingUpdate>()
            .ok_or("Updates are not checked in this build")?;
        let update = pending
            .update
            .lock()
            .await
            .clone()
            .ok_or("No update is pending")?;
        let package = update
            .download(|_, _| {}, || {})
            .await
            .map_err(|e| e.to_string())?;
        *pending.package.lock().await = Some(package);
        Ok(())
    }
    #[cfg(not(desktop))]
    {
        let _ = app;
        Err("Updates are not supported on this platform".into())
    }
}

/// Installs the downloaded update and restarts the app. On Windows the installer restarts it.
#[command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    #[cfg(desktop)]
    {
        let pending = app
            .try_state::<PendingUpdate>()
            .ok_or("Updates are not checked in this build")?;
        let update = pending
            .update
            .lock()
            .await
            .clone()
            .ok_or("No update is pending")?;
        let package = pending
            .package
            .lock()
            .await
            .take()
            .ok_or("The update has not been downloaded")?;
        update.install(package).map_err(|e| e.to_string())?;
        app.restart();
    }
    #[cfg(not(desktop))]
    {
        let _ = app;
        Err("Updates are not supported on this platform".into())
    }
}
