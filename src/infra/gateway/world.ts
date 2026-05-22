import {
  type Body,
  type Credits,
  type EligibilityBlocker,
  type Route,
  type RouteEligibility,
  type Ship,
  type ShipState,
  type WorldSnapshot,
  commands,
} from "@/bindings";

export type {
  Body,
  Credits,
  EligibilityBlocker,
  Route,
  RouteEligibility,
  Ship,
  ShipState,
  WorldSnapshot,
};

async function unwrap<T>(
  result: { status: "ok"; data: T } | { status: "error"; error: string },
): Promise<T> {
  if (result.status === "ok") return result.data;
  throw new Error(result.error);
}

export function getWorldSnapshot(): Promise<WorldSnapshot> {
  return commands.getWorldSnapshot().then(unwrap);
}

export function assignShipToRoute(shipId: string, routeId: string): Promise<WorldSnapshot> {
  return commands.assignShipToRoute(shipId, routeId).then(unwrap);
}

export function advanceTick(): Promise<WorldSnapshot> {
  return commands.advanceTick().then(unwrap);
}
