import type { SaveGameError, TickWorldError } from "@/bindings";
import { capabilityNames } from "@/infra/i18n/capabilities";
import { formatCredits } from "@/ui/format/credits";

/** Every typed error a command can be refused with. */
export type Refusal = TickWorldError | SaveGameError;

/** A command the backend refused: the typed error travels with the throw (F27). */
export class CommandRefused extends Error {
  constructor(readonly refusal: Refusal) {
    super(refusal.code);
    this.name = "CommandRefused";
  }
}

/** What to tell the player: an i18n key and its parameters. */
export interface Failure {
  key: string;
  params?: Record<string, string | number>;
}

/** Shown when what failed is not a refusal the backend typed. */
const UNEXPECTED: Failure = { key: "error.unknown" };

/** Shown when the world stream could not be subscribed to. */
export const WORLD_STREAM_UNAVAILABLE: Failure = { key: "error.world-stream-unavailable" };

/** Pure presenter: a typed refusal → the sentence to show (F27). */
export function refusalFailure(refusal: Refusal): Failure {
  switch (refusal.code) {
    case "EngineNotFound":
      return { key: "error.engine-not-found" };
    case "PayloadNotFound":
      return { key: "error.payload-not-found" };
    case "InsufficientCredits":
      return {
        key: "error.insufficient-credits",
        params: {
          required: formatCredits(refusal.required),
          available: formatCredits(refusal.available),
        },
      };
    case "ShipNotFound":
      return { key: "error.ship-not-found" };
    case "ShipNotIdle":
      return { key: "error.ship-not-idle" };
    case "LineNotFound":
      return { key: "error.line-not-found" };
    case "ShipBusy":
      return { key: "error.ship-busy" };
    case "ShipNotAtLineStop":
      return { key: "error.ship-not-at-line-stop", params: { bodyName: refusal.ship_body_name } };
    case "MissingCapabilities":
      return {
        key: "error.missing-capabilities",
        params: { capabilities: capabilityNames(refusal.missing) },
      };
    case "ShipNotAssigned":
      return { key: "error.ship-not-assigned" };
    case "NoSavedGame":
      return { key: "error.no-saved-game" };
    case "SaveUnreadable":
    case "SaveVersionUnknown":
      return { key: "error.save-unreadable" };
    case "SaveFailed":
      return { key: "error.save-failed" };
    case "UnknownError":
      return UNEXPECTED;
  }
}

/** Anything a gateway call threw → the sentence to show. */
export function failureOf(error: unknown): Failure {
  return error instanceof CommandRefused ? refusalFailure(error.refusal) : UNEXPECTED;
}
