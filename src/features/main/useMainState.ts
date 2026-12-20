import { type Failure, WORLD_STREAM_UNAVAILABLE, failureOf } from "@/infra/gateway/refusal";
import {
  type Cadence,
  type EligibilityBlocker,
  type FleetShip,
  type MarketRow,
  type MarketView,
  type SaveSlot,
  type ShipView,
  type SimSpeed,
  type WorldSnapshot,
  assignShipToLine,
  beginBuild as beginBuildCommand,
  endBuild as endBuildCommand,
  getSaveSlot,
  getWorldSnapshot,
  loadGame,
  onWorldUpdated,
  saveGame,
  scrapShip,
  setSimSpeed,
  unassignShip,
} from "@/infra/gateway/world";
import { t } from "@/infra/i18n";
import { capabilityNames } from "@/infra/i18n/capabilities";
import { logger } from "@/infra/logger";
import { useCallback, useEffect, useRef, useState } from "react";

// Shared money formatter (F26: presentational util lives in `ui/`).
export { formatCredits } from "@/ui/format/credits";
import { formatCredits } from "@/ui/format/credits";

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

/** What the save slot holds, in words (SAV-060). */
export function saveSlotStatus(slot: SaveSlot): Failure {
  switch (slot.state.kind) {
    case "empty":
      return { key: "main.save.slot-empty" };
    case "saved":
      return { key: "main.save.slot-saved", params: { tick: slot.state.tick } };
    case "unreadable":
      return { key: "main.save.slot-unreadable" };
  }
}

/** What confirming a load will do, in words (SAV-061). */
export function loadWarning(slot: SaveSlot): Failure {
  switch (slot.state.kind) {
    case "saved":
      return { key: "main.save.confirm-saved", params: { tick: slot.state.tick } };
    case "empty":
    case "unreadable":
      return { key: "main.save.confirm-unreadable" };
  }
}

/** What a body does with the resource each tick, in words (MKT-040). */
export function marketFlow(row: MarketRow): Failure {
  switch (row.flow.kind) {
    case "produces":
      return { key: "main.market.flow-produces", params: { perTick: row.flow.per_tick } };
    case "uses":
      return { key: "main.market.flow-uses", params: { perTick: row.flow.per_tick } };
    case "none":
      return { key: "main.market.flow-none" };
  }
}

/** The arrow and its spoken name for a price that moved; nothing when it did not (MKT-040). */
export function marketTrend(row: MarketRow): { arrow: string; labelKey: string } | null {
  switch (row.trend) {
    case "up":
      return { arrow: "▲", labelKey: "main.market.trend-up" };
    case "down":
      return { arrow: "▼", labelKey: "main.market.trend-down" };
    case "steady":
      return null;
  }
}

/** The latest delivery as a sentence, when there was one (MKT-041). */
export function lastDelivery(market: MarketView): Failure | null {
  const delivery = market.last_delivery;
  if (!delivery) return null;
  return {
    key: "main.market.last-delivery",
    params: {
      shipName: delivery.ship_name,
      units: delivery.units,
      resource: market.resource_name,
      bodyName: delivery.body_name,
      boughtAt: formatCredits(delivery.bought_at),
      soldAt: formatCredits(delivery.sold_at),
      earned: formatCredits(delivery.earned),
    },
  };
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
    case "missing-capabilities":
      return "main.blocker.missing-capabilities";
  }
}

/** i18n interpolation params for a blocker's reason key. */
export function blockerParams(blocker: EligibilityBlocker): Record<string, string | number> {
  switch (blocker.kind) {
    case "ship-not-at-line-stop":
      return { bodyName: blocker.ship_body_name };
    case "missing-capabilities":
      return { capabilities: capabilityNames(blocker.missing) };
  }
}

/** Shown until the backend has answered once. */
const NO_SPEEDS: readonly SimSpeed[] = [];

// ── Hook ─────────────────────────────────────────────────────────────────

export interface MainState {
  world: WorldSnapshot | null;
  /** What last went wrong, as a key and its parameters; the view translates it (F27). */
  failure: Failure | null;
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
  /** What the save slot holds, as the backend last said; `null` before it answered. */
  saveSlot: SaveSlot | null;
  /** Save the game to its slot (SAV-010). */
  save: () => Promise<void>;
  /** Replace the running game with the saved one (SAV-020). */
  load: () => Promise<void>;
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
  const [failure, setFailure] = useState<Failure | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const [cadence, setCadence] = useState<Cadence | null>(null);
  const [saveSlot, setSaveSlot] = useState<SaveSlot | null>(null);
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
      if (alive) setFailure(WORLD_STREAM_UNAVAILABLE);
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
        if (alive) setFailure(failureOf(error));
        logger.error("sim speed unavailable", { error });
      });
    // The view shows what the slot holds and offers a load on its verdict
    // (SAV-060): ask once, then follow the answers of each save.
    getSaveSlot()
      .then((slot) => {
        if (alive) setSaveSlot(slot);
      })
      .catch((error: unknown) => {
        if (alive) setFailure(failureOf(error));
        logger.error("save slot unavailable", { error });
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
      setFailure(null);
      try {
        await action(isAlive);
      } catch (error) {
        if (isAlive()) setFailure(failureOf(error));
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
  const save = useCallback(
    () =>
      guard(async (alive) => {
        const slot = await saveGame();
        if (alive()) setSaveSlot(slot);
      }),
    [guard],
  );
  // The loaded world arrives on the stream; the answer is the cadence it runs
  // at. A refused load means the slot is not what was last shown: ask again.
  const load = useCallback(
    () =>
      showSpeed(async () => {
        try {
          return await loadGame();
        } catch (refused) {
          // The refusal is what the player is told, whatever the re-read gives.
          await getSaveSlot().then(setSaveSlot, () => {});
          throw refused;
        }
      }),
    [showSpeed],
  );
  const assignToLine = useCallback(
    (shipId: string, lineId: string) => guard(() => assignShipToLine(shipId, lineId)),
    [guard],
  );
  const unassign = useCallback((shipId: string) => guard(() => unassignShip(shipId)), [guard]);
  const scrap = useCallback((shipId: string) => guard(() => scrapShip(shipId)), [guard]);

  return {
    world,
    failure,
    isBusy,
    simSpeed: cadence?.speed ?? null,
    speeds: cadence?.speeds ?? NO_SPEEDS,
    tickPeriodMs: cadence?.tick_period_ms ?? null,
    saveSlot,
    save,
    load,
    refresh,
    setSpeed,
    beginBuild,
    endBuild,
    assignToLine,
    unassign,
    scrap,
  };
}
