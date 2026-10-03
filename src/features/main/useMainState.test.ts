import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/infra/gateway/world", () => ({
  getWorldSnapshot: vi.fn(),
  onWorldUpdated: vi.fn(),
  assignShipToLine: vi.fn(),
  unassignShip: vi.fn(),
  scrapShip: vi.fn(),
  setSimSpeed: vi.fn(),
}));

vi.mock("@/infra/logger", () => ({
  logger: { info: vi.fn(), error: vi.fn(), warn: vi.fn(), debug: vi.fn() },
}));

import type { EligibilityBlocker, ShipView, WorldSnapshot } from "@/infra/gateway/world";
import * as gateway from "@/infra/gateway/world";
import {
  blockerReason,
  bodyName,
  eligibilityFor,
  formatCredits,
  lineName,
  shipEngineLabel,
  shipPayloadLabel,
  shipStatus,
  useMainState,
} from "./useMainState";

// A resolved fleet ship (ShipView) carrying the baseline engine + payload.
// The flags default to what the backend sends for that state; a test that
// checks the view reads the flags (not the state) overrides them.
function makeShip(state: ShipView["state"], flags: Partial<ShipView> = {}): ShipView {
  const lineId = state.kind === "IdleAtBody" ? null : state.line_id;
  return {
    line_id: lineId,
    can_scrap: lineId === null,
    can_unassign: lineId !== null,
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
      { id: "earth", name: "Earth" },
      { id: "earth-station", name: "Earth Space Station" },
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
      { id: "line-alpha", name: "Alpha Loop", route_ids: ["r1"] },
      { id: "line-beta", name: "Beta Circuit", route_ids: ["r1"] },
    ],
    line_eligibilities: [
      { line_id: "line-alpha", eligible: true, blocker: null },
      {
        line_id: "line-beta",
        eligible: false,
        blocker: { kind: "ship-busy" },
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
});

// ── display helpers (no snapshot) ──────────────────────────────────────────

describe("display helpers (no snapshot)", () => {
  it("bodyName falls back to the id when world is null", () => {
    expect(bodyName(null, "earth")).toBe("earth");
  });

  it("lineName falls back to the id when world is null", () => {
    expect(lineName(null, "line-alpha")).toBe("line-alpha");
  });

  it("eligibilityFor returns undefined when world is null", () => {
    expect(eligibilityFor(null, "line-alpha")).toBeUndefined();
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

  it("eligibilityFor returns the registered eligibility for a known line", () => {
    const elig = eligibilityFor(world, "line-alpha");
    expect(elig?.eligible).toBe(true);
    expect(elig?.blocker).toBeNull();
  });

  it("eligibilityFor returns ineligible entry for a blocked line", () => {
    const elig = eligibilityFor(world, "line-beta");
    expect(elig?.eligible).toBe(false);
    expect(elig?.blocker).not.toBeNull();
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

  it("maps ship-busy blocker to its i18n key", () => {
    const blocker: EligibilityBlocker = { kind: "ship-busy" };
    expect(blockerReason(blocker)).toBe("main.blocker.ship-busy");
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

  it("setSpeed forwards to the gateway and tracks the selected speed", async () => {
    vi.mocked(gateway.setSimSpeed).mockResolvedValue(undefined);

    const { result } = renderHook(() => useMainState());
    await act(async () => {
      await result.current.setSpeed("fast");
    });

    expect(gateway.setSimSpeed).toHaveBeenCalledWith("fast");
    expect(result.current.simSpeed).toBe("fast");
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
  const ship: ShipView = {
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
  };

  it("shipEngineLabel joins brand, model, and mark", () => {
    expect(shipEngineLabel(ship)).toBe("Tsiolkovsky Dynamics TD-1 Pioneer Mk I");
  });

  it("shipPayloadLabel renders the localised type, size, and capacity", () => {
    expect(shipPayloadLabel(ship)).toBe("Passenger · size 1 · cap 10");
  });
});
