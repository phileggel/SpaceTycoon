import {
  type Body,
  type Credits,
  type EligibilityBlocker,
  type Line,
  type LineEligibility,
  type Route,
  type ShipState,
  type ShipView,
  type WorldSnapshot,
  commands,
} from "@/bindings";

export type {
  Body,
  Credits,
  EligibilityBlocker,
  Line,
  LineEligibility,
  Route,
  ShipState,
  ShipView,
  WorldSnapshot,
};

async function unwrap<T>(
  result: { status: "ok"; data: T } | { status: "error"; error: unknown },
): Promise<T> {
  if (result.status === "ok") return result.data;
  // `error` is a plain string for the read/tick commands and a typed
  // `{ code }` object for the logistics mutations — surface either as a message.
  const { error } = result;
  const message =
    typeof error === "string"
      ? error
      : ((error as { code?: string } | null)?.code ?? "World command failed");
  throw new Error(message);
}

export function getWorldSnapshot(): Promise<WorldSnapshot> {
  return commands.getWorldSnapshot().then(unwrap);
}

export function assignShipToLine(shipId: string, lineId: string): Promise<WorldSnapshot> {
  return commands.assignShipToLine(shipId, lineId).then(unwrap);
}

export function unassignShip(shipId: string): Promise<WorldSnapshot> {
  return commands.unassignShip(shipId).then(unwrap);
}

export function advanceTick(): Promise<WorldSnapshot> {
  return commands.advanceTick().then(unwrap);
}
