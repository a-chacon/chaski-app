import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/**
 * Tracks the startup sync (local scrape / GReader) running in the backend.
 * `onFinished` is called each time a sync finishes so the caller can reload its entries.
 */
export const useSyncStatus = (onFinished: () => void) => {
  const [isSyncing, setIsSyncing] = useState(false);
  const callbackRef = useRef(onFinished);
  callbackRef.current = onFinished;

  useEffect(() => {
    let disposed = false;
    const unlisteners: Array<() => void> = [];

    const setup = async () => {
      // Sync may have started before this component mounted.
      invoke<boolean>("is_syncing")
        .then((running) => !disposed && setIsSyncing(running))
        .catch(() => {});

      const started = await listen("sync://started", () => setIsSyncing(true));
      const finished = await listen("sync://finished", () => {
        invoke<boolean>("is_syncing")
          .then((running) => setIsSyncing(running))
          .catch(() => setIsSyncing(false));
        callbackRef.current();
      });

      if (disposed) {
        started();
        finished();
      } else {
        unlisteners.push(started, finished);
      }
    };

    setup();

    return () => {
      disposed = true;
      unlisteners.forEach((u) => u());
    };
  }, []);

  return isSyncing;
};
