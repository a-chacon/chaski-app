import { useEffect, useRef, useState } from "react";

interface Options {
  scrollerId: string;
  threshold?: number;
  maxPull?: number;
  onPullDown?: () => void;
  onPullUp?: () => void;
  disabled?: boolean;
}

/**
 * Touch pull-down (at top) / pull-up (at bottom) gestures on a scroll container.
 * Returns the current pull distance in px for each direction.
 */
export function usePullActions({
  scrollerId,
  threshold = 80,
  maxPull = 120,
  onPullDown,
  onPullUp,
  disabled,
}: Options) {
  const [down, setDown] = useState(0);
  const [up, setUp] = useState(0);
  const handlers = useRef({ onPullDown, onPullUp });
  handlers.current = { onPullDown, onPullUp };

  useEffect(() => {
    const el = document.getElementById(scrollerId);
    if (!el || disabled) return;

    let startY = 0;
    let mode: "down" | "up" | null = null;
    let current = 0;

    const reset = () => {
      mode = null;
      current = 0;
      setDown(0);
      setUp(0);
    };

    const onStart = (e: TouchEvent) => {
      startY = e.touches[0].clientY;
      mode = null;
      current = 0;
    };

    const onMove = (e: TouchEvent) => {
      const dy = e.touches[0].clientY - startY;
      if (!mode) {
        const atTop = el.scrollTop <= 0;
        const atBottom = el.scrollTop + el.clientHeight >= el.scrollHeight - 2;
        if (dy > 0 && atTop) mode = "down";
        else if (dy < 0 && atBottom) mode = "up";
        else return;
        startY = e.touches[0].clientY;
        return;
      }
      const dist = Math.min(maxPull, Math.max(0, (mode === "down" ? dy : -dy) * 0.5));
      current = dist;
      if (mode === "down") setDown(dist);
      else setUp(dist);
    };

    const onEnd = () => {
      if (mode && current >= threshold) {
        if (mode === "down") handlers.current.onPullDown?.();
        else handlers.current.onPullUp?.();
      }
      reset();
    };

    el.addEventListener("touchstart", onStart, { passive: true });
    el.addEventListener("touchmove", onMove, { passive: true });
    el.addEventListener("touchend", onEnd);
    el.addEventListener("touchcancel", reset);
    return () => {
      el.removeEventListener("touchstart", onStart);
      el.removeEventListener("touchmove", onMove);
      el.removeEventListener("touchend", onEnd);
      el.removeEventListener("touchcancel", reset);
    };
  }, [scrollerId, threshold, maxPull, disabled]);

  return { down, up, threshold };
}
