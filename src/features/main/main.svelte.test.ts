import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/infra/gateway/world", () => ({
  getWorldSnapshot: vi.fn(),
  assignShipToRoute: vi.fn(),
  advanceTick: vi.fn(),
}));

vi.mock("@/infra/logger", () => ({
  logger: { info: vi.fn(), error: vi.fn(), warn: vi.fn(), debug: vi.fn() },
}));

import type { RouteEligibility, Ship, WorldSnapshot } from "@/infra/gateway/world";
import * as gateway from "@/infra/gateway/world";
import { MainState, formatCredits } from "./main.svelte";

function makeSnapshot(overrides: Partial<WorldSnapshot> = {}): WorldSnapshot {
  return {
    tick: 0,
    credits: 0,
    bodies: [
      { id: "earth", name: "Earth" },
      { id: "earth-station", name: "Earth Space Station" },
      { id: "moon", name: "Moon" },
    ],
    routes: [
      {
        id: "earth-to-station",
        name: "Earth → Station",
        from_body_id: "earth",
        to_body_id: "earth-station",
        duration_ticks: 5,
        min_tier: "ferry",
      },
    ],
    ships: [
      {
        id: "ship1",
        name: "Pioneer",
        class: "ferry",
        state: { kind: "IdleAtBody", body_id: "earth" },
      },
    ],
    route_eligibilities: [{ route_id: "earth-to-station", eligible: true, blocker: null }],
    ...overrides,
  };
}

describe("MainState", () => {
  let state: MainState;

  beforeEach(() => {
    vi.clearAllMocks();
    state = new MainState();
  });

  describe("display helpers (no snapshot)", () => {
    it("bodyName falls back to the id when world is null", () => {
      expect(state.bodyName("earth")).toBe("earth");
    });

    it("routeName falls back to the id when world is null", () => {
      expect(state.routeName("earth-to-station")).toBe("earth-to-station");
    });

    it("eligibilityFor returns undefined when world is null", () => {
      expect(state.eligibilityFor("earth-to-station")).toBeUndefined();
    });
  });

  describe("display helpers (snapshot loaded)", () => {
    beforeEach(() => {
      state.world = makeSnapshot();
    });

    it("bodyName resolves a known id to its display name", () => {
      expect(state.bodyName("earth-station")).toBe("Earth Space Station");
    });

    it("bodyName falls back to the id for an unknown body", () => {
      expect(state.bodyName("mars")).toBe("mars");
    });

    it("routeName resolves a known id to its display name", () => {
      expect(state.routeName("earth-to-station")).toBe("Earth → Station");
    });

    it("eligibilityFor returns the registered eligibility for a known route", () => {
      const elig = state.eligibilityFor("earth-to-station");
      expect(elig?.eligible).toBe(true);
      expect(elig?.blocker).toBeNull();
    });
  });

  describe("shipStatus", () => {
    beforeEach(() => {
      state.world = makeSnapshot();
    });

    it("formats IdleAtBody with the body display name", () => {
      const ship: Ship = {
        id: "ship1",
        name: "Pioneer",
        class: "ferry",
        state: { kind: "IdleAtBody", body_id: "earth-station" },
      };
      expect(state.shipStatus(ship)).toBe("Idle at Earth Space Station");
    });

    it("formats Loading with both body and route display names", () => {
      const ship: Ship = {
        id: "ship1",
        name: "Pioneer",
        class: "ferry",
        state: {
          kind: "Loading",
          body_id: "earth",
          route_id: "earth-to-station",
        },
      };
      expect(state.shipStatus(ship)).toBe("Loading at Earth — preparing Earth → Station");
    });

    it("formats InTransit with origin and destination display names", () => {
      const ship: Ship = {
        id: "ship1",
        name: "Pioneer",
        class: "ferry",
        state: {
          kind: "InTransit",
          route_id: "earth-to-station",
          from_body_id: "earth",
          to_body_id: "earth-station",
          progress_ticks: 2,
          duration_ticks: 5,
        },
      };
      expect(state.shipStatus(ship)).toBe("In transit Earth → Earth Space Station");
    });
  });

  describe("blockerReason", () => {
    beforeEach(() => {
      state.world = makeSnapshot();
    });

    it("returns empty string when eligibility has no blocker", () => {
      const elig: RouteEligibility = {
        route_id: "earth-to-station",
        eligible: true,
        blocker: null,
      };
      expect(state.blockerReason(elig)).toBe("");
    });

    it("formats wrong-origin with the ship's current body name", () => {
      const elig: RouteEligibility = {
        route_id: "earth-to-station",
        eligible: false,
        blocker: { kind: "wrong-origin", ship_body_id: "earth-station" },
      };
      expect(state.blockerReason(elig)).toBe("Ship is at Earth Space Station");
    });

    it("formats tier-too-low with the route's min tier", () => {
      const elig: RouteEligibility = {
        route_id: "station-to-moon",
        eligible: false,
        blocker: {
          kind: "tier-too-low",
          ship_class: "ferry",
          route_min_tier: "lunar",
        },
      };
      expect(state.blockerReason(elig)).toBe("Requires lunar class");
    });

    it("formats ship-busy as a static reason", () => {
      const elig: RouteEligibility = {
        route_id: "earth-to-station",
        eligible: false,
        blocker: { kind: "ship-busy" },
      };
      expect(state.blockerReason(elig)).toBe("Ship is unavailable");
    });
  });

  describe("actions", () => {
    it("refresh stores the gateway response in world", async () => {
      const snapshot = makeSnapshot({ tick: 7 });
      vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

      await state.refresh();

      expect(gateway.getWorldSnapshot).toHaveBeenCalledOnce();
      expect(state.world).toEqual(snapshot);
      expect(state.errorMessage).toBeNull();
      expect(state.isBusy).toBe(false);
    });

    it("assign forwards ship id + route id to the gateway", async () => {
      const snapshot = makeSnapshot();
      vi.mocked(gateway.assignShipToRoute).mockResolvedValue(snapshot);

      await state.assign("ship1", "earth-to-station");

      expect(gateway.assignShipToRoute).toHaveBeenCalledWith("ship1", "earth-to-station");
    });

    it("captures error message when the gateway rejects", async () => {
      vi.mocked(gateway.advanceTick).mockRejectedValue(new Error("boom"));

      await state.tick();

      expect(state.errorMessage).toBe("boom");
      expect(state.isBusy).toBe(false);
    });

    it("clears previous error on a new successful action", async () => {
      vi.mocked(gateway.advanceTick).mockRejectedValueOnce(new Error("first"));
      vi.mocked(gateway.advanceTick).mockResolvedValueOnce(makeSnapshot());

      await state.tick();
      expect(state.errorMessage).toBe("first");

      await state.tick();
      expect(state.errorMessage).toBeNull();
    });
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
