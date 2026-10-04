import {
  type Body,
  type BuildBlocker,
  type BuildPreview,
  type Cadence,
  type Credits,
  type EligibilityBlocker,
  type EngineSpec,
  type FleetShip,
  type Line,
  type LineCard,
  type LineEligibility,
  type PayloadSpec,
  type Route,
  type ShipState,
  type ShipView,
  type SimSpeed,
  type WorldSnapshot,
  commands,
} from "@/bindings";
import { type UnlistenFn, listen } from "@tauri-apps/api/event";

export type {
  Body,
  BuildBlocker,
  BuildPreview,
  Credits,
  EligibilityBlocker,
  EngineSpec,
  FleetShip,
  Line,
  LineCard,
  LineEligibility,
  PayloadSpec,
  Route,
  ShipState,
  ShipView,
  Cadence,
  SimSpeed,
  WorldSnapshot,
};

/** Backend event carrying the latest published world (ENG-014). */
const WORLD_UPDATED = "world-updated";

async function unwrap<T>(
  result: { status: "ok"; data: T } | { status: "error"; error: unknown },
): Promise<T> {
  if (result.status === "ok") return result.data;
  // `error` is a plain string for the read/speed commands and a typed
  // `{ code }` object for the logistics/fleet mutations — surface either.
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

/**
 * Subscribe to the backend world stream. The looper publishes the full
 * resulting world after every applied tick/mutation (ENG-014); this is the
 * single source of world updates after the initial snapshot. Resolves to the
 * unlisten handle.
 */
export function onWorldUpdated(handler: (world: WorldSnapshot) => void): Promise<UnlistenFn> {
  return listen<WorldSnapshot>(WORLD_UPDATED, (event) => handler(event.payload));
}

/** Mutations acknowledge success; the resulting world arrives via the stream. */
export async function assignShipToLine(shipId: string, lineId: string): Promise<void> {
  await commands.assignShipToLine(shipId, lineId).then(unwrap);
}

export async function unassignShip(shipId: string): Promise<void> {
  await commands.unassignShip(shipId).then(unwrap);
}

export async function buildShip(engineId: string, payloadId: string): Promise<void> {
  await commands.buildShip(engineId, payloadId).then(unwrap);
}

export async function scrapShip(shipId: string): Promise<void> {
  await commands.scrapShip(shipId).then(unwrap);
}

/**
 * Select the simulation speed; the scheduler retunes its cadence (ENG-030).
 * Resolves with the cadence the world now runs at (ENG-032), which is the
 * backend's answer — pause, for instance, while a ship is being composed.
 */
export function setSimSpeed(speed: SimSpeed): Promise<Cadence> {
  return commands.setSimSpeed(speed).then(unwrap);
}

/** Tell the backend a ship is being composed: it pauses the world (SHB-064). */
export function beginBuild(): Promise<Cadence> {
  return commands.beginBuild().then(unwrap);
}

/**
 * Tell the backend no build view is open: it restores the speed (SHB-065).
 * Also sent when the main view starts (SHB-068), which is how it learns the speed.
 */
export function endBuild(): Promise<Cadence> {
  return commands.endBuild().then(unwrap);
}

export function previewBuild(engineId: string, payloadId: string): Promise<BuildPreview> {
  return commands.previewBuild(engineId, payloadId).then(unwrap);
}
