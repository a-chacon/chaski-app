import { load } from "@tauri-apps/plugin-store";

const KEY = "discover-service-consent";

export type DiscoverConsent = "unset" | "granted" | "declined";

export async function getDiscoverConsent(): Promise<DiscoverConsent> {
  const store = await load("settings.json", { autoSave: true });
  const v = await store.get<{ value: boolean }>(KEY);
  if (v === undefined || v === null) return "unset";
  return v.value ? "granted" : "declined";
}

export async function setDiscoverConsent(value: boolean) {
  const store = await load("settings.json", { autoSave: true });
  await store.set(KEY, { value });
}
