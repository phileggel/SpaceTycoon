import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/bindings", () => ({
  commands: {
    getWorldSnapshot: vi.fn(),
    assignShipToLine: vi.fn(),
    unassignShip: vi.fn(),
    advanceTick: vi.fn(),
    buildShip: vi.fn(),
    previewBuild: vi.fn(),
    scrapShip: vi.fn(),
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

  // ── buildShip ────────────────────────────────────────────────────────────

  it("buildShip resolves with the snapshot and forwards both ids", async () => {
    const snapshot = makeSnapshot({ tick: 1 });
    vi.mocked(commands.buildShip).mockResolvedValue({ status: "ok", data: snapshot });

    const result = await gateway.buildShip("chemical-mk1", "passenger-1");

    expect(result).toEqual(snapshot);
    expect(commands.buildShip).toHaveBeenCalledWith("chemical-mk1", "passenger-1");
  });

  it("buildShip throws on InsufficientCredits error result", async () => {
    vi.mocked(commands.buildShip).mockResolvedValue({
      status: "error",
      error: { code: "InsufficientCredits", required: 570000, available: 0 },
    });

    await expect(gateway.buildShip("chemical-mk1", "passenger-1")).rejects.toThrow();
  });

  // ── previewBuild ─────────────────────────────────────────────────────────

  it("previewBuild resolves with the preview on ok result", async () => {
    const preview = {
      speed: 1,
      capacity: 10,
      build_cost: 570000,
      maintenance_per_tick: 25,
      fuel_per_leg: 200,
    };
    vi.mocked(commands.previewBuild).mockResolvedValue({ status: "ok", data: preview });

    const result = await gateway.previewBuild("chemical-mk1", "passenger-1");

    expect(result).toEqual(preview);
    expect(commands.previewBuild).toHaveBeenCalledWith("chemical-mk1", "passenger-1");
  });

  it("previewBuild throws on EngineNotFound error result", async () => {
    vi.mocked(commands.previewBuild).mockResolvedValue({
      status: "error",
      error: { code: "EngineNotFound", engine_id: "warp" },
    });

    await expect(gateway.previewBuild("warp", "passenger-1")).rejects.toThrow();
  });

  // ── scrapShip ────────────────────────────────────────────────────────────

  it("scrapShip resolves with the snapshot and forwards the id", async () => {
    const snapshot = makeSnapshot();
    vi.mocked(commands.scrapShip).mockResolvedValue({ status: "ok", data: snapshot });

    const result = await gateway.scrapShip("ship2");

    expect(result).toEqual(snapshot);
    expect(commands.scrapShip).toHaveBeenCalledWith("ship2");
  });

  it("scrapShip throws on ShipNotIdle error result", async () => {
    vi.mocked(commands.scrapShip).mockResolvedValue({
      status: "error",
      error: { code: "ShipNotIdle" },
    });

    await expect(gateway.scrapShip("ship1")).rejects.toThrow();
  });
});
