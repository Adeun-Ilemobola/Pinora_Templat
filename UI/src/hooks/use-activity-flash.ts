import { useEffect, useRef, useState } from "react";

/** Triggers a brief visual pulse whenever `signal` changes (e.g. physical button press or RFID scan). */
export function useActivityFlash(signal: unknown, durationMs = 400): boolean {
  const [active, setActive] = useState(false);
  const previous = useRef(signal);

  useEffect(() => {
    if (signal === previous.current) return;
    previous.current = signal;
    setActive(true);
    const timer = window.setTimeout(() => setActive(false), durationMs);
    return () => window.clearTimeout(timer);
  }, [signal, durationMs]);

  return active;
}
