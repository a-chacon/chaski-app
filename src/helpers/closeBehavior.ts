import { getCurrentWindow } from "@tauri-apps/api/window";

const KEY = "CLOSE_TO_TRAY";

export function getCloseToTray(): boolean {
  return localStorage.getItem(KEY) !== "false";
}

export function setCloseToTray(value: boolean) {
  localStorage.setItem(KEY, value.toString());
}

export async function closeWindow() {
  const win = getCurrentWindow();
  if (getCloseToTray()) {
    await win.hide();
  } else {
    await win.destroy();
  }
}
