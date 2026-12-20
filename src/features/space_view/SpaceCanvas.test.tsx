import { act, render } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

type FrameCallback = (ticker: { elapsedMS: number }) => void;
const pixi = vi.hoisted(() => ({
  frames: new Set<FrameCallback>(),
  screen: {
    width: 1000,
    height: 400,
    contains(x: number, y: number) {
      return x >= 0 && x < this.width && y >= 0 && y < this.height;
    },
  },
  resizeListeners: new Set<() => void>(),
  isInitialised: true,
  isStarted: true,
  start: () => {},
}));

vi.mock("@/infra/logger", () => ({
  logger: { info: vi.fn(), error: vi.fn(), warn: vi.fn(), debug: vi.fn() },
}));

// The PixiJS canvas needs WebGL. Under jsdom its elements render as plain tags
// that keep their props as attributes, and the frame callbacks are run by hand.
vi.mock("@pixi/react", async () => {
  const { useEffect, useRef } = await import("react");
  // One application for the life of the canvas, as the real hook gives.
  const app = {
    screen: pixi.screen,
    renderer: {
      on: (_event: "resize", listener: () => void) => pixi.resizeListeners.add(listener),
      off: (_event: "resize", listener: () => void) => pixi.resizeListeners.delete(listener),
    },
  };
  return {
    // Like the real one, it holds the scene of its first render until it has started.
    Application: ({ children, onInit }: { children: ReactNode; onInit: () => void }) => {
      const first = useRef(children);
      pixi.start = onInit;
      return <>{pixi.isStarted ? children : first.current}</>;
    },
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
    useApplication: () => ({ app, isInitialised: pixi.isInitialised }),
  };
});

import type { FleetShip, WorldSnapshot } from "@/infra/gateway/world";
import { palette } from "@/ui/theme";
// What the renderer loads in the game: the events of the Pixi objects.
import "pixi.js/events";
import {
  Container,
  EventBoundary,
  type EventMode,
  FederatedPointerEvent,
  Graphics,
  type IHitArea,
  updateRenderGroupTransforms,
} from "pixi.js";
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
    in_debt: false,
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

/** For the tests the choice does not matter to. */
const NOTHING_CHOSEN = { chosen: null, onChoose: () => {} };

/** The ship markers, in fleet order: the child containers without a label. */
function markers(container: HTMLElement): Array<{ x: number; y: number }> {
  return [...container.querySelectorAll("pixicontainer > pixicontainer")]
    .filter((node) => node.querySelector("pixitext") === null)
    .map((node) => node as unknown as { x: number; y: number });
}

/**
 * What a `pixiGraphics` draws, as the calls it makes. It is only drawn, so its
 * `draw` runs here on a pen that records; jsdom keeps it nowhere but in React's
 * props.
 */
function drawn(node: Element | null): Array<[call: string, ...args: unknown[]]> {
  const props = Object.entries(node ?? {}).find(([key]) => key.startsWith("__reactProps"))?.[1];
  const calls: Array<[string, ...unknown[]]> = [];
  const pen: object = new Proxy(
    {},
    {
      get:
        (_, call: string) =>
        (...args: unknown[]) => {
          calls.push([call, ...args]);
          return pen;
        },
    },
  );
  (props as { draw: (pen: object) => void }).draw(pen);
  return calls;
}

/** The props React gave an element of the canvas. */
function propsOf(node: Element): Partial<SceneProps> {
  return Object.entries(node).find(([key]) => key.startsWith("__reactProps"))?.[1] ?? {};
}

interface SceneProps {
  eventMode: EventMode;
  hitArea: IHitArea;
  onPointerDown: (event: FederatedPointerEvent) => void;
  draw: (pen: Graphics) => void;
}

/** The real Pixi object an element of the canvas stands for, with what it contains. */
function pixiObject(node: Element): Container {
  const { eventMode, hitArea, onPointerDown, draw } = propsOf(node);
  const object = draw ? new Graphics() : new Container();
  if (draw) draw(object as Graphics);
  if (eventMode) object.eventMode = eventMode;
  if (hitArea) object.hitArea = hitArea;
  if (onPointerDown) object.onpointerdown = onPointerDown;
  const { x = 0, y = 0 } = node as unknown as { x?: number; y?: number };
  object.position.set(x, y);
  for (const child of node.children) object.addChild(pixiObject(child));
  return object;
}

/** Presses the pointer at a place of the canvas: Pixi itself finds what is there. */
function press(container: HTMLElement, x: number, y: number, button = 0) {
  const scene = container.querySelector("pixicontainer");
  if (!scene) throw new Error("no scene");
  const stage = new Container({ isRenderGroup: true });
  stage.addChild(pixiObject(scene));
  updateRenderGroupTransforms(stage.renderGroup, true);
  const boundary = new EventBoundary(stage);
  const event = new FederatedPointerEvent(boundary);
  event.type = "pointerdown";
  event.pointerType = "mouse";
  event.button = button;
  event.global.set(x, y);
  boundary.mapEvent(event);
}

/** What a node draws in the colour of the selection. */
function rings(node: Element | null | undefined): number {
  return [...(node?.querySelectorAll("pixigraphics") ?? [])]
    .flatMap(drawn)
    .filter(
      ([call, style]) =>
        call === "stroke" && (style as { color: unknown }).color === palette.accent,
    ).length;
}

/** The x of both ends of the first route. */
function routeEnds(container: HTMLElement): unknown[] {
  return drawn(container.querySelector("pixicontainer > pixigraphics"))
    .filter(([call]) => call === "moveTo" || call === "lineTo")
    .map(([, x]) => x);
}

/** What React logged as an error, apart from the Pixi element warnings. */
const unexpected: unknown[][] = [];

/** Renders one frame, `elapsedMS` after the last one. */
function runFrame(elapsedMS = 16) {
  for (const frame of pixi.frames) frame({ elapsedMS });
}

/** Resizes the canvas, as Pixi does when the window changes: the screen, then the event. */
function resizeCanvas(width: number) {
  act(() => {
    pixi.screen.width = width;
    for (const listener of pixi.resizeListeners) listener();
  });
}

describe("SpaceCanvas", () => {
  beforeEach(() => {
    pixi.frames.clear();
    pixi.resizeListeners.clear();
    pixi.isInitialised = true;
    pixi.isStarted = true;
    pixi.screen.width = 1000;
    // React reports Pixi's element names, props and events as unknown DOM;
    // any other error is a real one and fails the test.
    unexpected.length = 0;
    vi.spyOn(console, "error").mockImplementation((...args: unknown[]) => {
      const aboutPixi = args.some(
        (arg) =>
          typeof arg === "string" && /^(pixi[A-Z]|(onPointerDown|eventMode|hitArea)$)/.test(arg),
      );
      if (!aboutPixi) unexpected.push(args);
    });
  });

  afterEach(() => {
    expect(unexpected).toEqual([]);
  });

  it("LIN-062: draws each body where the backend reports it, whatever their order", () => {
    const { container } = render(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([])} tickPeriodMs={null} />,
    );

    const earth = container.querySelector('pixitext[text="Earth"]');
    const station = container.querySelector('pixitext[text="Earth Space Station"]');
    expect(Number(earth?.getAttribute("x"))).toBeCloseTo(150);
    expect(Number(station?.getAttribute("x"))).toBeCloseTo(850);
  });

  it("LIN-062: draws a ship where the backend reports it, whatever its state says", () => {
    const { container } = render(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([idleAt([10, 0])])} tickPeriodMs={null} />,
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
    const { container } = render(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith(fleet)} tickPeriodMs={null} />,
    );

    runFrame();

    expect(markers(container).map((marker) => Math.round(marker.x))).toEqual([150, 850, 325]);
  });

  it.each([
    ["the station's ring, beside the ship", 850 + 15, 0, { kind: "body", id: "earth-station" }],
    ["the two ships on the station", 850, 0, { kind: "ship", id: "top" }],
    ["just outside a chosen body", 150 + 25, 0, null],
    ["the empty map", 500, 0, null],
    ["a body, with another button", 150, 2, "nothing asked"],
  ])("LIN-072: a press on %s", (_where, x, button, expected) => {
    const onChoose = vi.fn();
    const fleet = ["under", "top"].map((id) =>
      ship(id, { kind: "IdleAtBody", body_id: "earth-station" }, [40, 0]),
    );
    const { container } = render(
      <SpaceCanvas
        world={worldWith(fleet)}
        tickPeriodMs={null}
        chosen={{ kind: "body", id: "earth" }}
        onChoose={onChoose}
      />,
    );
    runFrame();

    press(container, x, 200, button);

    expect(onChoose.mock.calls).toEqual(expected === "nothing asked" ? [] : [[expected]]);
  });

  it.each([
    [null, [0, 0, 0]],
    [{ kind: "body", id: "earth-station" } as const, [1, 0, 0]],
    [{ kind: "ship", id: "ship1" } as const, [0, 0, 1]],
    // An id alone does not say what it names.
    [{ kind: "ship", id: "earth-station" } as const, [0, 0, 0]],
  ])("LIN-073: with %j chosen, only that has a ring", (chosen, expected) => {
    const { container } = render(
      <SpaceCanvas
        world={worldWith([idleAt([0, 0])])}
        tickPeriodMs={null}
        chosen={chosen}
        onChoose={() => {}}
      />,
    );

    expect([...container.querySelectorAll("pixicontainer > pixicontainer")].map(rings)).toEqual(
      expected,
    );
  });

  it("LIN-073: what was chosen while the canvas was starting has its ring once it has", () => {
    pixi.isStarted = false;
    const world = worldWith([]);
    const station = () => container.querySelector("pixicontainer > pixicontainer");
    const { container, rerender } = render(
      <SpaceCanvas {...NOTHING_CHOSEN} world={world} tickPeriodMs={null} />,
    );
    const chosen = { kind: "body", id: "earth-station" } as const;
    rerender(<SpaceCanvas {...NOTHING_CHOSEN} world={world} tickPeriodMs={null} chosen={chosen} />);
    expect(rings(station())).toBe(0);

    pixi.isStarted = true;
    act(() => pixi.start());

    expect(rings(station())).toBe(1);
  });

  it("#123: a body is drawn in none of the colours that have a role", () => {
    const { container } = render(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([])} tickPeriodMs={null} />,
    );

    const body = container.querySelector("pixitext")?.parentElement ?? null;
    const colours = drawn(body?.querySelector("pixigraphics") ?? null)
      .filter(([call]) => call === "fill" || call === "stroke")
      .map(([, style]) => (style as { color: string }).color);

    const { deep, ...roles } = palette;
    expect(colours[0]).toBe(deep);
    expect(colours).toHaveLength(2);
    for (const role of Object.values(roles)) expect(colours).not.toContain(role);
  });

  it("#123: a ship's marker has the colour of what the ship is doing", () => {
    const fleet = [
      idleAt([0, 0]),
      {
        ...idleAt([10, 0]),
        id: "ship2",
        activity: { kind: "loading", body_name: "Earth", route_name: "Earth -> Station" } as const,
      },
      {
        ...idleAt([20, 0]),
        id: "ship3",
        activity: {
          kind: "in-transit",
          from_name: "Earth",
          to_name: "Earth Space Station",
          progress_ticks: 1,
          duration_ticks: 3,
        } as const,
      },
    ];
    const { container } = render(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith(fleet)} tickPeriodMs={null} />,
    );

    const fills = [...container.querySelectorAll("pixicontainer > pixicontainer")]
      .filter((node) => node.querySelector("pixitext") === null)
      .map((node) => drawn(node.querySelector("pixigraphics")).find(([call]) => call === "fill"));

    expect(fills).toEqual([
      ["fill", { color: palette.idle }],
      ["fill", { color: palette.loading }],
      ["fill", { color: palette.transit }],
    ]);
  });

  it("ENG-026: glides the marker to the next reported place over the reported tick period", () => {
    const { container, rerender } = render(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([idleAt([10, 0])])} tickPeriodMs={500} />,
    );
    runFrame();

    // The next world moves the ship 10 units: 175 px on this canvas.
    rerender(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([idleAt([20, 0])])} tickPeriodMs={500} />,
    );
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
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([idleAt([10, 0])])} tickPeriodMs={null} />,
    );
    runFrame();

    // The world moves the ship before any speed answer came.
    rerender(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([idleAt([20, 0])])} tickPeriodMs={null} />,
    );
    runFrame(100);
    runFrame(100);
    expect(markers(container)[0]?.x).toBeCloseTo(325);

    // The answer arrives: the step starts now and lasts the 500 ms it reports.
    rerender(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([idleAt([20, 0])])} tickPeriodMs={500} />,
    );
    runFrame(0);
    expect(markers(container)[0]?.x).toBeCloseTo(325);
    runFrame(250);
    expect(markers(container)[0]?.x).toBeCloseTo(412.5);
  });

  it("ENG-028: a marker that appears at pause uses the tick period reported before it", () => {
    const built = (position: [number, number]) =>
      ship("built", { kind: "IdleAtBody", body_id: "earth" }, position);
    const { container, rerender } = render(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([])} tickPeriodMs={500} />,
    );

    // The world pauses, a ship appears, then is reported elsewhere.
    rerender(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([built([10, 0])])} tickPeriodMs={null} />,
    );
    runFrame();
    rerender(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([built([20, 0])])} tickPeriodMs={null} />,
    );
    runFrame(0);
    runFrame(250);

    expect(markers(container)[0]?.x).toBeCloseTo(412.5);
  });

  it("ENG-029: removes the marker of a ship no longer reported at once", () => {
    const { container, rerender } = render(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([idleAt([10, 0])])} tickPeriodMs={500} />,
    );
    runFrame();
    expect(markers(container)).toHaveLength(1);

    rerender(<SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([])} tickPeriodMs={500} />);

    expect(markers(container)).toHaveLength(0);
  });

  it("LIN-062: re-frames a marker when the camera changes, with no new place", () => {
    const { container, rerender } = render(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([idleAt([10, 0])])} tickPeriodMs={500} />,
    );
    runFrame();
    expect(markers(container)[0]?.x).toBeCloseTo(325);

    pixi.screen.width = 2000;
    rerender(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([idleAt([10, 0])])} tickPeriodMs={500} />,
    );
    runFrame();

    expect(markers(container)[0]?.x).toBeCloseTo(650);
  });

  it("#80: a resize re-frames bodies, routes and ships with no new world", () => {
    const world = worldWith([idleAt([10, 0])]);
    world.routes = [
      {
        id: "earth-to-station",
        name: "Earth -> Station",
        from_body_id: "earth",
        to_body_id: "earth-station",
        duration_ticks: 3,
        requires: [],
      },
    ];
    const { container } = render(
      <SpaceCanvas {...NOTHING_CHOSEN} world={world} tickPeriodMs={null} />,
    );
    runFrame();

    resizeCanvas(2000);
    runFrame();

    const station = container.querySelector('pixitext[text="Earth Space Station"]');
    expect(Number(station?.getAttribute("x"))).toBeCloseTo(1700);
    expect(markers(container)[0]?.x).toBeCloseTo(650);
    expect(routeEnds(container)).toEqual([300, 1700]);
  });

  it("#80: draws nothing and listens to nothing until the canvas is ready", () => {
    pixi.isInitialised = false;
    const world = worldWith([]);
    const { container, rerender } = render(
      <SpaceCanvas {...NOTHING_CHOSEN} world={world} tickPeriodMs={null} />,
    );
    expect(container.querySelector("pixitext")).toBeNull();
    expect(pixi.resizeListeners.size).toBe(0);

    pixi.isInitialised = true;
    rerender(<SpaceCanvas {...NOTHING_CHOSEN} world={world} tickPeriodMs={null} />);

    expect(container.querySelector("pixitext")).not.toBeNull();
    expect(pixi.resizeListeners.size).toBe(1);
  });

  it("#80: stops listening to the canvas once the map is gone", () => {
    const { unmount } = render(
      <SpaceCanvas {...NOTHING_CHOSEN} world={worldWith([])} tickPeriodMs={null} />,
    );
    expect(pixi.resizeListeners.size).toBe(1);

    unmount();

    expect(pixi.resizeListeners.size).toBe(0);
  });
});
