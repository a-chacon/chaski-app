import { useSyncExternalStore } from "react";

const KEY = "SHOW_UNREAD_COUNT";
const EVENT = "unread-indicator-change";

export function getShowUnreadCount(): boolean {
  return localStorage.getItem(KEY) === "true";
}

export function setShowUnreadCount(value: boolean) {
  localStorage.setItem(KEY, value.toString());
  window.dispatchEvent(new Event(EVENT));
}

function subscribe(cb: () => void) {
  window.addEventListener(EVENT, cb);
  return () => window.removeEventListener(EVENT, cb);
}

export function useShowUnreadCount(): boolean {
  return useSyncExternalStore(subscribe, getShowUnreadCount);
}
