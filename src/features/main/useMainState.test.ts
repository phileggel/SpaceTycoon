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
}));

vi.mock("@/infra/logger", () => ({
  logger: { info: vi.fn(), error: vi.fn(), warn: vi.fn(), debug: vi.fn() },
}));

import type {
  Cadence,
  EligibilityBlocker,
  FleetShip,
  SimSpeed,
  WorldSnapshot,
} from "@/infra/gateway/world";
import * as gateway from "@/infra/gateway/world";
import {
  blockerReason,
  bodyName,
  formatCredits,
  lineName,
  shipEngineLabel,
  shipPayloadLabel,
  shipStatus,
  useMainState,
} from "./useMainState";

const TICK_PERIOD_MS = { pause: null, slow: 1000, medium: 500, fast: 250 } as const;

// A speed answer as the backend sends it (ENG-032): the speed with its tick period.
function cadence(speed: SimSpeed): Cadence {
  return { speed, tick_period_ms: TICK_PERIOD_MS[speed] };
}

// A fleet ship carrying the baseline engine + payload.
// The flags default to what the backend sends for that state; a test that
// checks the view reads the flags (not the state) overrides them.
function makeShip(state: FleetShip["state"], flags: Partial<FleetShip> = {}): FleetShip {
  const lineId = state.kind === "IdleAtBody" ? null : state.line_id;
  return {
    line_id: lineId,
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
      tier: "ferry",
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
        min_tier: "ferry",
      },
    ],
    ships: [makeShip({ kind: "IdleAtBody", body_id: "earth" })],
    engine_catalog: [],
    payload_catalog: [],
    lines: [
      { id: "line-alpha", name: "Alpha Loop", route_ids: ["r1"], ship_names: [] },
      { id: "line-beta", name: "Beta Circuit", route_ids: ["r1"], ship_names: [] },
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
});

// ── display helpers (no snapshot) ──────────────────────────────────────────

describe("display helpers (no snapshot)", () => {
  it("bodyName falls back to the id when world is null", () => {
    expect(bodyName(null, "earth")).toBe("earth");
  });

  it("lineName falls back to the id when world is null", () => {
    expect(lineName(null, "line-alpha")).toBe("line-alpha");
  });
});

// ── display helpers (snapshot loaded) ──────────────────────────────────────

describe("display helpers (snapshot loaded)", () => {
  const world = makeSnapshot();

  it("bodyName resolves a known id to its display name", () => {
    expect(bodyName(world, "earth-station")).toBe("Earth Space Station");
  });

  it("bodyName falls back to the id for an unknown body", () => {
    expect(bodyName(world, "mars")).toBe("mars");
  });

  it("lineName resolves a known line id to its display name", () => {
    expect(lineName(world, "line-alpha")).toBe("Alpha Loop");
  });

  it("lineName falls back to the id for an unknown line", () => {
    expect(lineName(world, "line-unknown")).toBe("line-unknown");
  });
});

// ── shipStatus ──────────────────────────────────────────────────────────────

describe("shipStatus", () => {
  const world = makeSnapshot();

  it("formats IdleAtBody with the body display name", () => {
    const ship = makeShip({ kind: "IdleAtBody", body_id: "earth-station" });
    expect(shipStatus(world, ship)).toBe("Idle at Earth Space Station");
  });

  it("formats Loading with both body and route display names", () => {
    const ship = makeShip({
      kind: "Loading",
      line_id: "line-alpha",
      body_id: "earth",
      route_id: "r1",
      dwell_ticks: 0,
    });
    expect(shipStatus(world, ship)).toBe("Loading at Earth — preparing Earth → Station");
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
    expect(shipStatus(world, ship)).toBe("In transit Earth → Earth Space Station");
  });
});

// ── blockerReason ────────────────────────────────────────────────────────────

describe("blockerReason", () => {
  it("maps ship-not-at-line-stop blocker to its i18n key", () => {
    const blocker: EligibilityBlocker = {
      kind: "ship-not-at-line-stop",
      ship_body_id: "earth-station",
    };
    expect(blockerReason(blocker)).toBe("main.blocker.ship-not-at-line-stop");
  });

  it("maps tier-too-low blocker to its i18n key", () => {
    const blocker: EligibilityBlocker = {
      kind: "tier-too-low",
      ship_class: "ferry",
      required_tier: "freighter",
    };
    expect(blockerReason(blocker)).toBe("main.blocker.tier-too-low");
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
    expect(result.current.errorMessage).toBeNull();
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
    expect(result.current.errorMessage).toBeNull();
  });

  it("unassign forwards ship id to the gateway", async () => {
    vi.mocked(gateway.unassignShip).mockResolvedValue(undefined);

    const { result } = renderHook(() => useMainState());
    await act(async () => {
      await result.current.unassign("ship1");
    });

    expect(gateway.unassignShip).toHaveBeenCalledWith("ship1");
    expect(result.current.errorMessage).toBeNull();
  });

  it("scrap forwards ship id to the gateway", async () => {
    vi.mocked(gateway.scrapShip).mockResolvedValue(undefined);

    const { result } = renderHook(() => useMainState());
    await act(async () => {
      await result.current.scrap("ship2");
    });

    expect(gateway.scrapShip).toHaveBeenCalledWith("ship2");
    expect(result.current.errorMessage).toBeNull();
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

  it("DEBT-020: when the speed cannot be learned it shows none and surfaces the error", async () => {
    vi.mocked(gateway.endBuild).mockRejectedValue(new Error("UnknownError"));

    const { result } = renderHook(() => useMainState());

    await vi.waitFor(() => expect(result.current.errorMessage).toBe("UnknownError"));
    expect(result.current.simSpeed).toBeNull();
  });

  it("ENG-027: exposes the tick period the backend answers, and none at pause", async () => {
    vi.mocked(gateway.endBuild).mockResolvedValue(cadence("medium"));
    vi.mocked(gateway.setSimSpeed).mockResolvedValue(cadence("pause"));

    const { result } = renderHook(() => useMainState());
    expect(result.current.tickPeriodMs).toBeNull();
    await vi.waitFor(() => expect(result.current.tickPeriodMs).toBe(500));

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
    vi.mocked(gateway.setSimSpeed).mockRejectedValue(new Error("scheduler unavailable"));

    const { result } = renderHook(() => useMainState());
    await vi.waitFor(() => expect(result.current.simSpeed).toBe("slow"));
    await act(async () => {
      await result.current.setSpeed("fast");
    });

    expect(result.current.simSpeed).toBe("slow");
    expect(result.current.errorMessage).toBe("scheduler unavailable");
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

  it("captures error message when a mutation rejects", async () => {
    vi.mocked(gateway.scrapShip).mockRejectedValue(new Error("boom"));

    const { result } = renderHook(() => useMainState());
    await act(async () => {
      await result.current.scrap("ship1");
    });

    expect(result.current.errorMessage).toBe("boom");
    expect(result.current.isBusy).toBe(false);
  });

  it("clears previous error on a new successful action", async () => {
    vi.mocked(gateway.scrapShip).mockRejectedValueOnce(new Error("first"));
    vi.mocked(gateway.scrapShip).mockResolvedValueOnce(undefined);

    const { result } = renderHook(() => useMainState());
    await act(async () => {
      await result.current.scrap("ship1");
    });
    expect(result.current.errorMessage).toBe("first");

    await act(async () => {
      await result.current.scrap("ship1");
    });
    expect(result.current.errorMessage).toBeNull();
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
      tier: "ferry",
      age: 12,
    },
    payload: { id: "passenger-1", payload_type: "passenger", size: 1, capacity: 10, age: 12 },
    state: { kind: "IdleAtBody", body_id: "earth" },
    line_id: null,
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
