import { t } from "@/infra/i18n";
import { describe, expect, it } from "vitest";
import { CommandRefused, type Refusal, failureOf, refusalFailure } from "./refusal";

/** The sentence a refusal ends up as on screen. */
function sentence(refusal: Refusal): string {
  const { key, params } = refusalFailure(refusal);
  return t(key, params);
}

describe("refusalFailure", () => {
  // DEBT-005: one sentence per code the backend can refuse with, as the owner worded them.
  it.each<[Refusal, string]>([
    [{ code: "EngineNotFound", engine_id: "warp" }, "This engine is no longer available."],
    [{ code: "PayloadNotFound", payload_id: "x" }, "This payload is no longer available."],
    [
      { code: "InsufficientCredits", required: 570000, available: 120000 },
      "Not enough credits: $570,000 needed, $120,000 available.",
    ],
    [{ code: "ShipNotFound", ship_id: "ship9" }, "This ship no longer exists."],
    [{ code: "ShipNotIdle" }, "Only an idle ship can be scrapped."],
    [{ code: "LineNotFound", line_id: "x" }, "This line no longer exists."],
    [{ code: "ShipBusy" }, "The ship is busy. It can take a line once it is idle."],
    [
      { code: "ShipNotAtLineStop", ship_body_id: "moon", ship_body_name: "Moon" },
      "The ship is at Moon, which is not a stop on this line.",
    ],
    [
      { code: "TierTooLow", ship_class: "ferry", required_tier: "lunar" },
      "This line requires lunar class.",
    ],
    [{ code: "ShipNotAssigned", ship_id: "ship1" }, "This ship runs no line."],
    [{ code: "NoSavedGame" }, "There is no saved game. The current game is unchanged."],
    [{ code: "SaveUnreadable" }, "This saved game cannot be read. The current game is unchanged."],
    [
      { code: "SaveVersionUnknown", version: 99 },
      "This saved game cannot be read. The current game is unchanged.",
    ],
    [{ code: "SaveFailed" }, "The game could not be saved."],
    [{ code: "UnknownError" }, "Something went wrong. Restart the game."],
  ])("%j", (refusal, expected) => {
    expect(sentence(refusal)).toBe(expected);
  });
});

describe("failureOf", () => {
  it("DEBT-005: a refusal thrown by the gateway keeps its own sentence", () => {
    const thrown = new CommandRefused({ code: "ShipBusy" });
    expect(failureOf(thrown)).toEqual({ key: "error.ship-busy" });
  });

  it("DEBT-005: anything else is the unexpected-error sentence", () => {
    expect(failureOf(new Error("boom"))).toEqual({ key: "error.unknown" });
    expect(failureOf("boom")).toEqual({ key: "error.unknown" });
  });
});
