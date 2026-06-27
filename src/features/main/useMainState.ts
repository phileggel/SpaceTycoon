import {
  type EligibilityBlocker,
  type LineEligibility,
  type ShipView,
  type WorldSnapshot,
  advanceTick,
  assignShipToLine,
  getWorldSnapshot,
  scrapShip,
  unassignShip,
} from "@/infra/gateway/world";
import { t } from "@/infra/i18n";
import { logger } from "@/infra/logger";
import { useCallback, useRef, useState } from "react";

// Shared money formatter (F26: presentational util lives in `ui/`).
export { formatCredits } from "@/ui/format/credits";

// ── Pure presenters ──────────────────────────────────────────────────────
// World-derived display lookups. All rules (tier ladder, line eligibility,
// state machine) live in the BE — these never mirror them. Display
// formatting is limited to lookups + i18n.

export function bodyName(world: WorldSnapshot | null, bodyId: string): string {
  return world?.bodies.find((body) => body.id === bodyId)?.name ?? bodyId;
}

function routeName(world: WorldSnapshot | null, routeId: string): string {
  return world?.routes.find((route) => route.id === routeId)?.name ?? routeId;
}

export function lineName(world: WorldSnapshot | null, lineId: string): string {
  return world?.lines.find((line) => line.id === lineId)?.name ?? lineId;
}

export function shipStatus(world: WorldSnapshot | null, ship: ShipView): string {
  switch (ship.state.kind) {
    case "IdleAtBody":
      return t("main.ship.idle-at", { bodyName: bodyName(world, ship.state.body_id) });
    case "Loading":
      return t("main.ship.loading-at", {
        bodyName: bodyName(world, ship.state.body_id),
        routeName: routeName(world, ship.state.route_id),
      });
    case "InTransit":
      return t("main.ship.in-transit", {
        fromName: bodyName(world, ship.state.from_body_id),
        toName: bodyName(world, ship.state.to_body_id),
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
    case "ship-busy":
      return "main.blocker.ship-busy";
  }
}

/** i18n interpolation params for a blocker's reason key. */
export function blockerParams(
  world: WorldSnapshot | null,
  blocker: EligibilityBlocker,
): Record<string, string | number> {
  switch (blocker.kind) {
    case "ship-not-at-line-stop":
      return { bodyName: bodyName(world, blocker.ship_body_id) };
    case "tier-too-low":
      return { tier: blocker.required_tier };
    case "ship-busy":
      return {};
  }
}

export function eligibilityFor(
  world: WorldSnapshot | null,
  lineId: string,
): LineEligibility | undefined {
  return world?.line_eligibilities.find((elig) => elig.line_id === lineId);
}

// ── Hook ─────────────────────────────────────────────────────────────────

export interface MainState {
  world: WorldSnapshot | null;
  errorMessage: string | null;
  isBusy: boolean;
  /** `isAlive` lets a mount effect cancel state writes after unmount (F20). */
  refresh: (isAlive?: () => boolean) => Promise<void>;
  tick: () => Promise<void>;
  assignToLine: (shipId: string, lineId: string) => Promise<void>;
  unassign: (shipId: string) => Promise<void>;
  scrap: (shipId: string) => Promise<void>;
  /** Apply a snapshot returned by a sibling action (e.g. the builder). */
  applySnapshot: (snapshot: WorldSnapshot) => void;
}

/**
 * Reactive viewmodel for the main game page. Holds the latest world
 * snapshot, busy + error state, and exposes thin actions over the gateway.
 */
export function useMainState(): MainState {
  const [world, setWorld] = useState<WorldSnapshot | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  // Re-entrancy guard: drops a command (e.g. an auto-tick) that fires while
  // another is in flight, so concurrent calls can't race on the snapshot.
  const isRunningRef = useRef(false);

  const run = useCallback(
    async (command: () => Promise<WorldSnapshot>, isAlive: () => boolean = () => true) => {
      if (isRunningRef.current) return;
      isRunningRef.current = true;
      setIsBusy(true);
      setErrorMessage(null);
      try {
        const next = await command();
        if (isAlive()) setWorld(next);
      } catch (error) {
        if (isAlive()) {
          setErrorMessage(error instanceof Error ? error.message : "World command failed");
        }
        logger.error("world command failed", { error });
      } finally {
        isRunningRef.current = false;
        if (isAlive()) setIsBusy(false);
      }
    },
    [],
  );

  const refresh = useCallback((isAlive?: () => boolean) => run(getWorldSnapshot, isAlive), [run]);
  const tick = useCallback(() => run(advanceTick), [run]);
  const assignToLine = useCallback(
    (shipId: string, lineId: string) => run(() => assignShipToLine(shipId, lineId)),
    [run],
  );
  const unassign = useCallback((shipId: string) => run(() => unassignShip(shipId)), [run]);
  const scrap = useCallback((shipId: string) => run(() => scrapShip(shipId)), [run]);
  const applySnapshot = useCallback((snapshot: WorldSnapshot) => setWorld(snapshot), []);

  return {
    world,
    errorMessage,
    isBusy,
    refresh,
    tick,
    assignToLine,
    unassign,
    scrap,
    applySnapshot,
  };
}
