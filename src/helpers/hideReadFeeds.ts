import { useSyncExternalStore } from "react";

const KEY = "HIDE_FEEDS_WITHOUT_UNREAD";
const EVENT = "hide-read-feeds-change";

export function getHideReadFeeds(): boolean {
  return localStorage.getItem(KEY) === "true";
}

export function setHideReadFeeds(value: boolean) {
  localStorage.setItem(KEY, value.toString());
  window.dispatchEvent(new Event(EVENT));
}

function subscribe(cb: () => void) {
  window.addEventListener(EVENT, cb);
  return () => window.removeEventListener(EVENT, cb);
}

export function useHideReadFeeds(): boolean {
  return useSyncExternalStore(subscribe, getHideReadFeeds);
}
