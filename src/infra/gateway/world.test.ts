import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/bindings", () => ({
  commands: {
    getWorldSnapshot: vi.fn(),
    assignShipToLine: vi.fn(),
    unassignShip: vi.fn(),
    buildShip: vi.fn(),
    previewBuild: vi.fn(),
    scrapShip: vi.fn(),
    setSimSpeed: vi.fn(),
    beginBuild: vi.fn(),
    endBuild: vi.fn(),
    saveGame: vi.fn(),
    getSaveSlot: vi.fn(),
    loadGame: vi.fn(),
  },
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import type { Cadence, WorldSnapshot } from "@/bindings";
import { commands } from "@/bindings";
import { listen } from "@tauri-apps/api/event";
import * as gateway from "./world";

function makeSnapshot(overrides: Partial<WorldSnapshot> = {}): WorldSnapshot {
  return {
    tick: 0,
    credits: 0,
    in_debt: false,
    bodies: [],
    routes: [],
    ships: [],
    lines: [
      {
        id: "line-alpha",
        name: "Alpha Loop",
        route_ids: ["r1", "r2"],
        leg_count: 2,
        requires: ["atmospheric"],
        ship_names: [],
      },
    ],
    engine_catalog: [],
    payload_catalog: [],
    market: {
      resource_name: "water ice",
      rows: [],
      last_delivery: null,
    },
    ...overrides,
  };
}

describe("world gateway", () => {
  beforeEach(() => vi.clearAllMocks());

  // ── getWorldSnapshot ──────────────────────────────────────────────────────

  it("getWorldSnapshot resolves with the snapshot on ok result", async () => {
    const snapshot = makeSnapshot({ tick: 2 });
    vi.mocked(commands.getWorldSnapshot).mockResolvedValue({ status: "ok", data: snapshot });

    expect(await gateway.getWorldSnapshot()).toEqual(snapshot);
  });

  it("getWorldSnapshot throws the typed code on error result", async () => {
    vi.mocked(commands.getWorldSnapshot).mockResolvedValue({
      status: "error",
      error: { code: "UnknownError" },
    });

    // DEBT-005: the typed error travels with the throw.
    await expect(gateway.getWorldSnapshot()).rejects.toMatchObject({
      name: "CommandRefused",
      refusal: { code: "UnknownError" },
    });
  });

  // ── onWorldUpdated ────────────────────────────────────────────────────────

  it("onWorldUpdated subscribes to the world stream and forwards the payload", async () => {
    const unlisten = vi.fn();
    let captured: ((event: { payload: WorldSnapshot }) => void) | undefined;
    vi.mocked(listen).mockImplementation((_name, handler) => {
      captured = handler as typeof captured;
      return Promise.resolve(unlisten);
    });

    const onWorld = vi.fn();
    const off = await gateway.onWorldUpdated(onWorld);

    expect(listen).toHaveBeenCalledWith("world-updated", expect.any(Function));
    const snapshot = makeSnapshot({ tick: 7 });
    captured?.({ payload: snapshot });
    expect(onWorld).toHaveBeenCalledWith(snapshot);
    expect(off).toBe(unlisten);
  });

  // ── assignShipToLine ──────────────────────────────────────────────────────

  it("assignShipToLine resolves and forwards both ids on ok result", async () => {
    vi.mocked(commands.assignShipToLine).mockResolvedValue({ status: "ok", data: null });

    await expect(gateway.assignShipToLine("ship1", "line-alpha")).resolves.toBeUndefined();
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
      error: { code: "ShipNotAtLineStop", ship_body_id: "earth", ship_body_name: "Earth" },
    });

    await expect(gateway.assignShipToLine("ship1", "line-alpha")).rejects.toThrow();
  });

  it("assignShipToLine throws on a MissingCapabilities error result", async () => {
    vi.mocked(commands.assignShipToLine).mockResolvedValue({
      status: "error",
      error: { code: "MissingCapabilities", missing: ["deep-space"] },
    });

    await expect(gateway.assignShipToLine("ship1", "line-alpha")).rejects.toThrow();
  });

  // ── unassignShip ─────────────────────────────────────────────────────────

  it("unassignShip resolves and forwards the id on ok result", async () => {
    vi.mocked(commands.unassignShip).mockResolvedValue({ status: "ok", data: null });

    await expect(gateway.unassignShip("ship1")).resolves.toBeUndefined();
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

  it("buildShip resolves and forwards both ids on ok result", async () => {
    vi.mocked(commands.buildShip).mockResolvedValue({ status: "ok", data: null });

    await expect(gateway.buildShip("chemical-mk1", "passenger-1")).resolves.toBeUndefined();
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
      blocker: null,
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

  it("scrapShip resolves and forwards the id on ok result", async () => {
    vi.mocked(commands.scrapShip).mockResolvedValue({ status: "ok", data: null });

    await expect(gateway.scrapShip("ship2")).resolves.toBeUndefined();
    expect(commands.scrapShip).toHaveBeenCalledWith("ship2");
  });

  it("scrapShip throws on ShipNotIdle error result", async () => {
    vi.mocked(commands.scrapShip).mockResolvedValue({
      status: "error",
      error: { code: "ShipNotIdle" },
    });

    await expect(gateway.scrapShip("ship1")).rejects.toThrow();
  });

  // ── setSimSpeed ──────────────────────────────────────────────────────────

  it("setSimSpeed forwards the speed and resolves with the cadence the backend answers", async () => {
    const paused = { speed: "pause", tick_period_ms: null, speeds: [] } satisfies Cadence;
    vi.mocked(commands.setSimSpeed).mockResolvedValue({ status: "ok", data: paused });

    await expect(gateway.setSimSpeed("fast")).resolves.toEqual(paused);
    expect(commands.setSimSpeed).toHaveBeenCalledWith("fast");
  });

  it("beginBuild and endBuild resolve with the cadence the backend answers", async () => {
    const paused = { speed: "pause", tick_period_ms: null, speeds: [] } satisfies Cadence;
    const slow = { speed: "slow", tick_period_ms: 1000, speeds: [] } satisfies Cadence;
    vi.mocked(commands.beginBuild).mockResolvedValue({ status: "ok", data: paused });
    vi.mocked(commands.endBuild).mockResolvedValue({ status: "ok", data: slow });

    await expect(gateway.beginBuild()).resolves.toEqual(paused);
    await expect(gateway.endBuild()).resolves.toEqual(slow);
  });

  it("beginBuild throws on error result", async () => {
    vi.mocked(commands.beginBuild).mockResolvedValue({
      status: "error",
      error: { code: "UnknownError" },
    });

    await expect(gateway.beginBuild()).rejects.toThrow("UnknownError");
  });

  it("setSimSpeed throws on error result", async () => {
    vi.mocked(commands.setSimSpeed).mockResolvedValue({
      status: "error",
      error: { code: "UnknownError" },
    });

    await expect(gateway.setSimSpeed("slow")).rejects.toThrow("UnknownError");
  });

  // ── save / load ───────────────────────────────────────────────────────────

  it("saveGame resolves with the slot the backend answers", async () => {
    const slot = { state: { kind: "saved", tick: 42 }, can_load: true } as const;
    vi.mocked(commands.saveGame).mockResolvedValue({ status: "ok", data: slot });

    await expect(gateway.saveGame()).resolves.toEqual(slot);
  });

  it("getSaveSlot resolves with the slot as it is", async () => {
    const slot = { state: { kind: "empty" }, can_load: false } as const;
    vi.mocked(commands.getSaveSlot).mockResolvedValue({ status: "ok", data: slot });

    await expect(gateway.getSaveSlot()).resolves.toEqual(slot);
  });

  it("loadGame throws the typed refusal", async () => {
    vi.mocked(commands.loadGame).mockResolvedValue({
      status: "error",
      error: { code: "SaveVersionUnknown", version: 99 },
    });

    await expect(gateway.loadGame()).rejects.toMatchObject({
      refusal: { code: "SaveVersionUnknown", version: 99 },
    });
  });
});
