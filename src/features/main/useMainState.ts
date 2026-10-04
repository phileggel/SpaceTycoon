import {
  type Cadence,
  type EligibilityBlocker,
  type FleetShip,
  type ShipView,
  type SimSpeed,
  type WorldSnapshot,
  assignShipToLine,
  beginBuild as beginBuildCommand,
  endBuild as endBuildCommand,
  getWorldSnapshot,
  onWorldUpdated,
  scrapShip,
  setSimSpeed,
  unassignShip,
} from "@/infra/gateway/world";
import { t } from "@/infra/i18n";
import { logger } from "@/infra/logger";
import { useCallback, useEffect, useRef, useState } from "react";

// Shared money formatter (F26: presentational util lives in `ui/`).
export { formatCredits } from "@/ui/format/credits";

// ── Pure presenters ──────────────────────────────────────────────────────
// Every rule and every name comes from the backend (F29): these only map what
// it sent to an i18n key and its parameters.

/** What a ship is doing, in words: the backend's activity, names included (LIN-027). */
export function shipStatus(ship: FleetShip): string {
  switch (ship.activity.kind) {
    case "idle":
      return t("main.ship.idle-at", { bodyName: ship.activity.body_name });
    case "loading":
      return t("main.ship.loading-at", {
        bodyName: ship.activity.body_name,
        routeName: ship.activity.route_name,
      });
    case "in-transit":
      return t("main.ship.in-transit", {
        fromName: ship.activity.from_name,
        toName: ship.activity.to_name,
      });
  }
}

/** Engine block label (SHB-062): brand + model + mark (proper nouns, no i18n). */
export function shipEngineLabel(ship: ShipView): string {
  return `${ship.engine.brand} ${ship.engine.model} ${ship.engine.mark}`;
}

/** Payload block label (SHB-062): localised type + size + capacity. */
export function shipPayloadLabel(ship: ShipView): string {
  return t("main.ship.payload-desc", {
    type: t(`common.payload.${ship.payload.payload_type}`),
    size: ship.payload.size,
    capacity: ship.payload.capacity,
  });
}

/** Pure presenter: blocker kind → i18n key (F27). */
export function blockerReason(blocker: EligibilityBlocker): string {
  switch (blocker.kind) {
    case "ship-not-at-line-stop":
      return "main.blocker.ship-not-at-line-stop";
    case "tier-too-low":
      return "main.blocker.tier-too-low";
  }
}

/** i18n interpolation params for a blocker's reason key. */
export function blockerParams(blocker: EligibilityBlocker): Record<string, string | number> {
  switch (blocker.kind) {
    case "ship-not-at-line-stop":
      return { bodyName: blocker.ship_body_name };
    case "tier-too-low":
      return { tier: blocker.required_tier };
  }
}

/** Shown until the backend has answered once. */
const NO_SPEEDS: readonly SimSpeed[] = [];

// ── Hook ─────────────────────────────────────────────────────────────────

export interface MainState {
  world: WorldSnapshot | null;
  errorMessage: string | null;
  isBusy: boolean;
  /**
   * The speed the backend last reported the world runs at (UI highlight).
   * `null` until it has answered once: no speed is assumed.
   */
  simSpeed: SimSpeed | null;
  /** The speeds the player can select, in the backend's order; none before it answered. */
  speeds: readonly SimSpeed[];
  /** The time between two ticks the backend last reported; `null` at pause or before it answered. */
  tickPeriodMs: number | null;
  /** `isAlive` lets a mount effect cancel state writes after unmount (F20). */
  refresh: (isAlive?: () => boolean) => Promise<void>;
  setSpeed: (speed: SimSpeed) => Promise<void>;
  /** The build view opens / closes; the backend pauses and restores the speed. */
  beginBuild: () => Promise<void>;
  endBuild: () => Promise<void>;
  assignToLine: (shipId: string, lineId: string) => Promise<void>;
  unassign: (shipId: string) => Promise<void>;
  scrap: (shipId: string) => Promise<void>;
}

/**
 * Reactive viewmodel for the main game page. Subscribes to the backend world
 * stream (the single source of world updates after the initial load — ENG-014),
 * holds busy + error state, and exposes thin intent actions over the gateway.
 */
export function useMainState(): MainState {
  const [world, setWorld] = useState<WorldSnapshot | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const [cadence, setCadence] = useState<Cadence | null>(null);
  // Speed answers can come back out of order; only the latest request's counts.
  const speedRequest = useRef(0);

  // Every applied tick/mutation publishes the resulting world; render it. If
  // the subscription itself fails, surface it rather than freezing silently on
  // the initial snapshot — and hand back a noop so cleanup is always safe.
  useEffect(() => {
    let alive = true;
    const unlisten = onWorldUpdated((next) => {
      if (alive) setWorld(next);
    }).catch((error: unknown) => {
      if (alive) {
        setErrorMessage(
          error instanceof Error ? error.message : t("main.error.world-stream-unavailable"),
        );
      }
      logger.error("world stream subscription failed", { error });
      return () => {};
    });
    // A view that has just started has no build open: say so (SHB-068 — a
    // reload during a build must not leave the world paused) and start from
    // the answer (ENG-033).
    const request = ++speedRequest.current;
    endBuildCommand()
      .then((answer) => {
        if (alive && request === speedRequest.current) setCadence(answer);
      })
      .catch((error: unknown) => {
        if (alive) {
          setErrorMessage(error instanceof Error ? error.message : t("main.error.command-failed"));
        }
        logger.error("sim speed unavailable", { error });
      });
    return () => {
      alive = false;
      void unlisten.then((off) => off());
    };
  }, []);

  // Run an intent: manage busy + error; the world itself arrives via the
  // stream, so `action` only signals success or throws.
  const guard = useCallback(
    async (
      action: (isAlive: () => boolean) => Promise<void>,
      isAlive: () => boolean = () => true,
    ) => {
      setIsBusy(true);
      setErrorMessage(null);
      try {
        await action(isAlive);
      } catch (error) {
        if (isAlive()) {
          setErrorMessage(error instanceof Error ? error.message : t("main.error.command-failed"));
        }
        logger.error("world command failed", { error });
      } finally {
        if (isAlive()) setIsBusy(false);
      }
    },
    [],
  );

  const refresh = useCallback(
    (isAlive?: () => boolean) =>
      guard(async (alive) => {
        const next = await getWorldSnapshot();
        if (alive()) setWorld(next);
      }, isAlive),
    [guard],
  );
  // Every speed shown is one the backend answered: nothing is assumed locally.
  const showSpeed = useCallback(
    (ask: () => Promise<Cadence>) =>
      guard(async (alive) => {
        const request = ++speedRequest.current;
        const answer = await ask();
        if (alive() && request === speedRequest.current) setCadence(answer);
      }),
    [guard],
  );
  const setSpeed = useCallback(
    (speed: SimSpeed) => showSpeed(() => setSimSpeed(speed)),
    [showSpeed],
  );
  const beginBuild = useCallback(() => showSpeed(beginBuildCommand), [showSpeed]);
  const endBuild = useCallback(() => showSpeed(endBuildCommand), [showSpeed]);
  const assignToLine = useCallback(
    (shipId: string, lineId: string) => guard(() => assignShipToLine(shipId, lineId)),
    [guard],
  );
  const unassign = useCallback((shipId: string) => guard(() => unassignShip(shipId)), [guard]);
  const scrap = useCallback((shipId: string) => guard(() => scrapShip(shipId)), [guard]);

  return {
    world,
    errorMessage,
    isBusy,
    simSpeed: cadence?.speed ?? null,
    speeds: cadence?.speeds ?? NO_SPEEDS,
    tickPeriodMs: cadence?.tick_period_ms ?? null,
    refresh,
    setSpeed,
    beginBuild,
    endBuild,
    assignToLine,
    unassign,
    scrap,
  };
}
