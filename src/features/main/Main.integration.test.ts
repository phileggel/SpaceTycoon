import { render, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";

// Mock gateway before any imports of the module under test
vi.mock("@/infra/gateway/world", () => ({
  getWorldSnapshot: vi.fn(),
  assignShipToLine: vi.fn(),
  unassignShip: vi.fn(),
  advanceTick: vi.fn(),
}));

vi.mock("@/infra/logger", () => ({
  logger: { info: vi.fn(), error: vi.fn(), warn: vi.fn(), debug: vi.fn() },
}));

import type { WorldSnapshot } from "@/infra/gateway/world";
import * as gateway from "@/infra/gateway/world";
import Main from "./Main.svelte";

function makeSnapshot(overrides: Partial<WorldSnapshot> = {}): WorldSnapshot {
  return {
    tick: 1,
    credits: 1000,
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

describe("Main component", () => {
  beforeEach(() => vi.clearAllMocks());

  // ── LIN-016: per-line assign buttons ────────────────────────────────────

  it("renders an enabled assign button for an eligible line", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());

    render(Main);

    // Button id per F25 convention: {feature}-assign-{line-id}
    const assignBtn = await screen.findByTestId("main-assign-line-alpha");
    expect(assignBtn).not.toBeDisabled();
  });

  it("renders a disabled assign button for an ineligible line", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());

    render(Main);

    // line-beta has ship-busy blocker → disabled
    const assignBtn = await screen.findByTestId("main-assign-line-beta");
    expect(assignBtn).toBeDisabled();
  });

  it("renders the blocker reason alongside the disabled assign button", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());

    render(Main);

    // The UI must surface the i18n key (or its resolved value).
    // Using the i18n key constant because the component uses t() — we match
    // against the key as returned from our static t() stub (key === resolved
    // value when the key is not registered, loudly surfaced per i18n rules).
    await screen.findByTestId("main-assign-line-beta"); // wait for load
    expect(screen.getByTestId("main-blocker-reason-line-beta")).toBeInTheDocument();
  });

  // ── LIN-018: unassign control when a ship is assigned to a line ─────────

  it("shows an unassign button when the ship is Loading on a line", async () => {
    const snapshot = makeSnapshot({
      ships: [
        {
          id: "ship1",
          name: "Pioneer",
          class: "ferry",
          state: {
            kind: "Loading",
            line_id: "line-alpha",
            route_id: "r1",
            body_id: "earth",
          },
        },
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(Main);

    const unassignBtn = await screen.findByTestId("main-unassign-ship1");
    expect(unassignBtn).toBeInTheDocument();
  });

  it("shows an unassign button when the ship is InTransit on a line", async () => {
    const snapshot = makeSnapshot({
      ships: [
        {
          id: "ship1",
          name: "Pioneer",
          class: "ferry",
          state: {
            kind: "InTransit",
            line_id: "line-alpha",
            route_id: "r1",
            from_body_id: "earth",
            to_body_id: "earth-station",
            progress_ticks: 1,
            duration_ticks: 5,
          },
        },
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(Main);

    const unassignBtn = await screen.findByTestId("main-unassign-ship1");
    expect(unassignBtn).toBeInTheDocument();
  });

  it("does not show an unassign button when the ship is idle (not assigned)", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    // Snapshot has ship1 as IdleAtBody — no active line assignment

    render(Main);

    await screen.findByTestId("main-assign-line-alpha"); // wait for world load
    expect(screen.queryByTestId("main-unassign-ship1")).not.toBeInTheDocument();
  });

  // ── Ship cycle status (LIN-016) ─────────────────────────────────────────

  it("renders the ship cycle status when the ship is Loading", async () => {
    const snapshot = makeSnapshot({
      ships: [
        {
          id: "ship1",
          name: "Pioneer",
          class: "ferry",
          state: {
            kind: "Loading",
            line_id: "line-alpha",
            route_id: "r1",
            body_id: "earth",
          },
        },
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(Main);

    // The ship status element must be visible with position-in-cycle text
    const statusEl = await screen.findByTestId("main-ship-status");
    expect(statusEl).toBeInTheDocument();
    // The status string includes the line name (resolved from snapshot)
    expect(statusEl.textContent).toMatch(/Alpha Loop/);
  });

  // ── Clicking assign calls the gateway ────────────────────────────────────

  it("calls assignShipToLine with the correct ids when assign is clicked", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    vi.mocked(gateway.assignShipToLine).mockResolvedValue(makeSnapshot({ tick: 2 }));

    render(Main);

    const assignBtn = await screen.findByTestId("main-assign-line-alpha");
    assignBtn.click();

    await vi.waitFor(() => {
      expect(gateway.assignShipToLine).toHaveBeenCalledWith("ship1", "line-alpha");
    });
  });

  // ── Clicking unassign calls the gateway ─────────────────────────────────

  it("calls unassignShip with the ship id when unassign is clicked", async () => {
    const snapshot = makeSnapshot({
      ships: [
        {
          id: "ship1",
          name: "Pioneer",
          class: "ferry",
          state: {
            kind: "Loading",
            line_id: "line-alpha",
            route_id: "r1",
            body_id: "earth",
          },
        },
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);
    vi.mocked(gateway.unassignShip).mockResolvedValue(makeSnapshot());

    render(Main);

    const unassignBtn = await screen.findByTestId("main-unassign-ship1");
    unassignBtn.click();

    await vi.waitFor(() => {
      expect(gateway.unassignShip).toHaveBeenCalledWith("ship1");
    });
  });
});
