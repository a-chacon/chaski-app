import { load } from "@tauri-apps/plugin-store";
import { enable, isEnabled } from "@tauri-apps/plugin-autostart";

const KEY = "start-minimized";

/** Read by the Rust side when the app is started at login. */
export async function getStartMinimized(): Promise<boolean> {
  const store = await load("settings.json", { autoSave: true });
  const stored = await store.get<{ value: boolean }>(KEY);
  return stored?.value === true;
}

export async function setStartMinimized(value: boolean): Promise<void> {
  const store = await load("settings.json", { autoSave: true });
  await store.set(KEY, { value });
  // Login items created by older versions lack the argument that marks an automatic start.
  if (value && (await isEnabled())) await enable();
}
