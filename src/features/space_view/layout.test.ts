import type { ShipState, WorldSnapshot } from "@/infra/gateway/world";
import { describe, expect, it } from "vitest";
import { bodyLayout, lerp, shipPoint } from "./layout";

function worldWith(bodyIds: string[]): WorldSnapshot {
  return {
    tick: 0,
    credits: 0,
    bodies: bodyIds.map((id) => ({ id, name: id })),
    routes: [],
    ships: [],
    lines: [],
    line_eligibilities: [],
    engine_catalog: [],
    payload_catalog: [],
  };
}

describe("bodyLayout", () => {
  it("centres a single body", () => {
    const layout = bodyLayout(worldWith(["earth"]));
    expect(layout.get("earth")).toEqual({ x: 0.5, y: 0.5 });
  });

  it("spaces two bodies symmetrically on the centre band", () => {
    const layout = bodyLayout(worldWith(["earth", "station"]));
    expect(layout.get("earth")).toEqual({ x: 0.15, y: 0.5 });
    expect(layout.get("station")).toEqual({ x: 0.85, y: 0.5 });
  });
});

describe("lerp", () => {
  it("returns the midpoint at t=0.5", () => {
    expect(lerp({ x: 0, y: 0 }, { x: 10, y: 4 }, 0.5)).toEqual({ x: 5, y: 2 });
  });
});

describe("shipPoint", () => {
  const layout = bodyLayout(worldWith(["earth", "station"]));

  it("sits an idle ship on its body", () => {
    const state: ShipState = { kind: "IdleAtBody", body_id: "station" };
    expect(shipPoint(state, layout)).toEqual({ x: 0.85, y: 0.5 });
  });

  it("sits a loading ship on its body", () => {
    const state: ShipState = {
      kind: "Loading",
      line_id: "l1",
      body_id: "earth",
      route_id: "r1",
      dwell_ticks: 0,
    };
    expect(shipPoint(state, layout)).toEqual({ x: 0.15, y: 0.5 });
  });

  it("places an in-transit ship a leg-fraction along its route", () => {
    const state: ShipState = {
      kind: "InTransit",
      line_id: "l1",
      route_id: "r1",
      from_body_id: "earth",
      to_body_id: "station",
      progress_ticks: 1,
      duration_ticks: 2,
    };
    // halfway between earth (0.15) and station (0.85)
    expect(shipPoint(state, layout)).toEqual({ x: 0.5, y: 0.5 });
  });

  it("returns null when a referenced body is unknown", () => {
    const state: ShipState = { kind: "IdleAtBody", body_id: "mars" };
    expect(shipPoint(state, layout)).toBeNull();
  });
});
