import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { platform } from '@tauri-apps/plugin-os';
import { ask, message } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import i18n from '../i18n';

// The Rust side checks for updates on a timer (src-tauri/src/commands/updates.rs) and emits
// this event when it finds one. Nothing here contacts the update server.
const UPDATE_AVAILABLE_EVENT = "updater://update-available";
const RELEASES_URL = "https://github.com/a-chacon/chaski-app/releases/latest";

interface UpdateInfo {
  version: string;
  currentVersion: string;
}

let offering = false;
/** Version the user already answered the prompt for; not offered again until the next launch. */
let answeredVersion: string | null = null;

/** Linux packages other than the AppImage are updated by the user, not by the app. */
const needsManualUpdate = async () =>
  platform() === 'linux' && (await invoke<string>("get_env", { name: "APPIMAGE" })) === '';

const offerUpdate = async (update: UpdateInfo) => {
  if (offering || update.version === answeredVersion) return;
  offering = true;

  const t = i18n.getFixedT(null, 'alerts');
  const versions = { version: update.version, current: update.currentVersion };
  const title = t('update.title');

  try {
    const manual = await needsManualUpdate();
    const accepted = await ask(t(manual ? 'update.manual' : 'update.available', versions), {
      title,
      kind: 'info',
      okLabel: t(manual ? 'update.openReleases' : 'update.download'),
      cancelLabel: t('update.later'),
    });
    answeredVersion = update.version;
    if (!accepted) return;
    if (manual) return await openUrl(RELEASES_URL);

    // From here on the user asked for the update, so a failure has to be reported.
    try {
      await invoke("download_update");

      const restart = await ask(t('update.ready', versions), {
        title,
        kind: 'info',
        okLabel: t('update.restart'),
        cancelLabel: t('update.later'),
      });
      if (!restart) return;

      // Restarts the app; on Windows the installer starts it again.
      await invoke("install_update");
    } catch (error) {
      await message(t('update.failed', { error: String(error) }), { title, kind: 'error' });
    }
  } finally {
    offering = false;
  }
};

/** Asks now if the window is on screen, otherwise when the user next brings it up from the tray. */
const offerWhenVisible = async (update: UpdateInfo) => {
  const appWindow = getCurrentWindow();
  if (await appWindow.isVisible()) return offerUpdate(update);

  const unlisten = await appWindow.onFocusChanged(({ payload: focused }) => {
    if (!focused) return;
    unlisten();
    offerUpdate(update);
  });
};

/** Listens for updates found by the Rust side. Returns a function that stops listening. */
const watchForUpdates = async (): Promise<() => void> => {
  const unlisten = await listen<UpdateInfo>(UPDATE_AVAILABLE_EVENT, ({ payload }) => {
    offerWhenVisible(payload);
  });

  // In case the event was emitted before the webview started listening.
  try {
    const pending = await invoke<UpdateInfo | null>("pending_update");
    if (pending) offerWhenVisible(pending);
  } catch (error) {
    console.error("Could not read the pending update:", error);
  }

  return unlisten;
};

export default watchForUpdates;
