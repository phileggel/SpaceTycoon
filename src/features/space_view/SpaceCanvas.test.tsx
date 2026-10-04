import { render } from "@testing-library/react";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const pixi = vi.hoisted(() => ({ ticks: [] as Array<() => void> }));

vi.mock("@/infra/logger", () => ({
  logger: { info: vi.fn(), error: vi.fn(), warn: vi.fn(), debug: vi.fn() },
}));

// The PixiJS canvas needs WebGL. Under jsdom its elements render as plain tags
// that keep their props as attributes, and the frame callbacks are run by hand.
vi.mock("@pixi/react", () => ({
  Application: ({ children }: { children: ReactNode }) => <>{children}</>,
  extend: () => {},
  useTick: (frame: () => void) => {
    pixi.ticks.push(frame);
  },
  useApplication: () => ({ app: { screen: { width: 1000, height: 400 } }, isInitialised: true }),
}));

import type { FleetShip, WorldSnapshot } from "@/infra/gateway/world";
import { SpaceCanvas } from "./SpaceCanvas";

const SHUTTLE = "earth-station-shuttle";

function ship(id: string, state: FleetShip["state"], position: [number, number]): FleetShip {
  return {
    id,
    name: id,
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
    line_id: state.kind === "IdleAtBody" ? null : state.line_id,
    can_scrap: state.kind === "IdleAtBody",
    can_unassign: state.kind !== "IdleAtBody",
    leg_progress_percent: 0,
    position,
    line_options: [],
  };
}

// An idle ship the backend places part-way between the two bodies: a canvas
// that worked the place out from the ship's state would draw it on Earth.
function idleAt(position: [number, number]): FleetShip {
  return ship("ship1", { kind: "IdleAtBody", body_id: "earth" }, position);
}

// The station is listed first: a canvas that spread the bodies by their order
// in the list would draw it on the left.
function worldWith(ships: FleetShip[]): WorldSnapshot {
  return {
    tick: 0,
    credits: 0,
    bodies: [
      { id: "earth-station", name: "Earth Space Station", position: [40, 0] },
      { id: "earth", name: "Earth", position: [0, 0] },
    ],
    routes: [],
    ships,
    lines: [],
    engine_catalog: [],
    payload_catalog: [],
  };
}

/** The ship markers, in fleet order: the child containers without a label. */
function markers(container: HTMLElement): Array<{ x: number; y: number }> {
  return [...container.querySelectorAll("pixicontainer > pixicontainer")]
    .filter((node) => node.querySelector("pixitext") === null)
    .map((node) => node as unknown as { x: number; y: number });
}

function runFrame() {
  for (const frame of pixi.ticks.splice(0)) frame();
}

describe("SpaceCanvas", () => {
  beforeEach(() => {
    pixi.ticks.length = 0;
    // React reports Pixi's element names and function props as unknown DOM.
    vi.spyOn(console, "error").mockImplementation(() => {});
  });

  it("LIN-062: draws each body where the backend reports it, whatever their order", () => {
    const { container } = render(<SpaceCanvas world={worldWith([])} />);

    const earth = container.querySelector('pixitext[text="Earth"]');
    const station = container.querySelector('pixitext[text="Earth Space Station"]');
    expect(Number(earth?.getAttribute("x"))).toBeCloseTo(150);
    expect(Number(station?.getAttribute("x"))).toBeCloseTo(850);
  });

  it("LIN-062: draws a ship where the backend reports it, whatever its state says", () => {
    const { container } = render(<SpaceCanvas world={worldWith([idleAt([10, 0])])} />);

    runFrame();

    const [marker] = markers(container);
    expect(marker?.x).toBeCloseTo(325);
    expect(marker?.y).toBeCloseTo(200);
  });

  it("LIN-062: draws every ship, idle or not, each at its own reported place", () => {
    const fleet = [
      ship("idle", { kind: "IdleAtBody", body_id: "earth" }, [0, 0]),
      ship(
        "loading",
        {
          kind: "Loading",
          line_id: SHUTTLE,
          route_id: "station-to-earth",
          body_id: "earth-station",
          dwell_ticks: 1,
        },
        [40, 0],
      ),
      ship(
        "in-transit",
        {
          kind: "InTransit",
          line_id: SHUTTLE,
          route_id: "earth-to-station",
          from_body_id: "earth",
          to_body_id: "earth-station",
          progress_ticks: 1,
          duration_ticks: 4,
        },
        [10, 0],
      ),
    ];
    const { container } = render(<SpaceCanvas world={worldWith(fleet)} />);

    runFrame();

    expect(markers(container).map((marker) => Math.round(marker.x))).toEqual([150, 850, 325]);
  });

  it("LIN-062: eases the marker toward the next reported place", () => {
    const { container, rerender } = render(<SpaceCanvas world={worldWith([idleAt([10, 0])])} />);
    runFrame();

    rerender(<SpaceCanvas world={worldWith([idleAt([40, 0])])} />);
    runFrame();

    // One frame covers 12% of the way from 325 to 850.
    expect(markers(container)[0]?.x).toBeCloseTo(388);
  });
});
