import { render } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

type FrameCallback = (ticker: { elapsedMS: number }) => void;
const pixi = vi.hoisted(() => ({
  frames: new Set<FrameCallback>(),
  screen: { width: 1000, height: 400 },
}));

vi.mock("@/infra/logger", () => ({
  logger: { info: vi.fn(), error: vi.fn(), warn: vi.fn(), debug: vi.fn() },
}));

// The PixiJS canvas needs WebGL. Under jsdom its elements render as plain tags
// that keep their props as attributes, and the frame callbacks are run by hand.
vi.mock("@pixi/react", async () => {
  const { useEffect } = await import("react");
  return {
    Application: ({ children }: { children: ReactNode }) => <>{children}</>,
    extend: () => {},
    // Like the real hook: the callback is registered again whenever it changes.
    useTick: (frame: FrameCallback) => {
      useEffect(() => {
        pixi.frames.add(frame);
        return () => {
          pixi.frames.delete(frame);
        };
      }, [frame]);
    },
    useApplication: () => ({ app: { screen: pixi.screen }, isInitialised: true }),
  };
});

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
      age: 0,
    },
    payload: { id: "passenger-1", payload_type: "passenger", size: 1, capacity: 10, age: 0 },
    state,
    line_id: state.kind === "IdleAtBody" ? null : state.line_id,
    line_name: null,
    parks_on_arrival: false,
    capabilities: ["atmospheric"],
    cargo_units: null,
    activity: { kind: "idle", body_name: "Earth" },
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
    market: {
      resource_name: "water ice",
      rows: [],
      last_delivery: null,
    },
  };
}

/** The ship markers, in fleet order: the child containers without a label. */
function markers(container: HTMLElement): Array<{ x: number; y: number }> {
  return [...container.querySelectorAll("pixicontainer > pixicontainer")]
    .filter((node) => node.querySelector("pixitext") === null)
    .map((node) => node as unknown as { x: number; y: number });
}

/** What React logged as an error, apart from the Pixi element warnings. */
const unexpected: unknown[][] = [];

/** Renders one frame, `elapsedMS` after the last one. */
function runFrame(elapsedMS = 16) {
  for (const frame of pixi.frames) frame({ elapsedMS });
}

describe("SpaceCanvas", () => {
  beforeEach(() => {
    pixi.frames.clear();
    pixi.screen.width = 1000;
    // React reports Pixi's element names and function props as unknown DOM;
    // any other error is a real one and fails the test.
    unexpected.length = 0;
    vi.spyOn(console, "error").mockImplementation((...args: unknown[]) => {
      const aboutPixi = args.some((arg) => typeof arg === "string" && /^pixi[A-Z]/.test(arg));
      if (!aboutPixi) unexpected.push(args);
    });
  });

  afterEach(() => {
    expect(unexpected).toEqual([]);
  });

  it("LIN-062: draws each body where the backend reports it, whatever their order", () => {
    const { container } = render(<SpaceCanvas world={worldWith([])} tickPeriodMs={null} />);

    const earth = container.querySelector('pixitext[text="Earth"]');
    const station = container.querySelector('pixitext[text="Earth Space Station"]');
    expect(Number(earth?.getAttribute("x"))).toBeCloseTo(150);
    expect(Number(station?.getAttribute("x"))).toBeCloseTo(850);
  });

  it("LIN-062: draws a ship where the backend reports it, whatever its state says", () => {
    const { container } = render(
      <SpaceCanvas world={worldWith([idleAt([10, 0])])} tickPeriodMs={null} />,
    );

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
    const { container } = render(<SpaceCanvas world={worldWith(fleet)} tickPeriodMs={null} />);

    runFrame();

    expect(markers(container).map((marker) => Math.round(marker.x))).toEqual([150, 850, 325]);
  });

  it("ENG-026: glides the marker to the next reported place over the reported tick period", () => {
    const { container, rerender } = render(
      <SpaceCanvas world={worldWith([idleAt([10, 0])])} tickPeriodMs={500} />,
    );
    runFrame();

    // The next world moves the ship 10 units: 175 px on this canvas.
    rerender(<SpaceCanvas world={worldWith([idleAt([20, 0])])} tickPeriodMs={500} />);
    runFrame(0);
    expect(markers(container)[0]?.x).toBeCloseTo(325);

    runFrame(100);
    expect(markers(container)[0]?.x).toBeCloseTo(360);
    runFrame(400);
    expect(markers(container)[0]?.x).toBeCloseTo(500);
    runFrame(1000);
    expect(markers(container)[0]?.x).toBeCloseTo(500);
  });

  it("ENG-028: a marker waits for a tick period, then makes its step with the one reported", () => {
    const { container, rerender } = render(
      <SpaceCanvas world={worldWith([idleAt([10, 0])])} tickPeriodMs={null} />,
    );
    runFrame();

    // The world moves the ship before any speed answer came.
    rerender(<SpaceCanvas world={worldWith([idleAt([20, 0])])} tickPeriodMs={null} />);
    runFrame(100);
    runFrame(100);
    expect(markers(container)[0]?.x).toBeCloseTo(325);

    // The answer arrives: the step starts now and lasts the 500 ms it reports.
    rerender(<SpaceCanvas world={worldWith([idleAt([20, 0])])} tickPeriodMs={500} />);
    runFrame(0);
    expect(markers(container)[0]?.x).toBeCloseTo(325);
    runFrame(250);
    expect(markers(container)[0]?.x).toBeCloseTo(412.5);
  });

  it("ENG-028: a marker that appears at pause uses the tick period reported before it", () => {
    const built = (position: [number, number]) =>
      ship("built", { kind: "IdleAtBody", body_id: "earth" }, position);
    const { container, rerender } = render(
      <SpaceCanvas world={worldWith([])} tickPeriodMs={500} />,
    );

    // The world pauses, a ship appears, then is reported elsewhere.
    rerender(<SpaceCanvas world={worldWith([built([10, 0])])} tickPeriodMs={null} />);
    runFrame();
    rerender(<SpaceCanvas world={worldWith([built([20, 0])])} tickPeriodMs={null} />);
    runFrame(0);
    runFrame(250);

    expect(markers(container)[0]?.x).toBeCloseTo(412.5);
  });

  it("ENG-029: removes the marker of a ship no longer reported at once", () => {
    const { container, rerender } = render(
      <SpaceCanvas world={worldWith([idleAt([10, 0])])} tickPeriodMs={500} />,
    );
    runFrame();
    expect(markers(container)).toHaveLength(1);

    rerender(<SpaceCanvas world={worldWith([])} tickPeriodMs={500} />);

    expect(markers(container)).toHaveLength(0);
  });

  it("LIN-062: re-frames a marker when the camera changes, with no new place", () => {
    const { container, rerender } = render(
      <SpaceCanvas world={worldWith([idleAt([10, 0])])} tickPeriodMs={500} />,
    );
    runFrame();
    expect(markers(container)[0]?.x).toBeCloseTo(325);

    pixi.screen.width = 2000;
    rerender(<SpaceCanvas world={worldWith([idleAt([10, 0])])} tickPeriodMs={500} />);
    runFrame();

    expect(markers(container)[0]?.x).toBeCloseTo(650);
  });
});
