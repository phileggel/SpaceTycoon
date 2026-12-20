import type {
  BuildPreview,
  Cadence,
  FleetShip,
  LineEligibility,
  SaveGameError,
  SaveSlot,
  TickWorldError,
  WorldSnapshot,
} from "@/bindings";

/**
 * One state of the preview: what the mocked backend answers, and what is
 * clicked once the view has rendered. Every figure is typed from the wire
 * types, so a change to them fails `tsc` here before it reaches a screenshot.
 */
export interface PreviewState {
  /** What `get_world_snapshot` answers; `null` makes it fail. */
  world: WorldSnapshot | null;
  slot: SaveSlot;
  /** Commands that refuse, by wire name, with the error they refuse with. */
  refusals?: Record<string, TickWorldError | SaveGameError>;
  /** Element ids clicked in order once each is on screen. */
  clicks?: string[];
}

const SPEEDS: Cadence["speeds"] = ["pause", "slow", "medium", "fast"];
export const PAUSED: Cadence = { speed: "pause", tick_period_ms: null, speeds: SPEEDS };

export const BUILD_PREVIEW: BuildPreview = {
  speed: 1,
  capacity: 10,
  build_cost: 570000,
  maintenance_per_tick: 25,
  fuel_per_leg: 200,
  blocker: null,
};

const EMPTY_SLOT: SaveSlot = { state: { kind: "empty" }, can_load: false };
const SAVED_SLOT: SaveSlot = { state: { kind: "saved", tick: 17 }, can_load: true };

const SHUTTLE = "Earth ⇄ Station Shuttle";
const MOON_RUN = "Station ⇄ Moon Run";

// What an idle atmospheric ship at Earth is offered: one line it may take, one it may not.
const OPTIONS: LineEligibility[] = [
  { line_id: "earth-station-shuttle", line_name: SHUTTLE, eligible: true, blocker: null },
  {
    line_id: "station-moon-run",
    line_name: MOON_RUN,
    eligible: false,
    blocker: { kind: "missing-capabilities", missing: ["deep-space"] },
  },
];

function ship(number: number, rest: Partial<FleetShip>): FleetShip {
  return {
    id: `ship-${number}`,
    name: `Ship ${number}`,
    engine: {
      id: "chemical-mk1",
      brand: "Tsiolkovsky Dynamics",
      model: "TD-1 Pioneer",
      mark: "Mk I",
      power: 1,
      age: 12,
    },
    payload: { id: "passenger-1", payload_type: "passenger", size: 1, capacity: 10, age: 12 },
    state: { kind: "IdleAtBody", body_id: "earth" },
    capabilities: ["atmospheric"],
    line_id: null,
    line_name: null,
    parks_on_arrival: false,
    can_scrap: true,
    can_unassign: false,
    leg_progress_percent: 0,
    position: [0, 0],
    activity: { kind: "idle", body_name: "Earth" },
    cargo_units: null,
    line_options: OPTIONS,
    ...rest,
  };
}

const idle = (number: number): FleetShip => ship(number, {});

const ON_SHUTTLE: Partial<FleetShip> = {
  line_id: "earth-station-shuttle",
  line_name: SHUTTLE,
  can_scrap: false,
  can_unassign: true,
  line_options: [],
};

const inTransit = (number: number, rest: Partial<FleetShip> = {}): FleetShip =>
  ship(number, {
    ...ON_SHUTTLE,
    state: {
      kind: "InTransit",
      line_id: "earth-station-shuttle",
      route_id: "earth-to-station",
      from_body_id: "earth",
      to_body_id: "earth-station",
      progress_ticks: 2,
      duration_ticks: 3,
    },
    activity: {
      kind: "in-transit",
      from_name: "Earth",
      to_name: "Earth Space Station",
      progress_ticks: 2,
      duration_ticks: 3,
    },
    leg_progress_percent: 66,
    position: [26.4, 0],
    ...rest,
  });

const loading = (number: number): FleetShip =>
  ship(number, {
    ...ON_SHUTTLE,
    state: {
      kind: "Loading",
      line_id: "earth-station-shuttle",
      route_id: "station-to-earth",
      body_id: "earth-station",
      dwell_ticks: 1,
    },
    activity: {
      kind: "loading",
      body_name: "Earth Space Station",
      route_name: "Station → Earth",
    },
    position: [40, 0],
  });

// A deep-space freighter as delivered: idle at the station, offered the Moon
// run and told why the Earth shuttle is not for it.
const deepSpace = (number: number): FleetShip =>
  ship(number, {
    engine: {
      id: "tide-mk1",
      brand: "Selene Drive",
      model: "SD-1 Tide",
      mark: "Mk I",
      power: 2,
      age: 0,
    },
    payload: { id: "freight-1", payload_type: "freight", size: 1, capacity: 10, age: 0 },
    capabilities: ["deep-space"],
    state: { kind: "IdleAtBody", body_id: "earth-station" },
    activity: { kind: "idle", body_name: "Earth Space Station" },
    position: [40, 0],
    line_options: [
      {
        line_id: "earth-station-shuttle",
        line_name: SHUTTLE,
        eligible: false,
        blocker: { kind: "missing-capabilities", missing: ["atmospheric"] },
      },
      { line_id: "station-moon-run", line_name: MOON_RUN, eligible: true, blocker: null },
    ],
  });

const FREIGHT: FleetShip["payload"] = {
  id: "freight-1",
  payload_type: "freight",
  size: 1,
  capacity: 10,
  age: 12,
};

function world(ships: FleetShip[], rest: Partial<WorldSnapshot> = {}): WorldSnapshot {
  const running = ships.filter((s) => s.line_id !== null).map((s) => s.name);
  return {
    tick: 42,
    credits: 1250000,
    in_debt: false,
    bodies: [
      { id: "earth", name: "Earth", position: [0, 0] },
      { id: "earth-station", name: "Earth Space Station", position: [40, 0] },
      { id: "moon", name: "Moon", position: [70, 20] },
    ],
    routes: [
      {
        id: "earth-to-station",
        name: "Earth → Station",
        from_body_id: "earth",
        to_body_id: "earth-station",
        duration_ticks: 3,
        requires: ["atmospheric"],
      },
      {
        id: "station-to-earth",
        name: "Station → Earth",
        from_body_id: "earth-station",
        to_body_id: "earth",
        duration_ticks: 3,
        requires: ["atmospheric"],
      },
      {
        id: "station-to-moon",
        name: "Station → Moon",
        from_body_id: "earth-station",
        to_body_id: "moon",
        duration_ticks: 12,
        requires: ["deep-space"],
      },
      {
        id: "moon-to-station",
        name: "Moon → Station",
        from_body_id: "moon",
        to_body_id: "earth-station",
        duration_ticks: 12,
        requires: ["deep-space"],
      },
    ],
    ships,
    lines: [
      {
        id: "earth-station-shuttle",
        name: SHUTTLE,
        route_ids: ["earth-to-station", "station-to-earth"],
        leg_count: 2,
        requires: ["atmospheric"],
        ship_names: running,
      },
      {
        id: "station-moon-run",
        name: MOON_RUN,
        route_ids: ["station-to-moon", "moon-to-station"],
        leg_count: 2,
        requires: ["deep-space"],
        ship_names: [],
      },
    ],
    engine_catalog: [
      {
        id: "chemical-mk1",
        brand: "Tsiolkovsky Dynamics",
        model: "TD-1 Pioneer",
        mark: "Mk I",
        power: 1,
        capabilities: ["atmospheric"],
        build_cost: 400000,
      },
      {
        id: "ntr-mk1",
        brand: "Orion Atomics",
        model: "OA-2 Nerva",
        mark: "Mk I",
        power: 2,
        capabilities: ["atmospheric"],
        build_cost: 600000,
      },
      {
        id: "plasma-mk1",
        brand: "Ad Astra",
        model: "AX-3 Helios",
        mark: "Mk I",
        power: 3,
        capabilities: ["atmospheric"],
        build_cost: 800000,
      },
      {
        id: "plasma-mk2",
        brand: "Ad Astra",
        model: "AX-3 Helios",
        mark: "Mk II",
        power: 4,
        capabilities: ["atmospheric"],
        build_cost: 1100000,
      },
      {
        id: "tide-mk1",
        brand: "Selene Drive",
        model: "SD-1 Tide",
        mark: "Mk I",
        power: 2,
        capabilities: ["deep-space"],
        build_cost: 900000,
      },
    ],
    payload_catalog: [
      { id: "passenger-1", payload_type: "passenger", size: 1, capacity: 10, build_cost: 170000 },
      { id: "freight-1", payload_type: "freight", size: 1, capacity: 10, build_cost: 170000 },
    ],
    market: {
      resource_name: "water ice",
      rows: [
        {
          body_id: "earth",
          body_name: "Earth",
          flow: { kind: "produces", per_tick: 4 },
          stock: 1140,
          price: 26,
          trend: "up",
        },
        {
          body_id: "earth-station",
          body_name: "Earth Space Station",
          flow: { kind: "uses", per_tick: 3 },
          stock: 110,
          price: 272,
          trend: "down",
        },
        {
          body_id: "moon",
          body_name: "Moon",
          flow: { kind: "uses", per_tick: 2 },
          stock: 0,
          price: 400,
          trend: "steady",
        },
      ],
      last_delivery: {
        ship_name: "Ship 3",
        body_name: "Earth Space Station",
        units: 10,
        bought_at: 25,
        sold_at: 400,
        earned: 3750,
      },
    },
    ...rest,
  };
}

// A freighter under way with its hold full, an idle ferry and one loading.
const MIXED = world([inTransit(1, { payload: FREIGHT, cargo_units: 10 }), idle(2), loading(3)]);

/** The states `just visual-proof` captures, by name. */
export const STATES: Record<string, PreviewState> = {
  idle: { world: world([idle(1)]), slot: EMPTY_SLOT },
  "two-idle": { world: world([idle(1), idle(2)]), slot: EMPTY_SLOT },
  "in-transit": { world: world([inTransit(1)]), slot: EMPTY_SLOT },
  mixed: { world: MIXED, slot: EMPTY_SLOT },
  error: { world: null, slot: EMPTY_SLOT },
  saved: { world: MIXED, slot: SAVED_SLOT },
  "load-confirm": { world: MIXED, slot: SAVED_SLOT, clicks: ["main-load"] },
  "load-refused": {
    world: MIXED,
    slot: SAVED_SLOT,
    refusals: { load_game: { code: "SaveUnreadable" } },
    clicks: ["main-load", "main-load-confirm"],
  },
  build: { world: MIXED, slot: EMPTY_SLOT, clicks: ["build-fab"] },
  // A deep-space freighter just delivered at the station, beside the shuttles.
  "deep-space": { world: world([inTransit(1), idle(2), deepSpace(3)]), slot: EMPTY_SLOT },
  // The builder with its engine list open: each engine says what it gives.
  "build-engines": {
    world: MIXED,
    slot: EMPTY_SLOT,
    clicks: ["build-fab", "build-slot-engine"],
  },
  // Both blocks chosen: the orange marks the selection and the Build action.
  "build-ready": {
    world: MIXED,
    slot: EMPTY_SLOT,
    clicks: [
      "build-fab",
      "build-slot-engine",
      "build-option-chemical-mk1",
      "build-slot-payload",
      "build-option-freight-1",
    ],
  },
  // The other two tabs of the side panel (LIN-067).
  market: { world: MIXED, slot: EMPTY_SLOT, clicks: ["main-tab-market"] },
  lines: { world: MIXED, slot: EMPTY_SLOT, clicks: ["main-tab-lines"] },
  // A body, then a ship, chosen from the panel: ringed on the map (LIN-073).
  "body-chosen": {
    world: MIXED,
    slot: EMPTY_SLOT,
    clicks: ["main-tab-market", "main-market-choose-earth-station"],
  },
  "ship-chosen": { world: MIXED, slot: EMPTY_SLOT, clicks: ["main-ship-choose-ship-1"] },
  // A scrap waiting for its confirmation, where the action was (LIN-068).
  "scrap-confirm": { world: MIXED, slot: EMPTY_SLOT, clicks: ["main-scrap-ship-2"] },
  // Operating costs took the balance below zero (SHB-071).
  debt: { world: { ...MIXED, credits: -12400, in_debt: true }, slot: EMPTY_SLOT },
  // Ship 1 was asked to unassign in transit and is finishing its leg (LIN-047).
  parking: {
    world: world([
      inTransit(1, {
        payload: FREIGHT,
        cargo_units: 10,
        can_unassign: false,
        parks_on_arrival: true,
      }),
      idle(2),
      loading(3),
    ]),
    slot: EMPTY_SLOT,
  },
};
