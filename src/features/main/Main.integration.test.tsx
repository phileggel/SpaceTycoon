import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { StrictMode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

// Mock gateway before any imports of the module under test
vi.mock("@/infra/gateway/world", () => ({
  getWorldSnapshot: vi.fn(),
  onWorldUpdated: vi.fn(),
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
}));

vi.mock("@/infra/logger", () => ({
  logger: { info: vi.fn(), error: vi.fn(), warn: vi.fn(), debug: vi.fn() },
}));

// The PixiJS canvas needs WebGL; under jsdom a stub stands in for it and shows
// the tick period Main hands it.
vi.mock("@/features/space_view", () => ({
  SpaceCanvas: ({
    tickPeriodMs,
    chosen,
    onChoose,
  }: {
    tickPeriodMs: number | null;
    chosen: object | null;
    onChoose: (chosen: object | null) => void;
  }) => (
    <div
      data-testid="space-canvas"
      data-tick-period={tickPeriodMs ?? "none"}
      data-chosen={JSON.stringify(chosen)}
    >
      <button type="button" onClick={() => onChoose({ kind: "body", id: "earth" })}>
        click on Earth
      </button>
      <button type="button" onClick={() => onChoose({ kind: "ship", id: "ship2" })}>
        click on Ship 2
      </button>
      <button type="button" onClick={() => onChoose(null)}>
        click on the empty map
      </button>
    </div>
  ),
}));

import { CommandRefused } from "@/infra/gateway/refusal";
import type {
  Cadence,
  FleetShip,
  LineEligibility,
  SimSpeed,
  WorldSnapshot,
} from "@/infra/gateway/world";
import * as gateway from "@/infra/gateway/world";
import { Main } from "./Main";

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

// A resolved fleet ship (ShipView) carrying the baseline engine + payload.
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
    tick: 1,
    credits: 1000,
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

describe("Main component", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    // The hook subscribes to the world stream on mount and sets speed on click;
    // default both to benign resolutions so every test can mount cleanly.
    vi.mocked(gateway.onWorldUpdated).mockResolvedValue(vi.fn());
    // The backend answers with the speed the world now runs at.
    vi.mocked(gateway.setSimSpeed).mockImplementation((speed) => Promise.resolve(cadence(speed)));
    vi.mocked(gateway.beginBuild).mockResolvedValue(cadence("pause"));
    vi.mocked(gateway.endBuild).mockResolvedValue(cadence("pause"));
    // Nothing is saved unless a test says so.
    vi.mocked(gateway.getSaveSlot).mockResolvedValue({ state: { kind: "empty" }, can_load: false });
  });

  // ── Initial load ────────────────────────────────────────────────────────

  // Regression: React StrictMode double-invokes the mount effect (mount →
  // cleanup → mount). A re-entrancy guard in `useMainState.run` once dropped
  // the second fetch while the first — already invalidated by its cleanup —
  // was in flight, so `world` never populated and the UI stuck on "Loading
  // world...". Rendering under StrictMode reproduces that double-mount.
  it("loads the world under StrictMode's double-mount", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());

    render(
      <StrictMode>
        <Main />
      </StrictMode>,
    );

    expect(await screen.findByTestId("main-ship-ship1")).toBeInTheDocument();
    expect(screen.queryByText("Loading world...")).not.toBeInTheDocument();
  });

  // ── TODO-003: each idle ship is offered the lines it may take ────────────

  // What the backend sends an idle ship: one line it may take, one it may not.
  const OPTIONS: LineEligibility[] = [
    { line_id: "line-alpha", line_name: "Alpha Loop", eligible: true, blocker: null },
    {
      line_id: "line-beta",
      line_name: "Beta Circuit",
      eligible: false,
      blocker: { kind: "missing-capabilities", missing: ["deep-space"] },
    },
  ];

  it("TODO-003: an idle ship offers one assign button per line it is given", async () => {
    const snapshot = makeSnapshot({
      ships: [makeShip({ kind: "IdleAtBody", body_id: "earth" }, { line_options: OPTIONS })],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    // Button id per F25 convention: {feature}-assign-{ship-id}-{line-id}
    const eligible = await screen.findByTestId("main-assign-ship1-line-alpha");
    expect(eligible).not.toBeDisabled();
    expect(eligible.textContent).toBe("Alpha Loop");
    expect(eligible).toHaveAccessibleName("Assign Pioneer to Alpha Loop");
    expect(screen.getByTestId("main-assign-ship1-line-beta")).toBeDisabled();
  });

  it("TODO-003: a line the ship cannot take shows the reason under its button", async () => {
    const snapshot = makeSnapshot({
      ships: [makeShip({ kind: "IdleAtBody", body_id: "earth" }, { line_options: OPTIONS })],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    const reason = await screen.findByTestId("main-blocker-reason-ship1-line-beta");
    expect(reason.textContent).toBe("Needs Deep space");
    const blocked = screen.getByTestId("main-assign-ship1-line-beta");
    expect(blocked).toHaveAccessibleDescription("Needs Deep space");
    fireEvent.click(blocked);
    expect(gateway.assignShipToLine).not.toHaveBeenCalled();
    expect(screen.queryByTestId("main-blocker-reason-ship1-line-alpha")).not.toBeInTheDocument();
  });

  it("TODO-003: a ship given no line shows no assign row", async () => {
    const snapshot = makeSnapshot({
      ships: [makeShip({ kind: "IdleAtBody", body_id: "earth" }, { line_options: [] })],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    await screen.findByTestId("main-ship-ship1");
    expect(screen.queryByTestId("main-assign-row-ship1")).not.toBeInTheDocument();
  });

  it("TODO-003: assigning names the ship whose button was clicked", async () => {
    const second = {
      ...makeShip({ kind: "IdleAtBody", body_id: "earth" }, { line_options: OPTIONS }),
      id: "ship2",
      name: "Voyager",
    };
    const snapshot = makeSnapshot({
      ships: [
        makeShip({ kind: "IdleAtBody", body_id: "earth" }, { line_options: OPTIONS }),
        second,
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);
    vi.mocked(gateway.assignShipToLine).mockResolvedValue(undefined);

    render(<Main />);

    fireEvent.click(await screen.findByTestId("main-assign-ship2-line-alpha"));

    await vi.waitFor(() => {
      expect(gateway.assignShipToLine).toHaveBeenCalledWith("ship2", "line-alpha");
    });
    expect(gateway.assignShipToLine).toHaveBeenCalledTimes(1);
  });

  it("TODO-003: a line lists the ships running it and carries no assign button", async () => {
    const snapshot = makeSnapshot({
      lines: [
        {
          id: "line-alpha",
          name: "Alpha Loop",
          route_ids: ["r1", "r2"],
          leg_count: 2,
          requires: ["atmospheric"],
          ship_names: ["Pioneer", "Voyager"],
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
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    const running = await screen.findByTestId("main-line-ships-line-alpha");
    expect(running.textContent).toBe("Running: Pioneer, Voyager");
    expect(screen.getByTestId("main-line-ships-line-beta").textContent).toBe(
      "No ship on this line",
    );
    const lineCard = screen.getByTestId("main-line-line-alpha");
    expect(within(lineCard).queryByRole("button")).not.toBeInTheDocument();
  });

  // ── LIN-045: unassign control when a ship is assigned to a line ─────────

  it("shows an unassign button when the ship is Loading on a line", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip({
          kind: "Loading",
          line_id: "line-alpha",
          route_id: "r1",
          body_id: "earth",
          dwell_ticks: 0,
        }),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    const unassignBtn = await screen.findByTestId("main-unassign-ship1");
    expect(unassignBtn).toBeInTheDocument();
  });

  it("shows an unassign button when the ship is InTransit on a line", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip({
          kind: "InTransit",
          line_id: "line-alpha",
          route_id: "r1",
          from_body_id: "earth",
          to_body_id: "earth-station",
          progress_ticks: 1,
          duration_ticks: 3,
        }),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    const unassignBtn = await screen.findByTestId("main-unassign-ship1");
    expect(unassignBtn).toBeInTheDocument();
  });

  it("does not show an unassign button when the ship is idle (not assigned)", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    // Snapshot has ship1 as IdleAtBody — no active line assignment

    render(<Main />);

    await screen.findByTestId("main-ship-ship1"); // wait for world load
    expect(screen.queryByTestId("main-unassign-ship1")).not.toBeInTheDocument();
  });

  // ── Ship cycle status (LIN-061) ─────────────────────────────────────────

  it("renders the ship cycle status when the ship is Loading", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip({
          kind: "Loading",
          line_id: "line-alpha",
          route_id: "r1",
          body_id: "earth",
          dwell_ticks: 0,
        }),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    // The ship status element must be visible with position-in-cycle text
    const statusEl = await screen.findByTestId("main-ship-status-ship1");
    expect(statusEl).toBeInTheDocument();
    // The status string includes the line name (resolved from snapshot)
    expect(statusEl.textContent).toMatch(/Alpha Loop/);
  });

  // ── Clicking assign calls the gateway ────────────────────────────────────

  // ── Clicking unassign calls the gateway ─────────────────────────────────

  it("calls unassignShip with the ship id when unassign is clicked", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip({
          kind: "Loading",
          line_id: "line-alpha",
          route_id: "r1",
          body_id: "earth",
          dwell_ticks: 0,
        }),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);
    vi.mocked(gateway.unassignShip).mockResolvedValue(undefined);

    render(<Main />);

    const unassignBtn = await screen.findByTestId("main-unassign-ship1");
    fireEvent.click(unassignBtn);

    await vi.waitFor(() => {
      expect(gateway.unassignShip).toHaveBeenCalledWith("ship1");
    });
  });

  // ── SHB-062: fleet display shows blocks + age ───────────────────────────

  it("renders each ship's engine, payload, and age", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());

    render(<Main />);

    const card = await screen.findByTestId("main-ship-ship1");
    expect(card.textContent).toContain("Tsiolkovsky Dynamics TD-1 Pioneer Mk I");
    expect(card.textContent).toContain("Passenger · size 1 · cap 10");
    expect(card.textContent).toContain("Age 0");
  });

  // ── SHB-063: scrap offered only on an idle ship ─────────────────────────

  it("scraps an idle ship only after the inline confirm step", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    vi.mocked(gateway.scrapShip).mockResolvedValue(undefined);

    render(<Main />);

    // First click only arms the confirm — no gateway call yet.
    const scrapBtn = await screen.findByTestId("main-scrap-ship1");
    fireEvent.click(scrapBtn);
    expect(gateway.scrapShip).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId("main-scrap-confirm-ship1"));
    await vi.waitFor(() => {
      expect(gateway.scrapShip).toHaveBeenCalledWith("ship1");
    });
  });

  it("cancels the scrap confirm without calling the gateway", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());

    render(<Main />);

    fireEvent.click(await screen.findByTestId("main-scrap-ship1"));
    fireEvent.click(screen.getByTestId("main-scrap-cancel-ship1"));

    expect(screen.getByTestId("main-scrap-ship1")).toBeInTheDocument();
    expect(gateway.scrapShip).not.toHaveBeenCalled();
  });

  it("does not offer a scrap control for an assigned ship", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip({
          kind: "Loading",
          line_id: "line-alpha",
          route_id: "r1",
          body_id: "earth",
          dwell_ticks: 0,
        }),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    await screen.findByTestId("main-unassign-ship1");
    expect(screen.queryByTestId("main-scrap-ship1")).not.toBeInTheDocument();
  });

  // ── DEBT-019: the view shows what the backend says a ship may do ─────────

  it("DEBT-019: offers no scrap control for an idle ship the backend says cannot be scrapped", async () => {
    const snapshot = makeSnapshot({
      ships: [makeShip({ kind: "IdleAtBody", body_id: "earth" }, { can_scrap: false })],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    await screen.findByTestId("main-ship-ship1");
    expect(screen.queryByTestId("main-scrap-ship1")).not.toBeInTheDocument();
  });

  it("DEBT-019: offers no unassign control when the backend says the ship cannot be unassigned", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip(
          {
            kind: "Loading",
            line_id: "line-alpha",
            route_id: "r1",
            body_id: "earth",
            dwell_ticks: 0,
          },
          { can_unassign: false },
        ),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    await screen.findByTestId("main-ship-ship1");
    expect(screen.queryByTestId("main-unassign-ship1")).not.toBeInTheDocument();
  });

  it("SHB-069: a ship shows each capability it reports, and none when it reports none", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip(
          { kind: "IdleAtBody", body_id: "earth" },
          { capabilities: ["atmospheric", "deep-space"] },
        ),
        makeShip(
          { kind: "IdleAtBody", body_id: "earth" },
          { id: "ship2", name: "Voyager", capabilities: [] },
        ),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    expect(await screen.findByTestId("main-ship-capability-ship1-atmospheric")).toHaveTextContent(
      "Atmospheric",
    );
    expect(screen.getByTestId("main-ship-capability-ship1-deep-space")).toHaveTextContent(
      "Deep space",
    );
    expect(screen.queryByTestId("main-ship-capability-ship2-atmospheric")).not.toBeInTheDocument();
  });

  it("LIN-065: a line shows what the backend says it needs, and nothing when it needs none", async () => {
    const snapshot = makeSnapshot({
      lines: [
        {
          id: "line-alpha",
          name: "Alpha Loop",
          route_ids: ["r1", "r2"],
          leg_count: 2,
          // Not what its routes need: the view shows the report, and works out nothing.
          requires: ["atmospheric", "deep-space"],
          ship_names: [],
        },
        {
          id: "line-beta",
          name: "Beta Circuit",
          route_ids: ["r1", "r2"],
          leg_count: 2,
          requires: [],
          ship_names: [],
        },
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    expect(await screen.findByTestId("main-line-requires-line-alpha")).toHaveTextContent(
      "Needs: Atmospheric, Deep space",
    );
    expect(screen.queryByTestId("main-line-requires-line-beta")).not.toBeInTheDocument();
  });

  it("LIN-045: an unassign the view allowed and the backend refuses says why", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip({
          kind: "Loading",
          line_id: "line-alpha",
          route_id: "r1",
          body_id: "earth",
          dwell_ticks: 0,
        }),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);
    vi.mocked(gateway.unassignShip).mockRejectedValue(
      new CommandRefused({ code: "ShipNotAssigned", ship_id: "ship1" }),
    );

    render(<Main />);
    fireEvent.click(await screen.findByTestId("main-unassign-ship1"));

    expect(await screen.findByRole("alert")).toHaveTextContent("This ship runs no line.");
  });

  it("LIN-066: until a world is reported, a loading note stands for the map and no panel", () => {
    vi.mocked(gateway.getWorldSnapshot).mockReturnValue(new Promise(() => {}));

    render(<Main />);

    expect(screen.getByText("Loading world...")).toBeVisible();
    expect(screen.queryByTestId("space-canvas")).not.toBeInTheDocument();
    expect(screen.queryByTestId("main-tab-fleet")).not.toBeInTheDocument();
  });

  it("LIN-067 / LIN-069: a new world leaves the tab, and a rejection shows under any tab", async () => {
    const ships = [makeShip({ kind: "IdleAtBody", body_id: "earth" }, { can_scrap: true })];
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot({ ships }));
    vi.mocked(gateway.scrapShip).mockRejectedValue(new Error("refused"));

    render(<Main />);
    fireEvent.click(await screen.findByTestId("main-scrap-ship1"));
    fireEvent.click(screen.getByTestId("main-scrap-confirm-ship1"));
    fireEvent.click(screen.getByTestId("main-tab-lines"));
    expect(await screen.findByRole("alert")).toBeVisible();

    const pushWorld = vi.mocked(gateway.onWorldUpdated).mock.calls[0]?.[0];
    act(() => pushWorld?.(makeSnapshot({ ships, tick: 99 })));

    expect(screen.getByText("99")).toBeVisible();
    expect(screen.getByTestId("main-tab-lines")).toHaveAttribute("aria-selected", "true");
  });

  describe("what the player chose", () => {
    const inSight = vi.fn();
    beforeEach(() => {
      inSight.mockClear();
      // jsdom scrolls nothing: the rows asked into sight are recorded.
      Element.prototype.scrollIntoView = function (this: Element) {
        inSight(this.getAttribute("data-testid"));
      };
      vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(
        makeSnapshot({
          ships: [
            makeShip({ kind: "IdleAtBody", body_id: "earth" }),
            makeShip({ kind: "IdleAtBody", body_id: "earth" }, { id: "ship2" }),
          ],
          market: {
            resource_name: "water ice",
            rows: ["earth", "moon"].map((body_id) => ({
              body_id,
              body_name: body_id,
              flow: { kind: "none" },
              stock: 0,
              price: 1,
              trend: "steady",
            })),
            last_delivery: null,
          },
        }),
      );
    });

    const map = () => screen.getByTestId("space-canvas").getAttribute("data-chosen");
    const pressed = () =>
      [...document.querySelectorAll("[aria-pressed=true]")].map((control) => control.id);

    it("LIN-072 / LIN-073: a click on the map opens the tab and marks the row", async () => {
      render(<Main />);

      fireEvent.click(await screen.findByText("click on Earth"));
      expect(screen.getByTestId("main-tab-market")).toHaveAttribute("aria-selected", "true");
      expect(pressed()).toEqual(["main-market-choose-earth"]);
      expect(screen.getByTestId("main-market-row-earth")).toHaveClass("outline-accent");
      expect(inSight.mock.calls).toEqual([["main-market-row-earth"]]);

      // Again, from another tab: still chosen, and its tab is back.
      fireEvent.click(screen.getByTestId("main-tab-lines"));
      fireEvent.click(screen.getByText("click on Earth"));
      expect(screen.getByTestId("main-tab-market")).toHaveAttribute("aria-selected", "true");
      expect(pressed()).toEqual(["main-market-choose-earth"]);

      fireEvent.click(screen.getByText("click on Ship 2"));
      expect(screen.getByTestId("main-tab-fleet")).toHaveAttribute("aria-selected", "true");
      expect(pressed()).toEqual(["main-ship-choose-ship2"]);
      expect(screen.getByTestId("main-ship-ship2")).toHaveClass("border-l-accent");
      expect(inSight).toHaveBeenLastCalledWith("main-ship-ship2");

      fireEvent.click(screen.getByText("click on the empty map"));
      expect(pressed()).toEqual([]);
      expect(screen.getByTestId("main-tab-fleet")).toHaveAttribute("aria-selected", "true");
    });

    it("LIN-074: a name in the panel chooses, and chooses nothing when used again", async () => {
      render(<Main />);

      const name = await screen.findByTestId("main-ship-choose-ship2");
      fireEvent.click(name);
      expect(map()).toBe('{"kind":"ship","id":"ship2"}');
      fireEvent.click(name);
      expect(map()).toBe("null");

      fireEvent.click(screen.getByTestId("main-market-choose-moon"));
      expect(map()).toBe('{"kind":"body","id":"moon"}');
      fireEvent.click(screen.getByTestId("main-market-choose-moon"));
      expect(map()).toBe("null");
    });

    it("LIN-076: a chosen ship that leaves the fleet is no longer marked", async () => {
      render(<Main />);
      fireEvent.click(await screen.findByText("click on Ship 2"));
      expect(pressed()).toEqual(["main-ship-choose-ship2"]);

      const pushWorld = vi.mocked(gateway.onWorldUpdated).mock.calls[0]?.[0];
      act(() =>
        pushWorld?.(makeSnapshot({ ships: [makeShip({ kind: "IdleAtBody", body_id: "earth" })] })),
      );

      expect(pressed()).toEqual([]);
    });

    it("LIN-075: the game is told nothing of a choice", async () => {
      render(<Main />);
      await screen.findByText("click on Earth");
      const asked = () =>
        Object.values(gateway).flatMap((call) =>
          vi.isMockFunction(call) ? [call.mock.calls.length] : [],
        );
      const before = asked();
      expect(before.length).toBeGreaterThan(5);

      fireEvent.click(screen.getByText("click on Earth"));
      fireEvent.click(screen.getByText("click on Ship 2"));
      fireEvent.click(screen.getByTestId("main-market-choose-moon"));
      fireEvent.click(screen.getByText("click on the empty map"));

      expect(asked()).toEqual(before);
    });

    it("LIN-076: a confirmed load ends the choice", async () => {
      vi.mocked(gateway.getSaveSlot).mockResolvedValue({
        state: { kind: "saved", tick: 3 },
        can_load: true,
      });
      render(<Main />);
      fireEvent.click(await screen.findByText("click on Ship 2"));

      fireEvent.click(await screen.findByTestId("main-load"));
      expect(map()).not.toBe("null");
      fireEvent.click(screen.getByTestId("main-load-confirm"));
      expect(map()).toBe("null");
      await vi.waitFor(() => expect(gateway.loadGame).toHaveBeenCalledTimes(1));
    });
  });

  it("LIN-068: every action of a ship is in the same place of its row", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(
      makeSnapshot({
        ships: [
          makeShip({ kind: "IdleAtBody", body_id: "earth" }, { can_scrap: true }),
          makeShip({ kind: "IdleAtBody", body_id: "earth" }, { id: "ship2", can_unassign: true }),
          makeShip(
            { kind: "IdleAtBody", body_id: "earth" },
            { id: "ship3", can_unassign: false, parks_on_arrival: true },
          ),
        ],
      }),
    );

    render(<Main />);

    const action = async (ship: string) => screen.findByTestId(`main-ship-action-${ship}`);
    expect(await action("ship1")).toContainElement(screen.getByTestId("main-scrap-ship1"));
    expect(await action("ship2")).toContainElement(screen.getByTestId("main-unassign-ship2"));
    expect(await action("ship3")).toContainElement(screen.getByTestId("main-parking-ship3"));
    fireEvent.click(screen.getByTestId("main-scrap-ship1"));
    expect(await action("ship1")).toContainElement(screen.getByTestId("main-scrap-confirm-ship1"));
    expect(await action("ship1")).toContainElement(screen.getByTestId("main-scrap-cancel-ship1"));
  });

  it("LIN-070: a scrap to confirm still waits after a look at another tab", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(
      makeSnapshot({
        ships: [makeShip({ kind: "IdleAtBody", body_id: "earth" }, { can_scrap: true })],
      }),
    );

    render(<Main />);
    fireEvent.click(await screen.findByTestId("main-scrap-ship1"));
    fireEvent.click(screen.getByTestId("main-tab-lines"));
    expect(screen.getByTestId("main-scrap-confirm-ship1")).not.toBeVisible();
    fireEvent.click(screen.getByTestId("main-tab-fleet"));

    expect(screen.getByTestId("main-scrap-confirm-ship1")).toBeVisible();
  });

  it("LIN-064: a ship reported as to park on arrival says so where its unassign control was", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip(
          {
            kind: "InTransit",
            line_id: "line-alpha",
            route_id: "r1",
            from_body_id: "earth",
            to_body_id: "earth-station",
            progress_ticks: 1,
            duration_ticks: 3,
          },
          { can_unassign: false, parks_on_arrival: true },
        ),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    expect(await screen.findByTestId("main-parking-ship1")).toHaveTextContent("Parking on arrival");
    expect(screen.queryByTestId("main-unassign-ship1")).not.toBeInTheDocument();
  });

  it("LIN-064: the notice follows the report, not the ship's activity", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip({ kind: "IdleAtBody", body_id: "earth" }, { parks_on_arrival: true }),
        makeShip(
          {
            kind: "InTransit",
            line_id: "line-alpha",
            route_id: "r1",
            from_body_id: "earth",
            to_body_id: "earth-station",
            progress_ticks: 1,
            duration_ticks: 3,
          },
          { id: "ship2", name: "Voyager" },
        ),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    expect(await screen.findByTestId("main-parking-ship1")).toBeInTheDocument();
    expect(screen.queryByTestId("main-parking-ship2")).not.toBeInTheDocument();
    expect(screen.getByTestId("main-unassign-ship2")).toBeInTheDocument();
  });

  it("DEBT-019: offers unassign and no scrap for an idle ship when the flags say so", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip(
          { kind: "IdleAtBody", body_id: "earth" },
          { can_scrap: false, can_unassign: true },
        ),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    expect(await screen.findByTestId("main-unassign-ship1")).toBeInTheDocument();
    expect(screen.queryByTestId("main-scrap-ship1")).not.toBeInTheDocument();
  });

  it("DEBT-019: names the line the backend says the ship runs", async () => {
    const snapshot = makeSnapshot({
      ships: [makeShip({ kind: "IdleAtBody", body_id: "earth" }, { line_name: "Gamma Run" })],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    const status = await screen.findByTestId("main-ship-status-ship1");
    expect(status.textContent).toContain("Gamma Run");
  });

  // ── LIN-061: the progress shown is the backend's figure ──────────────────

  it("LIN-061: the progress bar is as wide as the backend says, whatever the tick counts", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip(
          {
            kind: "InTransit",
            line_id: "line-alpha",
            route_id: "r1",
            from_body_id: "earth",
            to_body_id: "earth-station",
            progress_ticks: 1,
            duration_ticks: 3,
          },
          { leg_progress_percent: 80 },
        ),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    const bar = await screen.findByTestId("main-ship-progress-ship1");
    expect(bar).toHaveStyle({ width: "80%" });
  });

  // ── Tick speed control (replaces the manual advance-tick button) ─────────

  it("renders the four speed controls with pause active by default", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());

    render(<Main />);

    await screen.findByTestId("simulation-speed-pause");
    for (const speed of ["pause", "slow", "medium", "fast"]) {
      expect(screen.getByTestId(`simulation-speed-${speed}`)).toBeInTheDocument();
    }
    await vi.waitFor(() =>
      expect(screen.getByTestId("simulation-speed-pause")).toHaveAttribute("aria-checked", "true"),
    );
    expect(screen.getByTestId("simulation-speed-fast")).toHaveAttribute("aria-checked", "false");
  });

  it("marks the selected speed active when clicked", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());

    render(<Main />);

    const fast = await screen.findByTestId("simulation-speed-fast");
    fireEvent.click(fast);

    await vi.waitFor(() => expect(fast).toHaveAttribute("aria-checked", "true"));
    expect(screen.getByTestId("simulation-speed-pause")).toHaveAttribute("aria-checked", "false");
  });

  it("DEBT-020: highlights the speed the backend reports, not a local default", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    vi.mocked(gateway.endBuild).mockResolvedValue(cadence("medium"));

    render(<Main />);

    const medium = await screen.findByTestId("simulation-speed-medium");
    await vi.waitFor(() => expect(medium).toHaveAttribute("aria-checked", "true"));
    expect(screen.getByTestId("simulation-speed-pause")).toHaveAttribute("aria-checked", "false");
  });

  it("ENG-027: hands the map the tick period the backend answers, and none at pause", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    vi.mocked(gateway.endBuild).mockResolvedValue(cadence("medium"));

    render(<Main />);

    const canvas = await screen.findByTestId("space-canvas");
    await vi.waitFor(() => expect(canvas).toHaveAttribute("data-tick-period", "500"));

    fireEvent.click(screen.getByTestId("simulation-speed-pause"));
    await vi.waitFor(() => expect(canvas).toHaveAttribute("data-tick-period", "none"));
  });

  it("DEBT-005: a refused command shows its sentence, not its code", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip(
          { kind: "IdleAtBody", body_id: "earth" },
          {
            line_options: [
              { line_id: "line-alpha", line_name: "Alpha Loop", eligible: true, blocker: null },
            ],
          },
        ),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);
    vi.mocked(gateway.assignShipToLine).mockRejectedValue(
      new CommandRefused({
        code: "ShipNotAtLineStop",
        ship_body_id: "moon",
        ship_body_name: "Moon",
      }),
    );

    render(<Main />);
    fireEvent.click(await screen.findByTestId("main-assign-ship1-line-alpha"));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "The ship is at Moon, which is not a stop on this line.",
    );
  });

  // ── Market (MKT-060 to MKT-063) ───────────────────────────────────────────

  it("MKT-060 / MKT-061: the market panel shows each body's flow, stock and price as sent", async () => {
    const snapshot = makeSnapshot({
      market: {
        resource_name: "water ice",
        rows: [
          {
            body_id: "earth",
            body_name: "Terra",
            flow: { kind: "produces", per_tick: 4 },
            stock: 1140,
            price: 42,
            trend: "up",
          },
          {
            body_id: "earth-station",
            body_name: "High Dock",
            flow: { kind: "uses", per_tick: 3 },
            stock: 110,
            price: 190,
            trend: "down",
          },
          {
            body_id: "moon",
            body_name: "Luna",
            flow: { kind: "none" },
            stock: 0,
            price: 400,
            trend: "steady",
          },
        ],
        last_delivery: null,
      },
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    const panel = await screen.findByTestId("main-market");
    expect(panel).not.toBeVisible();
    fireEvent.click(screen.getByTestId("main-tab-market"));
    expect(panel).toBeVisible();
    expect(panel).toHaveTextContent("Market — water ice");
    const earth = screen.getByTestId("main-market-row-earth");
    expect(earth).toHaveTextContent("Terra");
    expect(earth).toHaveTextContent("Produces 4 / tick");
    expect(earth).toHaveTextContent("1,140");
    expect(earth).toHaveTextContent("$42");
    expect(screen.getByTestId("main-market-trend-earth")).toHaveAccessibleName("rising");
    expect(screen.getByTestId("main-market-trend-earth")).toHaveTextContent("▲");

    const station = screen.getByTestId("main-market-row-earth-station");
    expect(station).toHaveTextContent("High Dock");
    expect(station).toHaveTextContent("Uses 3 / tick");
    expect(screen.getByTestId("main-market-trend-earth-station")).toHaveAccessibleName("falling");
    expect(screen.getByTestId("main-market-trend-earth-station")).toHaveTextContent("▼");
    expect(station).toHaveTextContent("110");
    expect(station).toHaveTextContent("$190");
    // The rows come in the order the backend sent them.
    const order = within(panel)
      .getAllByRole("row")
      .slice(1)
      .map((row) => row.getAttribute("data-testid"));
    expect(order).toEqual([
      "main-market-row-earth",
      "main-market-row-earth-station",
      "main-market-row-moon",
    ]);

    expect(screen.getByTestId("main-market-row-moon")).toHaveTextContent("No flow");
    expect(screen.queryByTestId("main-market-trend-moon")).not.toBeInTheDocument();
    expect(screen.queryByTestId("main-market-delivery")).not.toBeInTheDocument();
  });

  it("MKT-062: the latest delivery is worded from the figures the backend sent", async () => {
    // Figures no rule would give (310 − 40 on 50 units is not 13,499) and a
    // resource of another name: nothing here can be worked out by the view.
    const snapshot = makeSnapshot({
      ships: [makeShip({ kind: "IdleAtBody", body_id: "earth" }, { cargo_units: 7 })],
      market: {
        resource_name: "helium-3",
        rows: [],
        last_delivery: {
          ship_name: "Ship 2",
          body_name: "Earth Space Station",
          units: 50,
          bought_at: 40,
          sold_at: 310,
          earned: 13499,
        },
      },
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    expect(await screen.findByTestId("main-market-delivery")).toHaveTextContent(
      "Last delivery: Ship 2 sold 50 helium-3 at Earth Space Station — bought at $40, sold at $310 +$13,499",
    );
    expect(screen.getByTestId("main-market")).toHaveTextContent("Market — helium-3");
    expect(screen.getByTestId("main-ship-cargo-ship1")).toHaveTextContent("Carrying 7 helium-3");
  });

  it.each([
    [false, -1, "text-slate-100"],
    [true, 1, "text-loss"],
  ])(
    "SHB-071: reported in debt %s, the balance of %i is in %s",
    async (in_debt, credits, colour) => {
      // Each balance contradicts the verdict: only the verdict may count.
      vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(
        makeSnapshot({
          ships: [makeShip({ kind: "IdleAtBody", body_id: "earth" })],
          credits,
          in_debt,
        }),
      );

      const { container } = render(<Main />);
      await screen.findByTestId("main-ship-ship1");

      expect(container.querySelector("#main-credits")).toHaveClass(colour);
    },
  );

  it("SHB-071: the build view opened from the main view marks the debt too", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(
      makeSnapshot({
        ships: [makeShip({ kind: "IdleAtBody", body_id: "earth" })],
        in_debt: true,
      }),
    );

    const { container } = render(<Main />);
    fireEvent.click(await screen.findByTestId("build-fab"));

    expect(container.querySelector("#build-credits")).toHaveClass("text-loss");
  });

  it.each([
    [{ kind: "idle", body_name: "Ceres" } as const, "■", "text-idle"],
    [
      { kind: "loading", body_name: "Ceres", route_name: "Ceres -> Vesta" } as const,
      "◆",
      "text-loading",
    ],
    [
      {
        kind: "in-transit",
        from_name: "Ceres",
        to_name: "Vesta",
        progress_ticks: 1,
        duration_ticks: 3,
      } as const,
      "▶",
      "text-transit",
    ],
  ])("#123: a ship that is $kind has its sign and its colour", async (activity, sign, colour) => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(
      makeSnapshot({ ships: [makeShip({ kind: "IdleAtBody", body_id: "earth" }, { activity })] }),
    );

    render(<Main />);

    const state = within(await screen.findByTestId("main-ship-status-ship1")).getByText(sign);
    expect(state.parentElement).toHaveClass(colour);
  });

  it("MKT-063: a ship card says what the ship carries, and nothing when its hold is empty", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip({ kind: "IdleAtBody", body_id: "earth" }, { cargo_units: 10 }),
        { ...makeShip({ kind: "IdleAtBody", body_id: "earth" }), id: "ship2", name: "Second" },
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    expect(await screen.findByTestId("main-ship-cargo-ship1")).toHaveTextContent(
      "Carrying 10 water ice",
    );
    expect(screen.queryByTestId("main-ship-cargo-ship2")).not.toBeInTheDocument();
  });

  // ── Save and load (SAV-060 to SAV-062) ───────────────────────────────────

  it("SAV-060: with nothing saved, the view says so and offers no load", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());

    render(<Main />);

    expect(await screen.findByTestId("main-save-status")).toHaveTextContent("No saved game");
    expect(screen.getByTestId("main-load")).toBeDisabled();
    expect(screen.getByTestId("main-save")).toBeEnabled();
  });

  it("SAV-064: load is offered on the backend's verdict, not on what the slot looks like", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    vi.mocked(gateway.getSaveSlot).mockResolvedValue({
      state: { kind: "saved", tick: 17 },
      can_load: false,
    });

    render(<Main />);

    expect(await screen.findByTestId("main-save-status")).toHaveTextContent(
      "Game saved at tick 17",
    );
    expect(screen.getByTestId("main-load")).toBeDisabled();
  });

  it("SAV-060: saving shows the slot the backend answers", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    vi.mocked(gateway.saveGame).mockResolvedValue({
      state: { kind: "saved", tick: 42 },
      can_load: true,
    });

    render(<Main />);
    fireEvent.click(await screen.findByTestId("main-save"));

    await vi.waitFor(() =>
      expect(screen.getByTestId("main-save-status")).toHaveTextContent("Game saved at tick 42"),
    );
    expect(screen.getByTestId("main-load")).toBeEnabled();
  });

  it("SAV-061: a load is asked for only after a confirmation that says what it replaces", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    vi.mocked(gateway.getSaveSlot).mockResolvedValue({
      state: { kind: "saved", tick: 17 },
      can_load: true,
    });
    vi.mocked(gateway.loadGame).mockResolvedValue(cadence("pause"));

    render(<Main />);
    await vi.waitFor(() => expect(screen.getByTestId("main-load")).toBeEnabled());
    fireEvent.click(screen.getByTestId("main-load"));

    expect(gateway.loadGame).not.toHaveBeenCalled();
    expect(screen.getByTestId("main-save-status")).toHaveTextContent(
      "Loading replaces the current game with the one saved at tick 17",
    );

    fireEvent.click(screen.getByTestId("main-load-cancel"));
    expect(gateway.loadGame).not.toHaveBeenCalled();
    expect(screen.getByTestId("main-save-status")).toHaveTextContent("Game saved at tick 17");

    fireEvent.click(screen.getByTestId("main-load"));
    fireEvent.click(screen.getByTestId("main-load-confirm"));
    await vi.waitFor(() => expect(gateway.loadGame).toHaveBeenCalledOnce());
    expect(screen.getByTestId("main-load")).toBeInTheDocument();
  });

  it("SAV-062 / SAV-066: a refused load says the game is unchanged, and the slot is asked for again", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    vi.mocked(gateway.getSaveSlot).mockResolvedValue({
      state: { kind: "saved", tick: 17 },
      can_load: true,
    });
    vi.mocked(gateway.loadGame).mockRejectedValue(new CommandRefused({ code: "SaveUnreadable" }));

    render(<Main />);
    await vi.waitFor(() => expect(screen.getByTestId("main-load")).toBeEnabled());
    // By the time the load is refused the slot no longer holds what was shown.
    vi.mocked(gateway.getSaveSlot).mockResolvedValue({
      state: { kind: "unreadable" },
      can_load: true,
    });
    fireEvent.click(screen.getByTestId("main-load"));
    fireEvent.click(screen.getByTestId("main-load-confirm"));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "This saved game cannot be read. The current game is unchanged.",
    );
    expect(screen.getByTestId("main-save-status")).toHaveTextContent(
      "The saved game cannot be read",
    );
  });

  it("SAV-065: keyboard focus follows the confirmation, and the status line is announced", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    vi.mocked(gateway.getSaveSlot).mockResolvedValue({
      state: { kind: "saved", tick: 17 },
      can_load: true,
    });

    render(<Main />);
    await vi.waitFor(() => expect(screen.getByTestId("main-load")).toBeEnabled());
    expect(screen.getByTestId("main-save-status")).toHaveAttribute("role", "status");

    fireEvent.click(screen.getByTestId("main-load"));
    const confirm = screen.getByTestId("main-load-confirm");
    expect(confirm).toHaveFocus();
    expect(confirm).toHaveAttribute("aria-describedby", "main-save-status");

    fireEvent.click(screen.getByTestId("main-load-cancel"));
    expect(screen.getByTestId("main-load")).toHaveFocus();
  });

  it("SAV-065: focus comes back to Load once a confirmed load has finished", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    vi.mocked(gateway.getSaveSlot).mockResolvedValue({
      state: { kind: "saved", tick: 17 },
      can_load: true,
    });
    let finish: (answer: Cadence) => void = () => {};
    vi.mocked(gateway.loadGame).mockReturnValue(
      new Promise((resolve) => {
        finish = resolve;
      }),
    );

    render(<Main />);
    await vi.waitFor(() => expect(screen.getByTestId("main-load")).toBeEnabled());
    fireEvent.click(screen.getByTestId("main-load"));
    fireEvent.click(screen.getByTestId("main-load-confirm"));

    // SAV-067: while the load is in flight nothing can be asked for twice.
    expect(screen.getByTestId("main-load")).toBeDisabled();
    expect(screen.getByTestId("main-save")).toBeDisabled();

    finish(cadence("pause"));
    await vi.waitFor(() => expect(screen.getByTestId("main-load")).toHaveFocus());
  });

  it("SAV-063: nothing about the slot is shown before it is reported", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    vi.mocked(gateway.getSaveSlot).mockReturnValue(new Promise(() => {}));

    render(<Main />);

    await screen.findByTestId("main-ship-ship1");
    expect(screen.queryByTestId("main-save")).not.toBeInTheDocument();
    expect(screen.queryByTestId("main-load")).not.toBeInTheDocument();
    expect(screen.queryByTestId("main-save-status")).not.toBeInTheDocument();
  });

  it("SAV-061: confirming a load of an unreadable slot names no tick", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    vi.mocked(gateway.getSaveSlot).mockResolvedValue({
      state: { kind: "unreadable" },
      can_load: true,
    });

    render(<Main />);
    await vi.waitFor(() => expect(screen.getByTestId("main-load")).toBeEnabled());
    expect(screen.getByTestId("main-save-status")).toHaveTextContent(
      "The saved game cannot be read",
    );
    fireEvent.click(screen.getByTestId("main-load"));

    expect(screen.getByTestId("main-save-status")).toHaveTextContent(
      "Loading replaces the current game with the saved one",
    );
  });

  it("SAV-062: a refused save says why", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    vi.mocked(gateway.saveGame).mockRejectedValue(new CommandRefused({ code: "SaveFailed" }));

    render(<Main />);
    fireEvent.click(await screen.findByTestId("main-save"));

    expect(await screen.findByRole("alert")).toHaveTextContent("The game could not be saved.");
  });

  it("ENG-035: offers no speed control before the backend has answered", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    vi.mocked(gateway.endBuild).mockReturnValue(new Promise(() => {}));

    render(<Main />);

    await screen.findByTestId("main-ship-ship1");
    expect(screen.queryByRole("radiogroup")).not.toBeInTheDocument();
  });

  it("LIN-018: an assign button carries the line name the backend sent", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip(
          { kind: "IdleAtBody", body_id: "earth" },
          {
            line_options: [
              { line_id: "line-alpha", line_name: "Gamma Run", eligible: true, blocker: null },
            ],
          },
        ),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    const assign = await screen.findByTestId("main-assign-ship1-line-alpha");
    expect(assign).toHaveTextContent("Gamma Run");
    expect(assign).toHaveAccessibleName("Assign Pioneer to Gamma Run");
  });

  it("LIN-061: the card shows the activity and tick counts the backend sent, not the state's", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip(
          { kind: "IdleAtBody", body_id: "earth" },
          {
            activity: {
              kind: "in-transit",
              from_name: "Ceres",
              to_name: "Vesta",
              progress_ticks: 4,
              duration_ticks: 9,
            },
          },
        ),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    const card = await screen.findByTestId("main-ship-ship1");
    expect(screen.getByTestId("main-ship-status-ship1")).toHaveTextContent(
      "In transit Ceres → Vesta",
    );
    expect(card).toHaveTextContent("4 / 9");
  });

  it("LIN-063: an idle ship shows the body name the backend sent", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip(
          { kind: "IdleAtBody", body_id: "earth" },
          { activity: { kind: "idle", body_name: "Ceres" } },
        ),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    expect(await screen.findByTestId("main-ship-status-ship1")).toHaveTextContent("Idle at Ceres");
  });

  it("LIN-018: the wrong-location reason names the body the backend sent", async () => {
    const snapshot = makeSnapshot({
      ships: [
        makeShip(
          { kind: "IdleAtBody", body_id: "earth" },
          {
            line_options: [
              {
                line_id: "line-alpha",
                line_name: "Alpha Loop",
                eligible: false,
                blocker: {
                  kind: "ship-not-at-line-stop",
                  ship_body_id: "earth",
                  ship_body_name: "Ceres",
                },
              },
            ],
          },
        ),
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    expect(await screen.findByTestId("main-blocker-reason-ship1-line-alpha")).toHaveTextContent(
      /Ceres/,
    );
  });

  it("ENG-035: lists the speeds the backend sends, in its order", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());
    vi.mocked(gateway.endBuild).mockResolvedValue({
      speed: "fast",
      tick_period_ms: 250,
      speeds: ["fast", "pause"],
    });

    render(<Main />);

    const fast = await screen.findByTestId("simulation-speed-fast");
    const listed = within(fast.parentElement as HTMLElement).getAllByRole("radio");
    expect(listed.map((button) => button.id)).toEqual([
      "simulation-speed-fast",
      "simulation-speed-pause",
    ]);
  });

  it("LIN-060: shows the leg count the backend sends, not the routes it could count", async () => {
    const snapshot = makeSnapshot({
      lines: [
        {
          id: "line-alpha",
          name: "Alpha Loop",
          route_ids: ["r1"],
          leg_count: 7,
          requires: ["atmospheric"],
          ship_names: [],
        },
      ],
    });
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(snapshot);

    render(<Main />);

    expect(await screen.findByTestId("main-line-line-alpha")).toHaveTextContent("7 legs");
  });

  // ── Build view (SHB-066): the view says when it opens and closes ─────────

  it("DEBT-020: opening the build view tells the backend a build begins, and pauses nothing itself", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());

    render(<Main />);

    fireEvent.click(await screen.findByTestId("build-fab"));

    expect(await screen.findByTestId("build-cancel")).toBeInTheDocument();
    expect(gateway.beginBuild).toHaveBeenCalledTimes(1);
    expect(gateway.setSimSpeed).not.toHaveBeenCalled();
  });

  it("DEBT-020: leaving the build view tells the backend the build ended and shows the speed it restores", async () => {
    vi.mocked(gateway.getWorldSnapshot).mockResolvedValue(makeSnapshot());

    render(<Main />);

    // The backend restores a speed the view never asked for: only its answer
    // can put the highlight there.
    vi.mocked(gateway.endBuild).mockResolvedValue(cadence("slow"));

    // Pick a running speed, then open + cancel the build view.
    fireEvent.click(await screen.findByTestId("simulation-speed-medium"));
    fireEvent.click(screen.getByTestId("build-fab"));
    fireEvent.click(await screen.findByTestId("build-cancel"));

    await vi.waitFor(() => {
      expect(screen.queryByTestId("build-cancel")).not.toBeInTheDocument();
    });
    expect(screen.getByTestId("build-fab")).toHaveFocus();
    // Once when the view started, once when the build view closed.
    expect(gateway.endBuild).toHaveBeenCalledTimes(2);
    // The interface asked for a speed once — the player's click — and restored none.
    expect(gateway.setSimSpeed).toHaveBeenCalledTimes(1);
    await vi.waitFor(() =>
      expect(screen.getByTestId("simulation-speed-slow")).toHaveAttribute("aria-checked", "true"),
    );
  });
});
