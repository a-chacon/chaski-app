import { useEffect } from "react";

const WHEEL_THRESHOLD = 120;
const TOUCH_THRESHOLD = 80;
const COOLDOWN_MS = 600;

function insideHorizontalScroller(target: EventTarget | null): boolean {
  let el = target instanceof HTMLElement ? target : null;
  while (el) {
    if (el.scrollWidth > el.clientWidth) {
      const ox = getComputedStyle(el).overflowX;
      if (ox === "auto" || ox === "scroll") return true;
    }
    el = el.parentElement;
  }
  return false;
}

/** Back/forward navigation via trackpad two-finger swipe and touch swipe. */
export function useSwipeNavigation() {
  useEffect(() => {
    let locked = false;
    const lock = () => {
      locked = true;
      setTimeout(() => (locked = false), COOLDOWN_MS);
    };

    // Trackpad
    let acc = 0;
    let resetTimer: number | undefined;
    const onWheel = (e: WheelEvent) => {
      if (locked) return;
      if (Math.abs(e.deltaX) < Math.abs(e.deltaY) * 2) return;
      if (insideHorizontalScroller(e.target)) return;
      acc += e.deltaX;
      clearTimeout(resetTimer);
      resetTimer = window.setTimeout(() => (acc = 0), 150);
      if (acc <= -WHEEL_THRESHOLD) {
        acc = 0;
        lock();
        window.history.back();
      } else if (acc >= WHEEL_THRESHOLD) {
        acc = 0;
        lock();
        window.history.forward();
      }
    };

    // Touch
    let startX = 0;
    let startY = 0;
    let tracking = false;
    const onTouchStart = (e: TouchEvent) => {
      if (e.touches.length !== 1 || insideHorizontalScroller(e.target)) {
        tracking = false;
        return;
      }
      tracking = true;
      startX = e.touches[0].clientX;
      startY = e.touches[0].clientY;
    };
    const onTouchEnd = (e: TouchEvent) => {
      if (!tracking || locked) return;
      tracking = false;
      const t = e.changedTouches[0];
      const dx = t.clientX - startX;
      const dy = t.clientY - startY;
      if (Math.abs(dx) < TOUCH_THRESHOLD || Math.abs(dx) < Math.abs(dy) * 2) return;
      lock();
      if (dx > 0) window.history.back();
      else window.history.forward();
    };

    window.addEventListener("wheel", onWheel, { passive: true });
    window.addEventListener("touchstart", onTouchStart, { passive: true });
    window.addEventListener("touchend", onTouchEnd, { passive: true });
    return () => {
      clearTimeout(resetTimer);
      window.removeEventListener("wheel", onWheel);
      window.removeEventListener("touchstart", onTouchStart);
      window.removeEventListener("touchend", onTouchEnd);
    };
  }, []);
}
