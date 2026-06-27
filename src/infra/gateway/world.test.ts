import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/bindings", () => ({
  commands: {
    getWorldSnapshot: vi.fn(),
    assignShipToLine: vi.fn(),
    unassignShip: vi.fn(),
    advanceTick: vi.fn(),
  },
}));

import type { WorldSnapshot } from "@/bindings";
import { commands } from "@/bindings";
import * as gateway from "./world";

function makeSnapshot(overrides: Partial<WorldSnapshot> = {}): WorldSnapshot {
  return {
    tick: 0,
    credits: 0,
    bodies: [],
    routes: [],
    ships: [],
    lines: [{ id: "line-alpha", name: "Alpha Loop", route_ids: ["r1", "r2"] }],
    line_eligibilities: [{ line_id: "line-alpha", eligible: true, blocker: null }],
    engine_catalog: [],
    payload_catalog: [],
    ...overrides,
  };
}

describe("world gateway", () => {
  beforeEach(() => vi.clearAllMocks());

  // ── assignShipToLine ──────────────────────────────────────────────────────

  it("assignShipToLine resolves with the snapshot on ok result", async () => {
    const snapshot = makeSnapshot({ tick: 3 });
    vi.mocked(commands.assignShipToLine).mockResolvedValue({
      status: "ok",
      data: snapshot,
    });

    const result = await gateway.assignShipToLine("ship1", "line-alpha");

    expect(result).toEqual(snapshot);
    expect(commands.assignShipToLine).toHaveBeenCalledWith("ship1", "line-alpha");
  });

  it("assignShipToLine throws on ShipNotFound error result", async () => {
    vi.mocked(commands.assignShipToLine).mockResolvedValue({
      status: "error",
      error: { code: "ShipNotFound", ship_id: "ship1" },
    });

    await expect(gateway.assignShipToLine("ship1", "line-alpha")).rejects.toThrow();
  });

  it("assignShipToLine throws on LineNotFound error result", async () => {
    vi.mocked(commands.assignShipToLine).mockResolvedValue({
      status: "error",
      error: { code: "LineNotFound", line_id: "line-alpha" },
    });

    await expect(gateway.assignShipToLine("ship1", "line-alpha")).rejects.toThrow();
  });

  it("assignShipToLine throws on ShipBusy error result", async () => {
    vi.mocked(commands.assignShipToLine).mockResolvedValue({
      status: "error",
      error: { code: "ShipBusy" },
    });

    await expect(gateway.assignShipToLine("ship1", "line-alpha")).rejects.toThrow();
  });

  it("assignShipToLine throws on ShipNotAtLineStop error result", async () => {
    vi.mocked(commands.assignShipToLine).mockResolvedValue({
      status: "error",
      error: { code: "ShipNotAtLineStop", ship_body_id: "earth" },
    });

    await expect(gateway.assignShipToLine("ship1", "line-alpha")).rejects.toThrow();
  });

  it("assignShipToLine throws on TierTooLow error result", async () => {
    vi.mocked(commands.assignShipToLine).mockResolvedValue({
      status: "error",
      error: { code: "TierTooLow", ship_class: "ferry", required_tier: "freighter" },
    });

    await expect(gateway.assignShipToLine("ship1", "line-alpha")).rejects.toThrow();
  });

  // ── unassignShip ─────────────────────────────────────────────────────────

  it("unassignShip resolves with the snapshot on ok result", async () => {
    const snapshot = makeSnapshot({ tick: 5 });
    vi.mocked(commands.unassignShip).mockResolvedValue({
      status: "ok",
      data: snapshot,
    });

    const result = await gateway.unassignShip("ship1");

    expect(result).toEqual(snapshot);
    expect(commands.unassignShip).toHaveBeenCalledWith("ship1");
  });

  it("unassignShip throws on ShipNotFound error result", async () => {
    vi.mocked(commands.unassignShip).mockResolvedValue({
      status: "error",
      error: { code: "ShipNotFound", ship_id: "ship1" },
    });

    await expect(gateway.unassignShip("ship1")).rejects.toThrow();
  });

  it("unassignShip throws on ShipNotAssigned error result", async () => {
    vi.mocked(commands.unassignShip).mockResolvedValue({
      status: "error",
      error: { code: "ShipNotAssigned", ship_id: "ship1" },
    });

    await expect(gateway.unassignShip("ship1")).rejects.toThrow();
  });
});
