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
  type MarketRow,
  type MarketView,
  type PayloadSpec,
  type Route,
  type SaveGameError,
  type SaveSlot,
  type ShipState,
  type ShipView,
  type SimSpeed,
  type TickWorldError,
  type WorldSnapshot,
  commands,
} from "@/bindings";
import { type UnlistenFn, listen } from "@tauri-apps/api/event";
import { CommandRefused } from "./refusal";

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
  MarketRow,
  MarketView,
  PayloadSpec,
  Route,
  SaveSlot,
  ShipState,
  ShipView,
  Cadence,
  SimSpeed,
  WorldSnapshot,
};

/** Backend event carrying the latest published world (ENG-014). */
const WORLD_UPDATED = "world-updated";

/** Every command fails with a typed error; it is thrown as it is (F27). */
async function unwrap<T>(
  result: { status: "ok"; data: T } | { status: "error"; error: TickWorldError | SaveGameError },
): Promise<T> {
  if (result.status === "ok") return result.data;
  throw new CommandRefused(result.error);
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

/** Save the game to its slot (SAV-010); resolves with what the slot now holds. */
export function saveGame(): Promise<SaveSlot> {
  return commands.saveGame().then(unwrap);
}

/** What the save slot holds (SAV-030). */
export function getSaveSlot(): Promise<SaveSlot> {
  return commands.getSaveSlot().then(unwrap);
}

/**
 * Replace the running game with the saved one (SAV-020); resolves with the
 * cadence the loaded world runs at — paused.
 */
export function loadGame(): Promise<Cadence> {
  return commands.loadGame().then(unwrap);
}
