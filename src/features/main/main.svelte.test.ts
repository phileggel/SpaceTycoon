import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/infra/gateway/world", () => ({
  getWorldSnapshot: vi.fn(),
  assignShipToLine: vi.fn(),
  unassignShip: vi.fn(),
  advanceTick: vi.fn(),
}));

vi.mock("@/infra/logger", () => ({
  logger: { info: vi.fn(), error: vi.fn(), warn: vi.fn(), debug: vi.fn() },
}));

import type { EligibilityBlocker, Ship, WorldSnapshot } from "@/infra/gateway/world";
import * as gateway from "@/infra/gateway/world";
import { MainState, formatCredits } from "./main.svelte";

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

describe("MainState", () => {
  let state: MainState;

  beforeEach(() => {
    vi.clearAllMocks();
    state = new MainState();
  });

  // ── display helpers (no snapshot) ────────────────────────────────────────

  describe("display helpers (no snapshot)", () => {
    it("bodyName falls back to the id when world is null", () => {
      expect(state.bodyName("earth")).toBe("earth");
    });

    it("lineName falls back to the id when world is null", () => {
      expect(state.lineName("line-alpha")).toBe("line-alpha");
    });

    it("eligibilityFor returns undefined when world is null", () => {
      expect(state.eligibilityFor("line-alpha")).toBeUndefined();
    });
  });

  // ── display helpers (snapshot loaded) ───────────────────────────────────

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

    it("lineName resolves a known line id to its display name", () => {
      expect(state.lineName("line-alpha")).toBe("Alpha Loop");
    });

    it("lineName falls back to the id for an unknown line", () => {
      expect(state.lineName("line-unknown")).toBe("line-unknown");
    });

    it("eligibilityFor returns the registered eligibility for a known line", () => {
      const elig = state.eligibilityFor("line-alpha");
      expect(elig?.eligible).toBe(true);
      expect(elig?.blocker).toBeNull();
    });

    it("eligibilityFor returns ineligible entry for a blocked line", () => {
      const elig = state.eligibilityFor("line-beta");
      expect(elig?.eligible).toBe(false);
      expect(elig?.blocker).not.toBeNull();
    });
  });

  // ── shipStatus ───────────────────────────────────────────────────────────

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
          line_id: "line-alpha",
          body_id: "earth",
          route_id: "r1",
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
          line_id: "line-alpha",
          route_id: "r1",
          from_body_id: "earth",
          to_body_id: "earth-station",
          progress_ticks: 2,
          duration_ticks: 5,
        },
      };
      expect(state.shipStatus(ship)).toBe("In transit Earth → Earth Space Station");
    });
  });

  // ── blockerReason — reworked for EligibilityBlocker ──────────────────────

  describe("blockerReason", () => {
    beforeEach(() => {
      state.world = makeSnapshot();
    });

    it("maps ship-not-at-line-stop blocker to i18n key with body name param", () => {
      const blocker: EligibilityBlocker = {
        kind: "ship-not-at-line-stop",
        ship_body_id: "earth-station",
      };
      // The key must be "main.blocker.ship-not-at-line-stop" per contract
      expect(state.blockerReason(blocker)).toBe("main.blocker.ship-not-at-line-stop");
    });

    it("maps tier-too-low blocker to i18n key with required_tier param", () => {
      const blocker: EligibilityBlocker = {
        kind: "tier-too-low",
        ship_class: "ferry",
        required_tier: "freighter",
      };
      // The key must be "main.blocker.tier-too-low" per contract
      expect(state.blockerReason(blocker)).toBe("main.blocker.tier-too-low");
    });

    it("maps ship-busy blocker to i18n key (no params)", () => {
      const blocker: EligibilityBlocker = { kind: "ship-busy" };
      expect(state.blockerReason(blocker)).toBe("main.blocker.ship-busy");
    });
  });

  // ── actions ──────────────────────────────────────────────────────────────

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

    it("assignToLine forwards ship id + line id to the gateway", async () => {
      const snapshot = makeSnapshot();
      vi.mocked(gateway.assignShipToLine).mockResolvedValue(snapshot);

      await state.assignToLine("ship1", "line-alpha");

      expect(gateway.assignShipToLine).toHaveBeenCalledWith("ship1", "line-alpha");
    });

    it("assignToLine stores the updated snapshot from the gateway", async () => {
      const snapshot = makeSnapshot({ tick: 2 });
      vi.mocked(gateway.assignShipToLine).mockResolvedValue(snapshot);

      await state.assignToLine("ship1", "line-alpha");

      expect(state.world).toEqual(snapshot);
      expect(state.errorMessage).toBeNull();
    });

    it("unassign forwards ship id to the gateway", async () => {
      const snapshot = makeSnapshot();
      vi.mocked(gateway.unassignShip).mockResolvedValue(snapshot);

      await state.unassign("ship1");

      expect(gateway.unassignShip).toHaveBeenCalledWith("ship1");
    });

    it("unassign stores the updated snapshot from the gateway", async () => {
      const snapshot = makeSnapshot({ tick: 4 });
      vi.mocked(gateway.unassignShip).mockResolvedValue(snapshot);

      await state.unassign("ship1");

      expect(state.world).toEqual(snapshot);
      expect(state.errorMessage).toBeNull();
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
