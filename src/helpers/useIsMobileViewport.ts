import { useEffect, useState } from "react";

const MOBILE_MAX_WIDTH = 768;

const check = () =>
  typeof window !== "undefined" && window.innerWidth < MOBILE_MAX_WIDTH;

export function useIsMobileViewport(): boolean {
  const [isMobile, setIsMobile] = useState(check);

  useEffect(() => {
    const update = () => setIsMobile(check());
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, []);

  return isMobile;
}
