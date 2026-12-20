import { check, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { platform } from '@tauri-apps/plugin-os';
import { ask, message } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import i18n from '../i18n';

const RELEASES_URL = "https://github.com/a-chacon/chaski-app/releases/latest";
const CHECK_INTERVAL_MS = 6 * 60 * 60 * 1000;

let lastCheck = 0;
let running = false;
/** Version the user already answered the prompt for; not offered again until the next launch. */
let answeredVersion: string | null = null;

/** Linux packages other than the AppImage are updated by the user, not by the app. */
const needsManualUpdate = async () =>
  platform() === 'linux' && (await invoke<string>("get_env", { name: "APPIMAGE" })) === '';

const offerUpdate = async (update: Update) => {
  const t = i18n.getFixedT(null, 'alerts');
  const versions = { version: update.version, current: update.currentVersion };
  const title = t('update.title');

  const manual = await needsManualUpdate();
  const accepted = await ask(t(manual ? 'update.manual' : 'update.available', versions), {
    title,
    kind: 'info',
    okLabel: t(manual ? 'update.openReleases' : 'update.download'),
    cancelLabel: t('update.later'),
  });
  answeredVersion = update.version;
  if (!accepted) return;
  if (manual) return openUrl(RELEASES_URL);

  // From here on the user asked for the update, so a failure has to be reported.
  try {
    await update.download();

    const restart = await ask(t('update.ready', versions), {
      title,
      kind: 'info',
      okLabel: t('update.restart'),
      cancelLabel: t('update.later'),
    });
    if (!restart) return;

    // On Windows the app exits here and the installer starts it again.
    await update.install();
    await relaunch();
  } catch (error) {
    await message(t('update.failed', { error: String(error) }), { title, kind: 'error' });
  }
};

/** Checks for a new version at most once per interval. Silent unless there is one. */
const checkForUpdates = async () => {
  if (running || Date.now() - lastCheck < CHECK_INTERVAL_MS) return;
  running = true;

  try {
    // The prompt would bring a window hidden in the tray back up: wait until the user opens it.
    if (!(await getCurrentWindow().isVisible())) return;
    lastCheck = Date.now();

    if (await invoke<boolean>("is_flatpak")) return;

    const update = await check();
    if (!update) return;
    try {
      if (update.version !== answeredVersion) await offerUpdate(update);
    } finally {
      // Frees the downloaded package, which stays in memory otherwise.
      await update.close();
    }
  } catch (error) {
    console.error("Update check failed:", error);
  } finally {
    running = false;
  }
};

export default checkForUpdates;
