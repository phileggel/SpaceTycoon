import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/infra/gateway/world", () => ({
  getWorldSnapshot: vi.fn(),
  onWorldUpdated: vi.fn(),
  assignShipToLine: vi.fn(),
  unassignShip: vi.fn(),
  scrapShip: vi.fn(),
  setSimSpeed: vi.fn(),
  beginBuild: vi.fn(),
  endBuild: vi.fn(),
  saveGame: vi.fn(),
  getSaveSlot: vi.fn(),
  loadGame: vi.fn(),
}));

vi.mock("@/infra/logger", () => ({
  logger: { info: vi.fn(), error: vi.fn(), warn: vi.fn(), debug: vi.fn() },
}));

import { CommandRefused } from "@/infra/gateway/refusal";
import type {
  Cadence,
  EligibilityBlocker,
  FleetShip,
  MarketRow,
  SimSpeed,
  WorldSnapshot,
} from "@/infra/gateway/world";
import * as gateway from "@/infra/gateway/world";
import {
  blockerParams,
  blockerReason,
  formatCredits,
  lastDelivery,
  loadWarning,
  marketFlow,
  marketTrend,
  saveSlotStatus,
  shipEngineLabel,
  shipPayloadLabel,
  shipStatus,
  useMainState,
} from "./useMainState";

// Names as the backend resolves them for the fixture world below.
const NAMES: Record<string, string> = {
  earth: "Earth",
  "earth-station": "Earth Space Station",
  r1: "Earth → Station",
  "line-alpha": "Alpha Loop",
  "line-beta": "Beta Circuit",
};
const named = (id: string): string => NAMES[id] ?? id;

// What the backend reports a ship in `state` is doing (LIN-027).
function activityOf(state: FleetShip["state"]): FleetShip["activity"] {
  switch (state.kind) {
    case "IdleAtBody":
      return { kind: "idle", body_name: named(state.body_id) };
    case "Loading":
      return {
        kind: "loading",
        body_name: named(state.body_id),
        route_name: named(state.route_id),
      };
    case "InTransit":
      return {
        kind: "in-transit",
        from_name: named(state.from_body_id),
        to_name: named(state.to_body_id),
        progress_ticks: state.progress_ticks,
        duration_ticks: state.duration_ticks,
      };
  }
}

const TICK_PERIOD_MS = { pause: null, slow: 1000, medium: 500, fast: 250 } as const;

// A speed answer as the backend sends it (ENG-032): the speed with its tick period.
function cadence(speed: SimSpeed): Cadence {
  return {
    speed,
    tick_period_ms: TICK_PERIOD_MS[speed],
    speeds: ["pause", "slow", "medium", "fast"],
  };
}

// A fleet ship carrying the baseline engine + payload.
// The flags default to what the backend sends for that state; a test that
// checks the view reads the flags (not the state) overrides them.
function makeShip(state: FleetShip["state"], flags: Partial<FleetShip> = {}): FleetShip {
  const lineId = state.kind === "IdleAtBody" ? null : state.line_id;
  return {
    line_id: lineId,
    line_name: lineId === null ? null : named(lineId),
    parks_on_arrival: false,
    capabilities: ["atmospheric"],
    cargo_units: null,
    activity: activityOf(state),
    can_scrap: lineId === null,
    can_unassign: lineId !== null,
    leg_progress_percent: 0,
    position: [0, 0],
    line_options: [],
    id: "ship1",
    name: "Pioneer",
    engine: {
      id: "chemical-mk1",
      brand: "Tsiolkovsky Dynamics",
      model: "TD-1 Pioneer",
      mark: "Mk I",
      power: 1,
      age: 0,
    },
    payload: { id: "passenger-1", payload_type: "passenger", size: 1, capacity: 10, age: 0 },
    state,
    ...flags,
  };
}

function makeSnapshot(overrides: Partial<WorldSnapshot> = {}): WorldSnapshot {
  return {
    tick: 0,
    credits: 0,
    in_debt: false,
    bodies: [
      { id: "earth", name: "Earth", position: [0, 0] },
      { id: "earth-station", name: "Earth Space Station", position: [40, 0] },
    ],
    routes: [
      {
        id: "r1",
        name: "Earth → Station",
        from_body_id: "earth",
        to_body_id: "earth-station",
        duration_ticks: 3,
        requires: ["atmospheric"],
      },
      {
        id: "r2",
        name: "Station → Earth",
        from_body_id: "earth-station",
        to_body_id: "earth",
        duration_ticks: 3,
        requires: ["atmospheric"],
      },
    ],
    ships: [makeShip({ kind: "IdleAtBody", body_id: "earth" })],
    engine_catalog: [],
    payload_catalog: [],
    market: {
      resource_name: "water ice",
      rows: [],
      last_delivery: null,
    },
    lines: [
      {
        id: "line-alpha",
        name: "Alpha Loop",
        route_ids: ["r1", "r2"],
        leg_count: 2,
        requires: ["atmospheric"],
        ship_names: [],
      },
      {
        id: "line-beta",
        name: "Beta Circuit",
        route_ids: ["r1", "r2"],
        leg_count: 2,
        requires: ["atmospheric"],
        ship_names: [],
      },
    ],
    ...overrides,
  };
}

// Captures the handler the hook registers with the backend world stream, so a
// test can push a published world and assert it renders.
let worldHandler: ((world: WorldSnapshot) => void) | undefined;

beforeEach(() => {
  vi.clearAllMocks();
  worldHandler = undefined;
  vi.mocked(gateway.onWorldUpdated).mockImplementation((handler) => {
    worldHandler = handler;
    return Promise.resolve(vi.fn());
  });
  // On mount the hook tells the backend no build is open and takes its answer.
  vi.mocked(gateway.endBuild).mockResolvedValue(cadence("pause"));
  // Nothing is saved unless a test says so.
  vi.mocked(gateway.getSaveSlot).mockResolvedValue({ state: { kind: "empty" }, can_load: false });
});

// ── shipStatus ──────────────────────────────────────────────────────────────

describe("market wording", () => {
  const row = (flow: MarketRow["flow"], trend: MarketRow["trend"]): MarketRow => ({
    body_id: "earth",
    body_name: "Earth",
    flow,
    stock: 100,
    price: 40,
    trend,
  });

  it("MKT-060: says what a body makes or uses each tick", () => {
    expect(marketFlow(row({ kind: "produces", per_tick: 4 }, "steady"))).toEqual({
      key: "main.market.flow-produces",
      params: { perTick: 4 },
    });
    expect(marketFlow(row({ kind: "uses", per_tick: 3 }, "steady"))).toEqual({
      key: "main.market.flow-uses",
      params: { perTick: 3 },
    });
    expect(marketFlow(row({ kind: "none" }, "steady"))).toEqual({ key: "main.market.flow-none" });
  });

  it("MKT-061: marks a price that moved, and nothing for a steady one", () => {
    expect(marketTrend(row({ kind: "none" }, "up"))?.labelKey).toBe("main.market.trend-up");
    expect(marketTrend(row({ kind: "none" }, "down"))?.labelKey).toBe("main.market.trend-down");
    expect(marketTrend(row({ kind: "none" }, "steady"))).toBeNull();
  });

  it("MKT-062: words the latest delivery from what was sent, and nothing when there is none", () => {
    expect(lastDelivery({ resource_name: "water ice", rows: [], last_delivery: null })).toBeNull();
    expect(
      lastDelivery({
        resource_name: "water ice",
        rows: [],
        last_delivery: {
          ship_name: "Ship 2",
          body_name: "Earth Space Station",
          units: 50,
          bought_at: 40,
          sold_at: 310,
          earned: 13500,
        },
      })?.params,
    ).toEqual({
      shipName: "Ship 2",
      units: 50,
      resource: "water ice",
      bodyName: "Earth Space Station",
      boughtAt: "$40",
      soldAt: "$310",
      earned: "$13,500",
    });
  });
});

describe("save slot wording", () => {
  it("SAV-060: says what the slot holds", () => {
    expect(saveSlotStatus({ state: { kind: "empty" }, can_load: false })).toEqual({
      key: "main.save.slot-empty",
    });
    expect(saveSlotStatus({ state: { kind: "saved", tick: 42 }, can_load: true })).toEqual({
      key: "main.save.slot-saved",
      params: { tick: 42 },
    });
    expect(saveSlotStatus({ state: { kind: "unreadable" }, can_load: true })).toEqual({
      key: "main.save.slot-unreadable",
    });
  });

  it("SAV-061: says what a confirmed load will replace the game with", () => {
    expect(loadWarning({ state: { kind: "saved", tick: 17 }, can_load: true })).toEqual({
      key: "main.save.confirm-saved",
      params: { tick: 17 },
    });
    expect(loadWarning({ state: { kind: "unreadable" }, can_load: true })).toEqual({
      key: "main.save.confirm-unreadable",
    });
  });
});

describe("shipStatus", () => {
  it("LIN-061: words a loading ship with the body and leg names the backend sent", () => {
    const ship = makeShip(
      { kind: "IdleAtBody", body_id: "earth" },
      { activity: { kind: "loading", body_name: "Ceres", route_name: "Ceres → Vesta" } },
    );
    expect(shipStatus(ship)).toBe("Loading at Ceres — preparing Ceres → Vesta");
  });

  it("LIN-061: words the activity the backend sent, whatever the state's ids say", () => {
    const ship = makeShip(
      { kind: "IdleAtBody", body_id: "earth" },
      {
        activity: {
          kind: "in-transit",
          from_name: "Ceres",
          to_name: "Vesta",
          progress_ticks: 1,
          duration_ticks: 2,
        },
      },
    );
    expect(shipStatus(ship)).toBe("In transit Ceres → Vesta");
  });

  it("LIN-063: formats IdleAtBody with the body display name", () => {
    const ship = makeShip({ kind: "IdleAtBody", body_id: "earth-station" });
    expect(shipStatus(ship)).toBe("Idle at Earth Space Station");
  });

  it("formats Loading with both body and route display names", () => {
    const ship = makeShip({
      kind: "Loading",
      line_id: "line-alpha",
      body_id: "earth",
      route_id: "r1",
      dwell_ticks: 0,
    });
    expect(shipStatus(ship)).toBe("Loading at Earth — preparing Earth → Station");
  });

  it("formats InTransit with origin and destination display names", () => {
    const ship = makeShip({
      kind: "InTransit",
      line_id: "line-alpha",
      route_id: "r1",
      from_body_id: "earth",
      to_body_id: "earth-station",
      progress_ticks: 2,
      duration_ticks: 3,
    });
    expect(shipStatus(ship)).toBe("In transit Earth → Earth Space Station");
  });
});

// ── blockerReason ────────────────────────────────────────────────────────────

describe("blockerReason", () => {
  it("maps ship-not-at-line-stop blocker to its i18n key", () => {
    const blocker: EligibilityBlocker = {
      kind: "ship-not-at-line-stop",
      ship_body_id: "earth-station",
      ship_body_name: "Earth Space Station",
    };
    expect(blockerReason(blocker)).toBe("main.blocker.ship-not-at-line-stop");
    // LIN-028: the reason names the body with the name the backend sent.
    expect(blockerParams(blocker)).toEqual({ bodyName: "Earth Space Station" });
  });

  it("LIN-018: maps a missing-capabilities blocker to its key and names what is missing", () => {
    const blocker: EligibilityBlocker = {
      kind: "missing-capabilities",
      missing: ["atmospheric", "deep-space"],
    };
    expect(blockerReason(blocker)).toBe("main.blocker.missing-capabilities");
    expect(blockerParams(blocker)).toEqual({ capabilities: "Atmospheric, Deep space" });
  });
});

// ── actions (hook) ───────────────────────────────────────────────────────────

describe("useMainState actions", () => {
  it("refresh stores the gateway response in world", async () => {
    const snapshot = makeSnapshot({ tick: 7 });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    const { result } = renderHook(() => useMainState());
    await act(async () => {
      await result.current.refresh();
    });

    expect(gateway.getWorldSnapshot).toHaveBeenCalledOnce();
    expect(result.current.world).toEqual(snapshot);
    expect(result.current.failure).toBeNull();
    expect(result.current.isBusy).toBe(false);
  });

  it("renders the world published on the backend stream", async () => {
    const snapshot = makeSnapshot({ tick: 12 });

    const { result } = renderHook(() => useMainState());
    expect(gateway.onWorldUpdated).toHaveBeenCalled();
    await act(async () => {
      worldHandler?.(snapshot);
    });

    expect(result.current.world).toEqual(snapshot);
  });

  it("assignToLine forwards ship id + line id to the gateway", async () => {
    vi.mocked(gateway.assignShipToLine).mockResolvedValue(undefined);

    const { result } = renderHook(() => useMainState());
    await act(async () => {
      await result.current.assignToLine("ship1", "line-alpha");
    });

    expect(gateway.assignShipToLine).toHaveBeenCalledWith("ship1", "line-alpha");
    expect(result.current.failure).toBeNull();
  });

  it("unassign forwards ship id to the gateway", async () => {
    vi.mocked(gateway.unassignShip).mockResolvedValue(undefined);

    const { result } = renderHook(() => useMainState());
    await act(async () => {
      await result.current.unassign("ship1");
    });

    expect(gateway.unassignShip).toHaveBeenCalledWith("ship1");
    expect(result.current.failure).toBeNull();
  });

  it("scrap forwards ship id to the gateway", async () => {
    vi.mocked(gateway.scrapShip).mockResolvedValue(undefined);

    const { result } = renderHook(() => useMainState());
    await act(async () => {
      await result.current.scrap("ship2");
    });

    expect(gateway.scrapShip).toHaveBeenCalledWith("ship2");
    expect(result.current.failure).toBeNull();
  });

  it("DEBT-020: on start it reports no build is open and shows the speed the backend answers", async () => {
    vi.mocked(gateway.endBuild).mockResolvedValue(cadence("medium"));

    const { result } = renderHook(() => useMainState());

    await vi.waitFor(() => expect(result.current.simSpeed).toBe("medium"));
    expect(gateway.endBuild).toHaveBeenCalledTimes(1);
    expect(gateway.beginBuild).not.toHaveBeenCalled();
  });

  it("DEBT-020: shows no speed until the backend has answered", () => {
    vi.mocked(gateway.endBuild).mockReturnValue(new Promise(() => {}));

    const { result } = renderHook(() => useMainState());

    expect(result.current.simSpeed).toBeNull();
  });

  it("DEBT-005: a world stream that cannot be subscribed to says so", async () => {
    vi.mocked(gateway.onWorldUpdated).mockRejectedValue(new Error("no event bus"));

    const { result } = renderHook(() => useMainState());

    await vi.waitFor(() =>
      expect(result.current.failure).toEqual({ key: "error.world-stream-unavailable" }),
    );
  });

  it("DEBT-020: when the speed cannot be learned it shows none and surfaces the error", async () => {
    vi.mocked(gateway.endBuild).mockRejectedValue(new Error("UnknownError"));

    const { result } = renderHook(() => useMainState());

    await vi.waitFor(() => expect(result.current.failure).toEqual({ key: "error.unknown" }));
    expect(result.current.simSpeed).toBeNull();
  });

  it("ENG-027: exposes the tick period the backend answers, and none at pause", async () => {
    vi.mocked(gateway.endBuild).mockResolvedValue(cadence("medium"));
    vi.mocked(gateway.setSimSpeed).mockResolvedValue(cadence("pause"));

    const { result } = renderHook(() => useMainState());
    expect(result.current.tickPeriodMs).toBeNull();
    // ENG-035: no speed is listed before the backend says which exist.
    expect(result.current.speeds).toEqual([]);
    await vi.waitFor(() => expect(result.current.tickPeriodMs).toBe(500));
    expect(result.current.speeds).toEqual(["pause", "slow", "medium", "fast"]);

    await act(async () => {
      await result.current.setSpeed("pause");
    });
    expect(result.current.tickPeriodMs).toBeNull();
  });

  it("DEBT-020: an answer that arrives after a later request's is ignored", async () => {
    let answerFirst: (answer: Cadence) => void = () => {};
    vi.mocked(gateway.setSimSpeed)
      .mockReturnValueOnce(
        new Promise((resolve) => {
          answerFirst = resolve;
        }),
      )
      .mockResolvedValueOnce(cadence("fast"));

    const { result } = renderHook(() => useMainState());
    await vi.waitFor(() => expect(result.current.simSpeed).toBe("pause"));

    let first: Promise<void> = Promise.resolve();
    act(() => {
      first = result.current.setSpeed("slow");
    });
    await act(async () => {
      await result.current.setSpeed("fast");
    });
    await act(async () => {
      answerFirst(cadence("slow"));
      await first;
    });

    expect(result.current.simSpeed).toBe("fast");
    expect(result.current.tickPeriodMs).toBe(250);
  });

  it("DEBT-020: setSpeed forwards the choice and shows the speed the backend answers", async () => {
    // The backend answers pause: a ship is being composed, the choice applies later.
    vi.mocked(gateway.setSimSpeed).mockResolvedValue(cadence("pause"));

    const { result } = renderHook(() => useMainState());
    await act(async () => {
      await result.current.setSpeed("fast");
    });

    expect(gateway.setSimSpeed).toHaveBeenCalledWith("fast");
    expect(result.current.simSpeed).toBe("pause");
  });

  it("DEBT-020: a refused speed change leaves the shown speed as it was", async () => {
    vi.mocked(gateway.endBuild).mockResolvedValue(cadence("slow"));
    vi.mocked(gateway.setSimSpeed).mockRejectedValue(new Error("UnknownError"));

    const { result } = renderHook(() => useMainState());
    await vi.waitFor(() => expect(result.current.simSpeed).toBe("slow"));
    await act(async () => {
      await result.current.setSpeed("fast");
    });

    expect(result.current.simSpeed).toBe("slow");
    expect(result.current.failure).toEqual({ key: "error.unknown" });
  });

  it("DEBT-020: beginBuild and endBuild show the speed the backend answers", async () => {
    vi.mocked(gateway.beginBuild).mockResolvedValue(cadence("pause"));
    vi.mocked(gateway.endBuild).mockResolvedValue(cadence("medium"));

    const { result } = renderHook(() => useMainState());
    await vi.waitFor(() => expect(result.current.simSpeed).toBe("medium"));

    await act(async () => {
      await result.current.beginBuild();
    });
    expect(result.current.simSpeed).toBe("pause");

    await act(async () => {
      await result.current.endBuild();
    });
    expect(result.current.simSpeed).toBe("medium");
  });

  it("SAV-063: the hook learns what the save slot holds when it starts", async () => {
    vi.mocked(gateway.getSaveSlot).mockResolvedValue({
      state: { kind: "saved", tick: 17 },
      can_load: true,
    });

    const { result } = renderHook(() => useMainState());
    expect(result.current.saveSlot).toBeNull();

    await vi.waitFor(() =>
      expect(result.current.saveSlot).toEqual({
        state: { kind: "saved", tick: 17 },
        can_load: true,
      }),
    );
  });

  it("SAV-060: after a save the slot shown is the one the backend answers", async () => {
    vi.mocked(gateway.saveGame).mockResolvedValue({
      state: { kind: "saved", tick: 42 },
      can_load: true,
    });

    const { result } = renderHook(() => useMainState());
    await act(async () => {
      await result.current.save();
    });

    expect(result.current.saveSlot).toEqual({ state: { kind: "saved", tick: 42 }, can_load: true });
    expect(result.current.failure).toBeNull();
  });

  it("SAV-062: a refused save keeps the slot shown and says why", async () => {
    vi.mocked(gateway.saveGame).mockRejectedValue(new CommandRefused({ code: "SaveFailed" }));

    const { result } = renderHook(() => useMainState());
    await vi.waitFor(() => expect(result.current.saveSlot).not.toBeNull());
    await act(async () => {
      await result.current.save();
    });

    expect(result.current.saveSlot).toEqual({ state: { kind: "empty" }, can_load: false });
    expect(result.current.failure).toEqual({ key: "error.save-failed" });
  });

  it("SAV-020: a load shows the cadence the backend answers — paused", async () => {
    vi.mocked(gateway.endBuild).mockResolvedValue(cadence("fast"));
    vi.mocked(gateway.loadGame).mockResolvedValue(cadence("pause"));

    const { result } = renderHook(() => useMainState());
    await vi.waitFor(() => expect(result.current.simSpeed).toBe("fast"));
    await act(async () => {
      await result.current.load();
    });

    expect(gateway.loadGame).toHaveBeenCalledOnce();
    expect(result.current.simSpeed).toBe("pause");
    expect(result.current.tickPeriodMs).toBeNull();
  });

  it("SAV-062: a refused load keeps the speed shown and says why", async () => {
    vi.mocked(gateway.endBuild).mockResolvedValue(cadence("fast"));
    vi.mocked(gateway.loadGame).mockRejectedValue(
      new CommandRefused({ code: "SaveVersionUnknown", version: 99 }),
    );

    const { result } = renderHook(() => useMainState());
    await vi.waitFor(() => expect(result.current.simSpeed).toBe("fast"));
    await act(async () => {
      await result.current.load();
    });

    expect(result.current.simSpeed).toBe("fast");
    expect(result.current.failure).toEqual({ key: "error.save-unreadable" });
  });

  it("DEBT-005: a refused command is kept as its sentence and parameters", async () => {
    vi.mocked(gateway.assignShipToLine).mockRejectedValue(
      new CommandRefused({
        code: "ShipNotAtLineStop",
        ship_body_id: "moon",
        ship_body_name: "Moon",
      }),
    );

    const { result } = renderHook(() => useMainState());
    await act(async () => {
      await result.current.assignToLine("ship1", "line-alpha");
    });

    expect(result.current.failure).toEqual({
      key: "error.ship-not-at-line-stop",
      params: { bodyName: "Moon" },
    });
  });

  it("DEBT-005: a failure the backend did not type shows the unexpected-error sentence", async () => {
    vi.mocked(gateway.scrapShip).mockRejectedValue(new Error("boom"));

    const { result } = renderHook(() => useMainState());
    await act(async () => {
      await result.current.scrap("ship1");
    });

    expect(result.current.failure).toEqual({ key: "error.unknown" });
    expect(result.current.isBusy).toBe(false);
  });

  it("clears previous error on a new successful action", async () => {
    vi.mocked(gateway.scrapShip).mockRejectedValueOnce(new Error("first"));
    vi.mocked(gateway.scrapShip).mockResolvedValueOnce(undefined);

    const { result } = renderHook(() => useMainState());
    await act(async () => {
      await result.current.scrap("ship1");
    });
    expect(result.current.failure).toEqual({ key: "error.unknown" });

    await act(async () => {
      await result.current.scrap("ship1");
    });
    expect(result.current.failure).toBeNull();
  });
});

describe("formatCredits", () => {
  it("renders zero with the currency prefix", () => {
    expect(formatCredits(0)).toBe("$0");
  });

  it("inserts thousands separators for large values", () => {
    expect(formatCredits(1_234_567)).toBe("$1,234,567");
  });
});

describe("ship block presenters", () => {
  const ship: FleetShip = {
    id: "ship1",
    name: "Pioneer",
    engine: {
      id: "chemical-mk1",
      brand: "Tsiolkovsky Dynamics",
      model: "TD-1 Pioneer",
      mark: "Mk I",
      power: 1,
      age: 12,
    },
    payload: { id: "passenger-1", payload_type: "passenger", size: 1, capacity: 10, age: 12 },
    state: { kind: "IdleAtBody", body_id: "earth" },
    line_id: null,
    line_name: null,
    parks_on_arrival: false,
    capabilities: ["atmospheric"],
    cargo_units: null,
    activity: { kind: "idle", body_name: "Earth" },
    can_scrap: true,
    can_unassign: false,
    leg_progress_percent: 0,
    position: [0, 0],
    line_options: [],
  };

  it("shipEngineLabel joins brand, model, and mark", () => {
    expect(shipEngineLabel(ship)).toBe("Tsiolkovsky Dynamics TD-1 Pioneer Mk I");
  });

  it("shipPayloadLabel renders the localised type, size, and capacity", () => {
    expect(shipPayloadLabel(ship)).toBe("Passenger · size 1 · cap 10");
  });
});
