import { invoke } from "@tauri-apps/api/core";

export type Body = {
  id: string;
  name: string;
};

export type Route = {
  id: string;
  name: string;
  from_body_id: string;
  to_body_id: string;
  duration_ticks: number;
  min_tier: string;
};

export type ShipState =
  | {
      kind: "IdleAtBody";
      body_id: string;
    }
  | {
      kind: "Loading";
      route_id: string;
      body_id: string;
    }
  | {
      kind: "InTransit";
      route_id: string;
      from_body_id: string;
      to_body_id: string;
      progress_ticks: number;
      duration_ticks: number;
    };

export type Ship = {
  id: string;
  name: string;
  class: string;
  state: ShipState;
};

export type WorldSnapshot = {
  tick: number;
  bodies: Body[];
  routes: Route[];
  ships: Ship[];
};

export function getWorldSnapshot(): Promise<WorldSnapshot> {
  return invoke<WorldSnapshot>("get_world_snapshot");
}

export function assignShipToRoute(shipId: string, routeId: string): Promise<WorldSnapshot> {
  return invoke<WorldSnapshot>("assign_ship_to_route", {
    shipId,
    routeId,
  });
}

export function advanceTick(): Promise<WorldSnapshot> {
  return invoke<WorldSnapshot>("advance_tick");
}
