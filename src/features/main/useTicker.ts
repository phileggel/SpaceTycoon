import { logger } from "@/infra/logger";
import { useEffect, useState } from "react";

export type TickSpeed = "pause" | "slow" | "medium" | "fast";

/** Selectable speeds, in display order (pause first). */
export const TICK_SPEEDS: readonly TickSpeed[] = ["pause", "slow", "medium", "fast"];

/** Real-time delay between auto-ticks for a speed, or `null` when paused. */
export function tickIntervalMs(speed: TickSpeed): number | null {
  switch (speed) {
    case "pause":
      return null;
    case "slow":
      return 2000;
    case "medium":
      return 1000;
    case "fast":
      return 400;
  }
}

/**
 * Drives the world clock. While not paused, advances one tick every
 * `tickIntervalMs(speed)`. Uses a self-rescheduling timeout (not `setInterval`)
 * so a slow `tick` never overlaps the next fire. Starts paused — the world
 * only advances once the player picks a speed.
 */
export function useTicker(tick: () => Promise<void>) {
  const [speed, setSpeed] = useState<TickSpeed>("pause");

  useEffect(() => {
    const interval = tickIntervalMs(speed);
    if (interval === null) return;

    let cancelled = false;
    let timer: ReturnType<typeof setTimeout>;
    const loop = async () => {
      // `tick` (useMainState.run) swallows its own errors; the catch here keeps
      // the loop alive even if that contract ever changes.
      try {
        await tick();
      } catch (error) {
        logger.error("auto-tick failed", { error: String(error) });
      }
      if (!cancelled) timer = setTimeout(loop, interval);
    };
    timer = setTimeout(loop, interval);

    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [speed, tick]);

  return { speed, setSpeed };
}
