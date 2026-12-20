use std::collections::{BTreeMap, BTreeSet};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::context::cartography::{Body, Route};
use crate::context::economy::{Cargo, Credits, Market, PriceRule, Trend};
use crate::context::fleet::{
    engine_fuel, engine_maintenance, load_balance, payload_maintenance, payload_revenue, speed,
    transit_ticks, BalanceConfig, BuildBlocker, BuildPreview, EngineSpec, FleetError, PayloadSpec,
    PayloadType, Ship, ShipEngine, ShipPayload, ShipState, ShipView,
};
use crate::context::logistics::{EligibilityBlocker, Line, LineEligibility, LogisticsError};
use crate::shared::domain::{missing, Capabilities, Capability};

/// Where a ship with an atmospheric engine is delivered (SHB-015).
const SURFACE_BODY_ID: &str = "earth";
/// Where any other ship is delivered: it is built in orbit (SHB-015).
const ORBIT_BODY_ID: &str = "earth-station";

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, specta::Type)]
pub struct World {
    pub tick: u64,
    pub credits: Credits,
    pub bodies: Vec<Body>,
    pub routes: Vec<Route>,
    pub ships: Vec<Ship>,
    pub lines: Vec<Line>,
    /// Ids of ships unassigned mid-transit: each finishes its current leg,
    /// earns the arrival reward, then parks idle (LIN-041). Ordered, so the
    /// world serializes the same way every time (ENG-023). Absent from the
    /// seed: a new game has none.
    #[serde(default)]
    unassign_pending: BTreeSet<String>,
    /// The resource at each body that trades it (MKT-010).
    #[serde(default)]
    pub markets: Vec<Market>,
    /// What each freighter in transit holds, by ship id (MKT-030).
    #[serde(default)]
    cargo: BTreeMap<String, Cargo>,
    /// The latest delivery, for the market panel (MKT-041).
    #[serde(default)]
    last_delivery: Option<Delivery>,
    /// Tunable balance (SHB-050), loaded from `assets/data/balance.json` and
    /// injected after seed parse. Never serialized — it is reference data, not
    /// world state.
    #[serde(skip)]
    config: BalanceConfig,
    /// Monotonic source of built-ship ids (SHB-010). Never decremented on
    /// scrap, so ids are never reused. Absent from the seed: a new game starts
    /// it past the initial fleet.
    #[serde(default)]
    next_ordinal: u32,
}

/// The version of the save format this build writes and reads (SAV-021).
pub const SAVE_VERSION: u32 = 2;

/// A saved game (SAV-010): the world and the format it was written in.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct SavedGame {
    pub version: u32,
    pub world: World,
}

/// A delivery as the market panel words it (MKT-041). Kept in the world so it
/// survives a save.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct Delivery {
    pub ship_name: String,
    pub body_name: String,
    pub units: u32,
    pub bought_at: Credits,
    pub sold_at: Credits,
    pub earned: Credits,
}

/// What a body does with the resource each tick. Tagged by `kind`.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Flow {
    Produces { per_tick: u32 },
    Uses { per_tick: u32 },
    None,
}

/// One body's line in the market panel (MKT-040). Wire-out only.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, specta::Type)]
pub struct MarketRow {
    pub body_id: String,
    pub body_name: String,
    pub flow: Flow,
    pub stock: u32,
    /// The unit price at this stock (MKT-020).
    pub price: Credits,
    /// Which way the price moved over the last tick (MKT-023).
    pub trend: Trend,
}

/// The market as the main view shows it (MKT-040). Wire-out only.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, specta::Type)]
pub struct MarketView {
    pub resource_name: String,
    pub rows: Vec<MarketRow>,
    pub last_delivery: Option<Delivery>,
}

/// A ship as the fleet panel shows it: the resolved ship plus the lines it may
/// be assigned to. Lives here, not in `fleet`, because it joins two contexts.
#[derive(Debug, Clone, Serialize, PartialEq, specta::Type)]
pub struct FleetShip {
    #[serde(flatten)]
    pub ship: ShipView,
    /// Where the ship is, as `[x, y]` in world units (LIN-025).
    pub position: [f64; 2],
    /// What the ship is doing, with the names to show (LIN-027).
    pub activity: ShipActivity,
    /// The name of the line the ship runs, if any (LIN-044).
    pub line_name: Option<String>,
    /// Whether the ship, unassigned in transit, is to park on arrival (LIN-047).
    pub parks_on_arrival: bool,
    /// How many units of the resource the ship holds, when it holds any (MKT-042).
    pub cargo_units: Option<u32>,
    /// For an idle ship: every line, with whether the ship may be assigned to
    /// it and why not (LIN-016/018). Empty for a ship that runs a line.
    pub line_options: Vec<LineEligibility>,
}

/// What a ship is doing, as the fleet panel words it: the ship's state with
/// every id resolved to the name to show (LIN-027). Wire-out only.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ShipActivity {
    Idle {
        body_name: String,
    },
    Loading {
        body_name: String,
        route_name: String,
    },
    InTransit {
        from_name: String,
        to_name: String,
        /// Ticks travelled and the transit duration on this leg (LIN-029).
        progress_ticks: u32,
        duration_ticks: u32,
    },
}

/// A line as the lines panel shows it: the line plus who runs it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, specta::Type)]
pub struct LineCard {
    #[serde(flatten)]
    pub line: Line,
    /// How many legs the line's cycle has (LIN-054).
    pub leg_count: u32,
    /// The capabilities the line needs: those of all its legs (LIN-056).
    pub requires: Capabilities,
    /// Names of the ships running this line, in fleet order (LIN-019).
    pub ship_names: Vec<String>,
}

/// World shaped for the main view: each ship with the lines it may take, each
/// line with the ships running it, and the build catalog. Read-only projection
/// — serialized to the FE, never deserialized.
#[derive(Debug, Clone, Serialize, PartialEq, specta::Type)]
pub struct WorldSnapshot {
    pub tick: u64,
    pub credits: Credits,
    /// Whether the player is in debt (SHB-036).
    pub in_debt: bool,
    pub bodies: Vec<Body>,
    pub routes: Vec<Route>,
    pub ships: Vec<FleetShip>,
    pub lines: Vec<LineCard>,
    pub engine_catalog: Vec<EngineSpec>,
    pub payload_catalog: Vec<PayloadSpec>,
    pub market: MarketView,
}

/// Combined build cost of a candidate (SHB-011): engine plus payload.
fn candidate_cost(engine: &EngineSpec, payload: &PayloadSpec) -> i64 {
    engine.build_cost + payload.build_cost
}

impl World {
    pub fn from_seed_json(seed: &str) -> Result<Self> {
        let mut world: Self = serde_json::from_str(seed).context("parsing V0 world seed JSON")?;
        world.config = load_balance().context("loading balance config")?;
        world.next_ordinal = world.ships.len() as u32 + 1;
        world.validate()?;
        Ok(world)
    }

    /// The game as it is saved (SAV-010).
    pub fn to_save(&self) -> SavedGame {
        SavedGame {
            version: SAVE_VERSION,
            world: self.clone(),
        }
    }

    /// The world a saved game holds (SAV-020), checked before it may replace
    /// the running one (SAV-023): everything the starting world is checked
    /// for, plus what only a saved world carries — the ships still to park and
    /// the ship-id counter. The balance is this build's, not the save's.
    pub fn from_save(saved: SavedGame) -> Result<Self> {
        let mut world = saved.world;
        world.config = load_balance().context("loading balance config")?;
        world.validate()?;
        if let Some(stray) = world
            .unassign_pending
            .iter()
            .find(|id| !world.ships.iter().any(|ship| ship.id == **id))
        {
            bail!("saved game parks unknown ship {stray:?}");
        }
        // Every ship built so far is numbered below the counter, so the next
        // one cannot take an id already used; the counter itself can still grow.
        let highest_built = world
            .ships
            .iter()
            .filter_map(|ship| ship.id.strip_prefix("ship")?.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        if world.next_ordinal <= highest_built || world.next_ordinal == u32::MAX {
            bail!(
                "saved game numbers the next ship {} with ship{highest_built} already built",
                world.next_ordinal
            );
        }
        Ok(world)
    }

    /// The catalog blocks `ship` is fitted with. `validate` proves both exist on
    /// the start and the load path, and every command checks the ids it fits; a
    /// ship whose block is missing all the same is left out of what needs the
    /// block, rather than ending the looper (DEBT-039).
    fn ship_specs(&self, ship: &Ship) -> Option<(&EngineSpec, &PayloadSpec)> {
        Some((
            self.config.engine(&ship.engine.engine_id)?,
            self.config.payload(&ship.payload.payload_id)?,
        ))
    }

    /// The capabilities `line` needs that `ship` lacks (LIN-012); none when
    /// the ship may fly every leg. A ship whose engine is not in the catalog
    /// can do nothing (SHB-013).
    fn missing_capabilities(&self, ship: &Ship, line: &Line) -> Capabilities {
        let none = Capabilities::default();
        let capabilities = self
            .config
            .engine(&ship.engine.engine_id)
            .map_or(&none, |engine| &engine.capabilities);
        missing(&line.required_capabilities(&self.routes), capabilities)
    }

    /// Park the ship at `index` at `body_id`: the world no longer holds `what` it
    /// needs to leave (DEBT-039). Logged once, as the ship parks.
    fn park_broken_ship(&mut self, index: usize, body_id: String, what: &str) {
        tracing::warn!(
            ship = %self.ships[index].id,
            "the world no longer holds {what}; the ship parks at {body_id}"
        );
        self.ships[index].state = ShipState::IdleAtBody { body_id };
    }

    /// `(power, size)` of the ship at `index` — the inputs to speed and the
    /// operating economy — from the catalog.
    fn ship_power_size(&self, index: usize) -> Option<(u32, u32)> {
        let (engine, payload) = self.ship_specs(&self.ships[index])?;
        Some((engine.power, payload.size))
    }

    /// Assign a ship to a line (LIN-010/011). Rejection precedence: capabilities
    /// (LIN-012) → busy (LIN-013) → not-at-a-stop (LIN-014), plus unknown ids.
    pub fn assign_ship_to_line(
        &mut self,
        ship_id: &str,
        line_id: &str,
    ) -> Result<(), LogisticsError> {
        let line = self
            .lines
            .iter()
            .find(|line| line.id == line_id)
            .ok_or_else(|| LogisticsError::LineNotFound {
                line_id: line_id.to_string(),
            })?
            .clone();

        let ship = self
            .ships
            .iter()
            .find(|ship| ship.id == ship_id)
            .ok_or_else(|| LogisticsError::ShipNotFound {
                ship_id: ship_id.to_string(),
            })?;

        // Capabilities (LIN-012): the ship must have every one the line needs.
        let missing = self.missing_capabilities(ship, &line);
        if !missing.is_empty() {
            return Err(LogisticsError::MissingCapabilities { missing });
        }

        // Busy (LIN-013): only an idle ship can be assigned.
        let body_id = match &ship.state {
            ShipState::IdleAtBody { body_id } => body_id.clone(),
            _ => return Err(LogisticsError::ShipBusy),
        };

        // Location (LIN-014): the ship's body must be a stop on the line.
        let route_id = self.outgoing_leg(&line, &body_id).ok_or_else(|| {
            LogisticsError::ShipNotAtLineStop {
                ship_body_id: body_id.clone(),
                ship_body_name: self.body_name(&body_id),
            }
        })?;

        let ship = self
            .ships
            .iter_mut()
            .find(|ship| ship.id == ship_id)
            .expect("ship located above");
        ship.state = ShipState::Loading {
            line_id: line.id,
            route_id,
            body_id,
            dwell_ticks: 0,
        };
        Ok(())
    }

    /// Remove a ship from its line (LIN-040). While loading, park immediately
    /// (LIN-042); while in transit, finish the leg and park on arrival
    /// (LIN-041, honored by the tick).
    pub fn unassign_ship(&mut self, ship_id: &str) -> Result<(), LogisticsError> {
        let index = self
            .ships
            .iter()
            .position(|ship| ship.id == ship_id)
            .ok_or_else(|| LogisticsError::ShipNotFound {
                ship_id: ship_id.to_string(),
            })?;

        if !self.ships[index].runs_a_line() {
            return Err(LogisticsError::ShipNotAssigned {
                ship_id: ship_id.to_string(),
            });
        }

        match &self.ships[index].state {
            ShipState::Loading { body_id, .. } => {
                let body_id = body_id.clone();
                self.ships[index].state = ShipState::IdleAtBody { body_id };
            }
            ShipState::InTransit { .. } => {
                self.unassign_pending.insert(ship_id.to_string());
            }
            // Refused above: an idle ship runs no line.
            ShipState::IdleAtBody { .. } => {}
        }
        Ok(())
    }

    /// Derived stats for an un-built candidate (SHB-017), with the verdict on
    /// whether it can be built right now. Pure read — no ship is
    /// created and no credits change.
    pub fn preview_build(
        &self,
        engine_id: &str,
        payload_id: &str,
    ) -> Result<BuildPreview, FleetError> {
        let engine = self
            .config
            .engine(engine_id)
            .ok_or_else(|| FleetError::EngineNotFound {
                engine_id: engine_id.to_string(),
            })?;
        let payload =
            self.config
                .payload(payload_id)
                .ok_or_else(|| FleetError::PayloadNotFound {
                    payload_id: payload_id.to_string(),
                })?;

        let econ = &self.config.economy;
        let build_cost = candidate_cost(engine, payload);
        Ok(BuildPreview {
            speed: speed(engine.power, payload.size),
            capacity: payload.capacity,
            build_cost,
            maintenance_per_tick: engine_maintenance(engine.power, 0, econ)
                + payload_maintenance(payload.size, 0, econ),
            fuel_per_leg: engine_fuel(engine.power, econ),
            blocker: BuildBlocker::for_cost(build_cost, self.credits.value()),
        })
    }

    /// Build a ship from one engine + one payload (SHB-010/011/012/013/015):
    /// validate the catalog refs, debit the combined cost (reject if
    /// unaffordable), and deliver the ship idle where its engine can be.
    pub fn build_ship(&mut self, engine_id: &str, payload_id: &str) -> Result<(), FleetError> {
        let engine = self
            .config
            .engine(engine_id)
            .ok_or_else(|| FleetError::EngineNotFound {
                engine_id: engine_id.to_string(),
            })?;
        let payload =
            self.config
                .payload(payload_id)
                .ok_or_else(|| FleetError::PayloadNotFound {
                    payload_id: payload_id.to_string(),
                })?;

        let cost = candidate_cost(engine, payload);
        if let Some(blocker) = BuildBlocker::for_cost(cost, self.credits.value()) {
            return Err(blocker.into());
        }
        let delivered_at = if engine.capabilities.contains(&Capability::Atmospheric) {
            SURFACE_BODY_ID
        } else {
            ORBIT_BODY_ID
        };

        self.credits = self.credits.spend(Credits::new(cost));
        let ordinal = self.next_ordinal;
        self.next_ordinal += 1;
        self.ships.push(Ship::assemble(
            format!("ship{ordinal}"),
            format!("Ship {ordinal}"),
            engine_id.to_string(),
            payload_id.to_string(),
            delivered_at.to_string(),
        ));
        Ok(())
    }

    /// Scrap a ship (SHB-040/041): allowed only when idle and unassigned; its
    /// upkeep stops, no refund is given.
    pub fn scrap_ship(&mut self, ship_id: &str) -> Result<(), FleetError> {
        let index = self
            .ships
            .iter()
            .position(|ship| ship.id == ship_id)
            .ok_or_else(|| FleetError::ShipNotFound {
                ship_id: ship_id.to_string(),
            })?;

        if !self.ships[index].can_scrap() {
            return Err(FleetError::ShipNotIdle);
        }

        self.unassign_pending.remove(ship_id);
        self.cargo.remove(ship_id);
        self.ships.remove(index);
        Ok(())
    }

    /// The route id of the leg of `line` that departs `body_id`, if any.
    fn outgoing_leg(&self, line: &Line, body_id: &str) -> Option<String> {
        line.route_ids
            .iter()
            .filter_map(|rid| self.routes.iter().find(|route| &route.id == rid))
            .find(|route| route.from_body_id == body_id)
            .map(|route| route.id.clone())
    }

    pub fn advance_tick(&mut self) {
        self.tick += 1;

        // Each body makes or uses its share of the resource (MKT-011).
        let max_stock = self.config.market.max_stock;
        for market in &mut self.markets {
            market.advance(max_stock);
        }

        // Pass 0 — operating costs + ageing for every ship, every tick, idle
        // or moving (SHB-030/032/034/035). Maintenance may push credits below
        // zero (SHB-036).
        for index in 0..self.ships.len() {
            let Some((power, size)) = self.ship_power_size(index) else {
                continue;
            };
            let maintenance =
                engine_maintenance(power, self.ships[index].engine.age, &self.config.economy)
                    + payload_maintenance(
                        size,
                        self.ships[index].payload.age,
                        &self.config.economy,
                    );
            self.credits = self.credits.spend(Credits::new(maintenance));
            self.ships[index].engine.age += 1;
            self.ships[index].payload.age += 1;
        }

        // Pass 1 — InTransit ships advance. On arrival each earns size × base
        // fare (SHB-023) then parks (LIN-041) or auto-continues (LIN-022/023).
        // `just_continued` marks ships that entered Loading this tick so Pass 2
        // does not also advance them — one state-step per tick (LIN-024).
        let mut just_continued: BTreeSet<usize> = BTreeSet::new();
        for index in 0..self.ships.len() {
            let arrival = match &mut self.ships[index].state {
                ShipState::InTransit {
                    line_id,
                    to_body_id,
                    progress_ticks,
                    duration_ticks,
                    ..
                } => {
                    *progress_ticks += 1;
                    if progress_ticks >= duration_ticks {
                        Some((line_id.clone(), to_body_id.clone()))
                    } else {
                        None
                    }
                }
                _ => None,
            };

            let Some((line_id, arrival_body)) = arrival else {
                continue;
            };

            self.settle_arrival(index, &arrival_body);

            let ship_id = self.ships[index].id.clone();
            if self.unassign_pending.remove(&ship_id) {
                self.ships[index].state = ShipState::IdleAtBody {
                    body_id: arrival_body,
                };
            } else if let Some(line) = self.lines.iter().find(|line| line.id == line_id).cloned() {
                if let Some(next_route_id) = self.outgoing_leg(&line, &arrival_body) {
                    self.ships[index].state = ShipState::Loading {
                        line_id,
                        route_id: next_route_id,
                        body_id: arrival_body,
                        dwell_ticks: 0,
                    };
                    just_continued.insert(index);
                } else {
                    self.ships[index].state = ShipState::IdleAtBody {
                        body_id: arrival_body,
                    };
                }
            } else {
                self.ships[index].state = ShipState::IdleAtBody {
                    body_id: arrival_body,
                };
            }
        }

        // Pass 2 — Loading ships dwell `turnaround_ticks` (SHB-051) then depart
        // into transit, paying fuel on departure (SHB-033). Transit duration is
        // the leg's base travel ÷ speed (SHB-021).
        let turnaround = self.config.time.turnaround_ticks;
        for index in 0..self.ships.len() {
            if just_continued.contains(&index) {
                continue;
            }
            let (line_id, route_id, body_id, dwell) = match &self.ships[index].state {
                ShipState::Loading {
                    line_id,
                    route_id,
                    body_id,
                    dwell_ticks,
                } => (
                    line_id.clone(),
                    route_id.clone(),
                    body_id.clone(),
                    *dwell_ticks,
                ),
                _ => continue,
            };

            if dwell + 1 < turnaround {
                if let ShipState::Loading { dwell_ticks, .. } = &mut self.ships[index].state {
                    *dwell_ticks += 1;
                }
                continue;
            }

            // A leg or a block the world no longer holds: the ship parks where
            // it is, as one whose line is gone does (DEBT-039).
            let Some(route) = self.routes.iter().find(|route| route.id == route_id) else {
                self.park_broken_ship(index, body_id, "its leg");
                continue;
            };
            let (to_body_id, base_travel) = (route.to_body_id.clone(), route.duration_ticks);
            let Some((power, size)) = self.ship_power_size(index) else {
                self.park_broken_ship(index, body_id, "a fitted block");
                continue;
            };
            self.credits = self
                .credits
                .spend(Credits::new(engine_fuel(power, &self.config.economy)));
            self.load_cargo(index, &body_id, &to_body_id);
            self.ships[index].state = ShipState::InTransit {
                line_id,
                route_id,
                from_body_id: body_id,
                to_body_id,
                progress_ticks: 0,
                duration_ticks: transit_ticks(base_travel, power, size),
            };
        }
    }

    /// The world shaped for the main view: each ship with the lines it may
    /// take (LIN-016), each line with the ships running it (LIN-019), and the
    /// build catalog (SHB-060). Fitted blocks resolve to display attributes.
    /// Infallible, including with an empty fleet (e.g. the player scrapped
    /// their last ship).
    pub fn snapshot(&self) -> WorldSnapshot {
        WorldSnapshot {
            tick: self.tick,
            credits: self.credits,
            in_debt: self.credits.is_debt(),
            bodies: self.bodies.clone(),
            routes: self.routes.clone(),
            ships: self
                .ships
                .iter()
                .filter_map(|ship| {
                    Some(FleetShip {
                        ship: self.resolve_ship(ship)?,
                        position: self.ship_position(ship),
                        activity: self.ship_activity(ship),
                        line_name: ship.line_id().map(|line_id| self.line_name(line_id)),
                        parks_on_arrival: self.parks_on_arrival(ship),
                        cargo_units: self.cargo.get(&ship.id).map(|cargo| cargo.units),
                        line_options: self.line_options_for(ship),
                    })
                })
                .collect(),
            lines: self
                .lines
                .iter()
                .map(|line| LineCard {
                    line: line.clone(),
                    leg_count: u32::try_from(line.route_ids.len()).unwrap_or(u32::MAX),
                    requires: line.required_capabilities(&self.routes),
                    ship_names: self.ships_running(line),
                })
                .collect(),
            engine_catalog: self.config.engines.clone(),
            payload_catalog: self.config.payloads.clone(),
            market: self.market_view(),
        }
    }

    /// How the resource is priced, from the balance (MKT-020, MKT-021).
    fn price_rule(&self) -> PriceRule {
        let market = &self.config.market;
        PriceRule {
            base_price: market.base_price,
            target_stock: market.target_stock,
            floor: market.min_price,
            ceiling: market.max_price,
        }
    }

    /// The unit price at `body_id` now, when that body trades the resource.
    fn price_at(&self, body_id: &str) -> Option<Credits> {
        let rule = self.price_rule();
        self.markets
            .iter()
            .find(|market| market.body_id == body_id)
            .map(|market| rule.price(market.stock))
    }

    /// The market as the main view shows it (MKT-040).
    fn market_view(&self) -> MarketView {
        let rule = self.price_rule();
        MarketView {
            resource_name: self.config.market.resource_name.clone(),
            rows: self
                .markets
                .iter()
                .map(|market| MarketRow {
                    body_id: market.body_id.clone(),
                    body_name: self.body_name(&market.body_id),
                    flow: match market.flow_per_tick {
                        0 => Flow::None,
                        made if made > 0 => Flow::Produces {
                            per_tick: made.unsigned_abs(),
                        },
                        used => Flow::Uses {
                            per_tick: used.unsigned_abs(),
                        },
                    },
                    stock: market.stock,
                    price: rule.price(market.stock),
                    trend: market.trend(&rule),
                })
                .collect(),
            last_delivery: self.last_delivery.clone(),
        }
    }

    /// Whether the ship at `index` carries freight (MKT-030).
    fn carries_freight(&self, index: usize) -> bool {
        self.config
            .payload(&self.ships[index].payload.payload_id)
            .is_some_and(|payload| payload.payload_type == PayloadType::Freight)
    }

    /// A freighter leaves `from_body_id` for `to_body_id` (MKT-030): it loads
    /// what its hold takes, as far as the stock goes, when the resource is
    /// dearer where it is going; otherwise it leaves empty.
    fn load_cargo(&mut self, index: usize, from_body_id: &str, to_body_id: &str) {
        if !self.carries_freight(index) {
            return;
        }
        let (Some(bought_at), Some(sells_at)) =
            (self.price_at(from_body_id), self.price_at(to_body_id))
        else {
            return;
        };
        if sells_at.value() <= bought_at.value() {
            return;
        }
        let capacity = self
            .config
            .payload(&self.ships[index].payload.payload_id)
            .map_or(0, |payload| payload.capacity);
        let Some(origin) = self
            .markets
            .iter_mut()
            .find(|market| market.body_id == from_body_id)
        else {
            return;
        };
        let units = origin.take(capacity);
        if units > 0 {
            self.cargo.insert(
                self.ships[index].id.clone(),
                Cargo {
                    units,
                    unit_cost: bought_at,
                },
            );
        }
    }

    /// The ship at `index` arrives at `body_id` and is paid (SHB-023, MKT-034):
    /// a passenger ship its fare; a freighter the price difference on what it
    /// unloads, and nothing when its hold is empty.
    fn settle_arrival(&mut self, index: usize, body_id: &str) {
        if !self.carries_freight(index) {
            let Some((_, size)) = self.ship_power_size(index) else {
                return;
            };
            self.credits = self
                .credits
                .add(Credits::new(payload_revenue(size, &self.config.economy)));
            return;
        }
        // A hold never outlives its leg (MKT-033). A freighter only loads for a
        // body that trades (MKT-030), and a load refuses a hold bound anywhere
        // else (MKT-013), so the price is always there.
        let Some(cargo) = self.cargo.remove(&self.ships[index].id) else {
            return;
        };
        let Some(sold_at) = self.price_at(body_id) else {
            return;
        };
        let max_stock = self.config.market.max_stock;
        if let Some(destination) = self
            .markets
            .iter_mut()
            .find(|market| market.body_id == body_id)
        {
            destination.put(cargo.units, max_stock);
        }
        let earned = cargo.earning_at(sold_at);
        self.credits = self.credits.add(earned);
        self.last_delivery = Some(Delivery {
            ship_name: self.ships[index].name.clone(),
            body_name: self.body_name(body_id),
            units: cargo.units,
            bought_at: cargo.unit_cost,
            sold_at,
            earned,
        });
    }

    /// Every line with its verdict for an idle ship (LIN-016). A ship that is
    /// not idle reports none: it must be unassigned and come to rest first.
    fn line_options_for(&self, ship: &Ship) -> Vec<LineEligibility> {
        let ShipState::IdleAtBody { body_id } = &ship.state else {
            return Vec::new();
        };
        self.lines
            .iter()
            .map(|line| {
                let blocker = self.line_blocker_for(ship, body_id, line);
                LineEligibility {
                    line_id: line.id.clone(),
                    line_name: line.name.clone(),
                    eligible: blocker.is_none(),
                    blocker,
                }
            })
            .collect()
    }

    /// A body's display name. `validate` rejects a world whose ships, routes
    /// or lines name an unknown id, so the id fallback in these three lookups
    /// only keeps the snapshot infallible.
    fn body_name(&self, body_id: &str) -> String {
        self.bodies
            .iter()
            .find(|body| body.id == body_id)
            .map_or_else(|| body_id.to_string(), |body| body.name.clone())
    }

    fn route_name(&self, route_id: &str) -> String {
        self.routes
            .iter()
            .find(|route| route.id == route_id)
            .map_or_else(|| route_id.to_string(), |route| route.name.clone())
    }

    fn line_name(&self, line_id: &str) -> String {
        self.lines
            .iter()
            .find(|line| line.id == line_id)
            .map_or_else(|| line_id.to_string(), |line| line.name.clone())
    }

    /// What a ship is doing, every id resolved to its name (LIN-027).
    fn ship_activity(&self, ship: &Ship) -> ShipActivity {
        match &ship.state {
            ShipState::IdleAtBody { body_id } => ShipActivity::Idle {
                body_name: self.body_name(body_id),
            },
            ShipState::Loading {
                body_id, route_id, ..
            } => ShipActivity::Loading {
                body_name: self.body_name(body_id),
                route_name: self.route_name(route_id),
            },
            ShipState::InTransit {
                from_body_id,
                to_body_id,
                progress_ticks,
                duration_ticks,
                ..
            } => ShipActivity::InTransit {
                from_name: self.body_name(from_body_id),
                to_name: self.body_name(to_body_id),
                progress_ticks: *progress_ticks,
                duration_ticks: *duration_ticks,
            },
        }
    }

    /// Where a body sits in world units. `validate` rejects a world whose
    /// ships or routes name an unknown body, so the origin fallback only keeps
    /// the snapshot infallible.
    fn body_position(&self, body_id: &str) -> [f64; 2] {
        self.bodies
            .iter()
            .find(|body| body.id == body_id)
            .map(|body| body.position)
            .unwrap_or_default()
    }

    /// Where a ship is in world units (LIN-025): on its body while idle or
    /// loading, and along the straight leg between two bodies, in proportion
    /// to the ticks already travelled, while in transit.
    fn ship_position(&self, ship: &Ship) -> [f64; 2] {
        match &ship.state {
            ShipState::IdleAtBody { body_id } | ShipState::Loading { body_id, .. } => {
                self.body_position(body_id)
            }
            ShipState::InTransit {
                from_body_id,
                to_body_id,
                ..
            } => {
                let from = self.body_position(from_body_id);
                let to = self.body_position(to_body_id);
                let fraction = ship.leg_fraction();
                [
                    from[0] + (to[0] - from[0]) * fraction,
                    from[1] + (to[1] - from[1]) * fraction,
                ]
            }
        }
    }

    /// Names of the ships running `line`, in fleet order (LIN-019).
    fn ships_running(&self, line: &Line) -> Vec<String> {
        self.ships
            .iter()
            .filter(|ship| ship.line_id() == Some(line.id.as_str()))
            .map(|ship| ship.name.clone())
            .collect()
    }

    /// Resolve a ship's fitted blocks to their catalog attributes for display
    /// (SHB-062).
    /// None for a ship whose block is not in the catalog (DEBT-039).
    fn resolve_ship(&self, ship: &Ship) -> Option<ShipView> {
        let (engine, payload) = self.ship_specs(ship)?;
        Some(ShipView {
            id: ship.id.clone(),
            name: ship.name.clone(),
            engine: ShipEngine::resolve(engine, ship.engine.age),
            payload: ShipPayload::resolve(payload, ship.payload.age),
            state: ship.state.clone(),
            capabilities: engine.capabilities.clone(),
            line_id: ship.line_id().map(str::to_string),
            can_scrap: ship.can_scrap(),
            can_unassign: ship.runs_a_line() && !self.parks_on_arrival(ship),
            leg_progress_percent: ship.leg_progress_percent(),
        })
    }

    /// Whether `ship`, unassigned in transit, is to park when it arrives
    /// (LIN-047). Only a ship in transit is.
    fn parks_on_arrival(&self, ship: &Ship) -> bool {
        matches!(ship.state, ShipState::InTransit { .. })
            && self.unassign_pending.contains(&ship.id)
    }

    /// Why a ship idle at `body_id` cannot take `line`: capabilities first, then
    /// location (LIN-012, LIN-014).
    fn line_blocker_for(
        &self,
        ship: &Ship,
        body_id: &str,
        line: &Line,
    ) -> Option<EligibilityBlocker> {
        let missing = self.missing_capabilities(ship, line);
        if !missing.is_empty() {
            return Some(EligibilityBlocker::MissingCapabilities { missing });
        }
        if self.outgoing_leg(line, body_id).is_some() {
            None
        } else {
            Some(EligibilityBlocker::ShipNotAtLineStop {
                ship_body_id: body_id.to_string(),
                ship_body_name: self.body_name(body_id),
            })
        }
    }

    fn validate(&self) -> Result<()> {
        // An id names one thing: commands and lookups act on the first match.
        let mut seen = BTreeSet::new();
        let ids = (self.bodies.iter().map(|body| ("body", &body.id)))
            .chain(self.routes.iter().map(|route| ("route", &route.id)))
            .chain(self.lines.iter().map(|line| ("line", &line.id)))
            .chain(self.ships.iter().map(|ship| ("ship", &ship.id)));
        for (kind, id) in ids {
            if !seen.insert((kind, id.as_str())) {
                bail!("duplicate {kind} id {id:?}");
            }
        }
        // Where new ships are delivered (SHB-053).
        for delivery in [SURFACE_BODY_ID, ORBIT_BODY_ID] {
            if !self.bodies.iter().any(|body| body.id == delivery) {
                bail!("the world has no {delivery:?}, where ships are delivered");
            }
        }
        // Figures the price rule can work with (MKT-014).
        let figures = &self.config.market;
        if figures.target_stock == 0
            || figures.max_stock == 0
            || figures.min_price < 0
            || figures.min_price > figures.max_price
        {
            bail!("the market figures are incoherent");
        }
        // One market per body, at a body that exists, holding no more than a
        // body can (MKT-013).
        for market in &self.markets {
            if !self.bodies.iter().any(|body| body.id == market.body_id) {
                bail!("market references unknown body {:?}", market.body_id);
            }
            if !seen.insert(("market", market.body_id.as_str())) {
                bail!("duplicate market for body {:?}", market.body_id);
            }
            if market.stock > figures.max_stock {
                bail!("market at {:?} holds more than a body can", market.body_id);
            }
        }
        // Only a freighter in transit toward a body that trades holds units
        // (MKT-013).
        for ship_id in self.cargo.keys() {
            let bound_for_a_market = self
                .ships
                .iter()
                .position(|ship| ship.id == *ship_id)
                .is_some_and(|index| match &self.ships[index].state {
                    ShipState::InTransit { to_body_id, .. } => {
                        self.carries_freight(index) && self.price_at(to_body_id).is_some()
                    }
                    _ => false,
                });
            if !bound_for_a_market {
                bail!("{ship_id:?} holds units but is not a freighter in transit to a market");
            }
        }
        // A hold takes no more than the payload's capacity (MKT-031).
        for (ship_id, cargo) in &self.cargo {
            let capacity = self
                .ships
                .iter()
                .find(|ship| ship.id == *ship_id)
                .and_then(|ship| self.config.payload(&ship.payload.payload_id))
                .map_or(0, |payload| payload.capacity);
            if cargo.units > capacity {
                bail!("{ship_id:?} holds more units than its payload takes");
            }
        }

        for route in &self.routes {
            if route.duration_ticks == 0 {
                bail!("route {} must have a positive duration", route.id);
            }
            if !self.bodies.iter().any(|body| body.id == route.from_body_id) {
                bail!(
                    "route {} references unknown from body {}",
                    route.id,
                    route.from_body_id
                );
            }
            if !self.bodies.iter().any(|body| body.id == route.to_body_id) {
                bail!(
                    "route {} references unknown to body {}",
                    route.id,
                    route.to_body_id
                );
            }
        }

        for ship in &self.ships {
            if self.config.engine(&ship.engine.engine_id).is_none() {
                bail!(
                    "ship {} references unknown engine '{}'",
                    ship.id,
                    ship.engine.engine_id
                );
            }
            if self.config.payload(&ship.payload.payload_id).is_none() {
                bail!(
                    "ship {} references unknown payload '{}'",
                    ship.id,
                    ship.payload.payload_id
                );
            }

            match &ship.state {
                ShipState::IdleAtBody { body_id } => {
                    if !self.bodies.iter().any(|body| body.id == *body_id) {
                        bail!("ship {} references unknown body {body_id}", ship.id);
                    }
                }
                ShipState::Loading {
                    line_id,
                    route_id,
                    body_id,
                    ..
                } => {
                    if !self.lines.iter().any(|line| line.id == *line_id) {
                        bail!("ship {} references unknown line {line_id}", ship.id);
                    }
                    if !self.routes.iter().any(|route| route.id == *route_id) {
                        bail!("ship {} references unknown route {route_id}", ship.id);
                    }
                    if !self.bodies.iter().any(|body| body.id == *body_id) {
                        bail!("ship {} references unknown body {body_id}", ship.id);
                    }
                }
                ShipState::InTransit {
                    line_id,
                    route_id,
                    from_body_id,
                    to_body_id,
                    progress_ticks,
                    duration_ticks,
                } => {
                    if !self.lines.iter().any(|line| line.id == *line_id) {
                        bail!("ship {} references unknown line {line_id}", ship.id);
                    }
                    if !self.routes.iter().any(|route| route.id == *route_id) {
                        bail!("ship {} references unknown route {route_id}", ship.id);
                    }
                    if progress_ticks > duration_ticks {
                        bail!("ship {} progress exceeds duration", ship.id);
                    }
                    if !self.bodies.iter().any(|body| body.id == *from_body_id) {
                        bail!(
                            "ship {} references unknown from body {from_body_id}",
                            ship.id
                        );
                    }
                    if !self.bodies.iter().any(|body| body.id == *to_body_id) {
                        bail!("ship {} references unknown to body {to_body_id}", ship.id);
                    }
                }
            }
        }

        for line in &self.lines {
            line.validate(&self.routes)
                .map_err(|message| anyhow::anyhow!(message))?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod lin_tests {
    use super::{Credits, FleetShip, ShipState, World};
    use crate::context::logistics::{EligibilityBlocker, LineEligibility, LogisticsError};
    use crate::shared::domain::Capability;

    // A valid 2-leg Earth ↔ Station ferry line; ship1 = baseline build
    // (Chemical Mk I + Passenger size 1), idle at earth. Route base travel = 3.
    const SEED_WITH_LINE: &str = r#"{
      "tick": 0,
      "credits": 0,
      "bodies": [
        { "id": "earth", "name": "Earth", "position": [0, 0] },
        { "id": "earth-station", "name": "Earth Space Station", "position": [40, 0] }
      ],
      "routes": [
        { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 3, "requires": ["atmospheric"] },
        { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 3, "requires": ["atmospheric"] }
      ],
      "ships": [
        { "id": "ship1", "name": "Ship 1", "engine": { "engine_id": "chemical-mk1", "age": 0 }, "payload": { "payload_id": "passenger-1", "age": 0 }, "state": { "kind": "IdleAtBody", "body_id": "earth" } }
      ],
      "lines": [
        { "id": "ferry-line", "name": "Ferry Line", "route_ids": ["earth-to-station", "station-to-earth"] }
      ]
    }"#;

    // ship1 starts at earth-station (second stop).
    const SEED_SHIP_AT_STATION: &str = r#"{
      "tick": 0,
      "credits": 0,
      "bodies": [
        { "id": "earth", "name": "Earth", "position": [0, 0] },
        { "id": "earth-station", "name": "Earth Space Station", "position": [40, 0] }
      ],
      "routes": [
        { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 3, "requires": ["atmospheric"] },
        { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 3, "requires": ["atmospheric"] }
      ],
      "ships": [
        { "id": "ship1", "name": "Ship 1", "engine": { "engine_id": "chemical-mk1", "age": 0 }, "payload": { "payload_id": "passenger-1", "age": 0 }, "state": { "kind": "IdleAtBody", "body_id": "earth-station" } }
      ],
      "lines": [
        { "id": "ferry-line", "name": "Ferry Line", "route_ids": ["earth-to-station", "station-to-earth"] }
      ]
    }"#;

    // A deep-space line: the atmospheric baseline engine cannot fly it (LIN-012).
    const SEED_DEEP_SPACE_LINE: &str = r#"{
      "tick": 0,
      "credits": 0,
      "bodies": [
        { "id": "earth", "name": "Earth", "position": [0, 0] },
        { "id": "earth-station", "name": "Earth Space Station", "position": [40, 0] }
      ],
      "routes": [
        { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 3, "requires": ["deep-space"] },
        { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 3, "requires": ["deep-space"] }
      ],
      "ships": [
        { "id": "ship1", "name": "Ship 1", "engine": { "engine_id": "chemical-mk1", "age": 0 }, "payload": { "payload_id": "passenger-1", "age": 0 }, "state": { "kind": "IdleAtBody", "body_id": "earth" } }
      ],
      "lines": [
        { "id": "moon-line", "name": "Lunar Line", "route_ids": ["earth-to-station", "station-to-earth"] }
      ]
    }"#;

    // ---- assign_ship_to_line — happy path (LIN-011) ---------------------------

    #[test]
    fn test_assign_ship_to_line_idle_at_first_stop_enters_loading() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("idle ferry at Earth should accept the ferry line");
        assert_eq!(
            world.ships[0].state,
            ShipState::Loading {
                line_id: "ferry-line".to_string(),
                route_id: "earth-to-station".to_string(),
                body_id: "earth".to_string(),
                dwell_ticks: 0,
            },
        );
    }

    #[test]
    fn test_assign_ship_to_line_idle_at_second_stop_uses_that_stop_outgoing_leg() {
        let mut world = World::from_seed_json(SEED_SHIP_AT_STATION).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("idle ferry at Station should accept the ferry line");
        assert_eq!(
            world.ships[0].state,
            ShipState::Loading {
                line_id: "ferry-line".to_string(),
                route_id: "station-to-earth".to_string(),
                body_id: "earth-station".to_string(),
                dwell_ticks: 0,
            },
        );
    }

    #[test]
    fn test_assign_ship_after_unassign_is_immediately_reeligible() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("initial assign");
        world
            .unassign_ship("ship1")
            .expect("unassign while loading");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("re-assignment of idle parked ship must succeed");
        assert!(matches!(world.ships[0].state, ShipState::Loading { .. }));
    }

    // ---- assign_ship_to_line — error paths ------------------------------------

    #[test]
    fn test_assign_ship_to_a_line_it_lacks_a_capability_for_is_rejected() {
        let mut world = World::from_seed_json(SEED_DEEP_SPACE_LINE).expect("seed must load");
        let err = world
            .assign_ship_to_line("ship1", "moon-line")
            .expect_err("an atmospheric engine cannot fly a deep-space line");
        assert!(
            matches!(
                &err,
                LogisticsError::MissingCapabilities { missing }
                    if *missing == [Capability::DeepSpace].into()
            ),
            "expected the missing deep space, got: {err:?}"
        );
    }

    #[test]
    fn test_assign_ship_to_line_already_loading_is_rejected_ship_busy() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("first assign");
        let err = world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect_err("ship already loading must be rejected");
        assert!(matches!(err, LogisticsError::ShipBusy), "got: {err:?}");
    }

    #[test]
    fn test_assign_ship_to_line_in_transit_is_rejected_ship_busy() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        // Dwell is 4 ticks (turnaround); the 4th tick departs into transit.
        for _ in 0..4 {
            world.advance_tick();
        }
        assert!(matches!(world.ships[0].state, ShipState::InTransit { .. }));
        let err = world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect_err("ship in transit must be rejected");
        assert!(matches!(err, LogisticsError::ShipBusy), "got: {err:?}");
    }

    #[test]
    fn test_assign_ship_to_line_not_at_a_stop_is_rejected() {
        const SEED_SHIP_OFF_LINE: &str = r#"{
          "tick": 0, "credits": 0,
          "bodies": [
            { "id": "earth", "name": "Earth", "position": [0, 0] },
            { "id": "earth-station", "name": "Earth Space Station", "position": [40, 0] },
            { "id": "moon", "name": "Moon", "position": [100, 0] }
          ],
          "routes": [
            { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 3, "requires": ["atmospheric"] },
            { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 3, "requires": ["atmospheric"] }
          ],
          "ships": [
            { "id": "ship1", "name": "Ship 1", "engine": { "engine_id": "chemical-mk1", "age": 0 }, "payload": { "payload_id": "passenger-1", "age": 0 }, "state": { "kind": "IdleAtBody", "body_id": "moon" } }
          ],
          "lines": [
            { "id": "ferry-line", "name": "Ferry Line", "route_ids": ["earth-to-station", "station-to-earth"] }
          ]
        }"#;
        let mut world = World::from_seed_json(SEED_SHIP_OFF_LINE).expect("seed must load");
        let err = world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect_err("ship not at a line stop must be rejected");
        assert!(
            matches!(err, LogisticsError::ShipNotAtLineStop { ref ship_body_id, ref ship_body_name } if ship_body_id == "moon" && ship_body_name == "Moon"),
            "got: {err:?}"
        );

        // LIN-028: the option's reason names that body.
        let option = world.snapshot().ships.remove(0).line_options.remove(0);
        assert_eq!(
            option.blocker,
            Some(EligibilityBlocker::ShipNotAtLineStop {
                ship_body_id: "moon".into(),
                ship_body_name: "Moon".into(),
            })
        );
    }

    #[test]
    fn test_assign_ship_to_line_unknown_ship_is_rejected() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        let err = world
            .assign_ship_to_line("ghost", "ferry-line")
            .expect_err("unknown ship id must be rejected");
        assert!(
            matches!(err, LogisticsError::ShipNotFound { ref ship_id } if ship_id == "ghost"),
            "got: {err:?}"
        );
    }

    #[test]
    fn test_assign_ship_to_line_unknown_line_is_rejected() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        let err = world
            .assign_ship_to_line("ship1", "ghost-line")
            .expect_err("unknown line id must be rejected");
        assert!(
            matches!(err, LogisticsError::LineNotFound { ref line_id } if line_id == "ghost-line"),
            "got: {err:?}"
        );
    }

    // ---- advance_tick auto-shuttle (turnaround dwell = 4, base travel = 3) -----

    // SHB-051 (amends LIN-020): the dwell lasts `turnaround_ticks` (4), not 1.
    #[test]
    fn test_advance_tick_loading_dwell_lasts_turnaround_ticks() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");

        // Still Loading after 3 of the 4 dwell ticks.
        for _ in 0..3 {
            world.advance_tick();
        }
        assert!(
            matches!(
                world.ships[0].state,
                ShipState::Loading { dwell_ticks: 3, .. }
            ),
            "must still be dwelling after 3 ticks, got: {:?}",
            world.ships[0].state
        );

        // The 4th tick departs into transit (SHB-021: ceil(3 / 1) = 3).
        world.advance_tick();
        assert_eq!(
            world.ships[0].state,
            ShipState::InTransit {
                line_id: "ferry-line".to_string(),
                route_id: "earth-to-station".to_string(),
                from_body_id: "earth".to_string(),
                to_body_id: "earth-station".to_string(),
                progress_ticks: 0,
                duration_ticks: 3,
            },
        );
    }

    // SHB-021/022 (amends LIN-022): first leg = 4 dwell + 3 transit = 7 ticks,
    // then auto-continues into the return leg's dwell.
    #[test]
    fn test_advance_tick_arrival_continues_on_next_leg() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        for _ in 0..7 {
            world.advance_tick();
        }
        assert_eq!(
            world.ships[0].state,
            ShipState::Loading {
                line_id: "ferry-line".to_string(),
                route_id: "station-to-earth".to_string(),
                body_id: "earth-station".to_string(),
                dwell_ticks: 0,
            },
        );
    }

    // LIN-023: after the last leg the ship wraps to the first leg (cyclic).
    // Round trip = 2 × 7 = 14 ticks.
    #[test]
    fn test_advance_tick_cyclic_wrap_last_to_first_leg() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        for _ in 0..14 {
            world.advance_tick();
        }
        assert_eq!(
            world.ships[0].state,
            ShipState::Loading {
                line_id: "ferry-line".to_string(),
                route_id: "earth-to-station".to_string(),
                body_id: "earth".to_string(),
                dwell_ticks: 0,
            },
        );
    }

    // LIN-024: a ship that arrives and enters Loading within a tick does not
    // also advance that tick.
    #[test]
    fn test_advance_tick_continuation_is_one_state_step_per_tick() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        for _ in 0..7 {
            world.advance_tick();
        }
        assert!(
            matches!(
                world.ships[0].state,
                ShipState::Loading { dwell_ticks: 0, .. }
            ),
            "freshly continued ship must still be dwelling (LIN-024), got: {:?}",
            world.ships[0].state
        );
    }

    // ---- operating economy (SHB-023/030/033/035/036) --------------------------

    // SHB-030/036: an idle, never-assigned ship still pays maintenance every
    // tick, and credits may go negative.
    #[test]
    fn test_idle_ship_pays_maintenance_and_credits_go_negative() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world.advance_tick();
        // engine 20 + payload 5 = 25/tick at age 0.
        assert_eq!(world.credits.value(), -25);
    }

    // SHB-036: the world says when the player is in debt; zero is not a debt.
    #[test]
    fn test_shb_036_the_world_reports_a_debt_below_zero_only() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        for (balance, in_debt) in [(1, false), (0, false), (-1, true)] {
            world.credits = Credits::new(balance);
            assert_eq!(world.snapshot().in_debt, in_debt, "balance {balance}");
        }
    }

    // SHB-035: both blocks age one tick per tick.
    #[test]
    fn test_block_age_advances_each_tick() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world.advance_tick();
        world.advance_tick();
        assert_eq!(world.ships[0].engine.age, 2);
        assert_eq!(world.ships[0].payload.age, 2);
    }

    // SHB-023/033: first arrival (tick 7) nets reward − maintenance − fuel.
    //   7 ticks maintenance (25 each) = 175; fuel on departure (tick 4) = 200;
    //   size-1 reward on arrival = 1000  →  1000 − 175 − 200 = 625.
    #[test]
    fn test_first_arrival_net_economy() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        for _ in 0..7 {
            world.advance_tick();
        }
        assert_eq!(world.credits.value(), 625);
    }

    // SHB-023: a full baseline round trip (14 ticks, 2 arrivals) nets +1250.
    //   14 × 25 maintenance = 350; 2 × 200 fuel = 400; 2 × 1000 reward = 2000.
    #[test]
    fn test_round_trip_net_profit_is_baseline_design_target() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        for _ in 0..14 {
            world.advance_tick();
        }
        assert_eq!(world.credits.value(), 1250);
    }

    // ---- unassign_ship (LIN-041 / 042 / 043) ----------------------------------

    #[test]
    fn test_unassign_while_loading_parks_immediately() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        world
            .unassign_ship("ship1")
            .expect("unassign while loading");
        assert_eq!(
            world.ships[0].state,
            ShipState::IdleAtBody {
                body_id: "earth".to_string()
            },
        );
    }

    #[test]
    fn test_unassign_in_transit_finishes_leg_rewards_then_parks() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        // Depart into transit (4 dwell ticks), then unassign mid-transit.
        for _ in 0..4 {
            world.advance_tick();
        }
        assert!(matches!(world.ships[0].state, ShipState::InTransit { .. }));
        world.unassign_ship("ship1").expect("unassign in transit");
        // Finish the 3-tick leg → arrive and park.
        for _ in 0..3 {
            world.advance_tick();
        }
        assert_eq!(
            world.ships[0].state,
            ShipState::IdleAtBody {
                body_id: "earth-station".to_string()
            },
        );
    }

    #[test]
    fn test_unassign_in_transit_parks_not_continues() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        for _ in 0..4 {
            world.advance_tick();
        }
        world.unassign_ship("ship1").expect("unassign");
        for _ in 0..4 {
            world.advance_tick();
        }
        assert!(matches!(world.ships[0].state, ShipState::IdleAtBody { .. }));
    }

    #[test]
    fn test_unassign_free_ship_returns_ship_not_assigned() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        let err = world
            .unassign_ship("ship1")
            .expect_err("unassigning a free ship must be rejected");
        assert!(
            matches!(err, LogisticsError::ShipNotAssigned { ref ship_id } if ship_id == "ship1"),
            "got: {err:?}"
        );
    }

    #[test]
    fn test_unassign_unknown_ship_returns_ship_not_found() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        let err = world
            .unassign_ship("ghost")
            .expect_err("unknown ship id must be rejected");
        assert!(
            matches!(err, LogisticsError::ShipNotFound { ref ship_id } if ship_id == "ghost"),
            "got: {err:?}"
        );
    }

    // ---- WorldSnapshot — eligibility + catalog + resolved ships ----------------

    #[test]
    fn test_snapshot_carries_build_catalog_and_resolved_ship() {
        let world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        let snapshot = world.snapshot();
        assert_eq!(snapshot.engine_catalog.len(), 5);
        assert_eq!(snapshot.payload_catalog.len(), 6);
        // Ship is resolved to display attributes (SHB-062).
        assert_eq!(snapshot.ships[0].ship.engine.brand, "Tsiolkovsky Dynamics");
        assert_eq!(snapshot.ships[0].ship.payload.size, 1);
        assert_eq!(snapshot.ships[0].ship.engine.age, 0);
    }

    /// Two ships idle at Earth: the seeded one and a freshly built one.
    fn world_with_two_ships() -> World {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world.credits = Credits::new(10_000_000);
        world
            .build_ship("chemical-mk1", "passenger-1")
            .expect("second ship builds");
        world
    }

    fn option_for<'a>(ship: &'a FleetShip, line_id: &str) -> &'a LineEligibility {
        ship.line_options
            .iter()
            .find(|option| option.line_id == line_id)
            .expect("the ship lists that line")
    }

    // TODO-003 / LIN-016: every idle ship lists every line, each with its verdict.
    #[test]
    fn test_snapshot_gives_each_idle_ship_its_own_line_options() {
        let world = world_with_two_ships();
        let snapshot = world.snapshot();
        assert_eq!(snapshot.ships.len(), 2);
        for ship in &snapshot.ships {
            assert_eq!(ship.line_options.len(), world.lines.len());
            let option = option_for(ship, "ferry-line");
            assert!(option.eligible);
            assert_eq!(option.blocker, None);
        }
    }

    // TODO-003 / LIN-016: a ship that is not idle reports no line.
    #[test]
    fn test_snapshot_offers_no_line_to_a_ship_already_running_one() {
        let mut world = world_with_two_ships();
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        let snapshot = world.snapshot();
        assert!(snapshot.ships[0].line_options.is_empty());
        assert!(option_for(&snapshot.ships[1], "ferry-line").eligible);
    }

    // TODO-003 / LIN-018: a line the ship cannot run carries the reason.
    #[test]
    fn test_snapshot_line_option_names_the_capabilities_the_ship_lacks() {
        let world = World::from_seed_json(SEED_DEEP_SPACE_LINE).expect("seed must load");
        let snapshot = world.snapshot();
        let option = option_for(&snapshot.ships[0], "moon-line");
        assert!(!option.eligible);
        assert!(
            matches!(
                &option.blocker,
                Some(EligibilityBlocker::MissingCapabilities { missing })
                    if *missing == [Capability::DeepSpace].into()
            ),
            "got: {:?}",
            option.blocker
        );
    }

    // TODO-003: assigning names the ship — the other one is left alone.
    #[test]
    fn test_assign_ship_to_line_assigns_the_named_ship_only() {
        let mut world = world_with_two_ships();
        world
            .assign_ship_to_line("ship2", "ferry-line")
            .expect("assign the second ship");
        assert!(matches!(world.ships[0].state, ShipState::IdleAtBody { .. }));
        assert_eq!(world.ships[1].line_id(), Some("ferry-line"));
    }

    // TODO-003 / LIN-017: two ships run the same line, each at its own position.
    #[test]
    fn test_two_ships_run_the_same_line_each_at_its_own_position() {
        let mut world = world_with_two_ships();
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign the first ship");
        for _ in 0..4 {
            world.advance_tick();
        }
        world
            .assign_ship_to_line("ship2", "ferry-line")
            .expect("assign the second ship");
        for _ in 0..3 {
            world.advance_tick();
        }
        assert_eq!(world.ships[0].line_id(), Some("ferry-line"));
        assert_eq!(world.ships[1].line_id(), Some("ferry-line"));
        assert_ne!(
            world.ships[0].state, world.ships[1].state,
            "the later ship is behind the earlier one"
        );
    }

    // TODO-003 / LIN-017: each ship on a shared line earns its own fares.
    #[test]
    fn test_two_ships_on_the_same_line_each_earn_their_own_fares() {
        // The second ship carries twice the payload, so its fares differ.
        fn credits_after(assigned: &[&str]) -> i64 {
            let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
            world.credits = Credits::new(10_000_000);
            world
                .build_ship("chemical-mk1", "passenger-2")
                .expect("second ship builds");
            for ship_id in assigned {
                world
                    .assign_ship_to_line(ship_id, "ferry-line")
                    .expect("assign");
            }
            for _ in 0..40 {
                world.advance_tick();
            }
            world.credits.value()
        }
        let nobody = credits_after(&[]);
        let first_gain = credits_after(&["ship1"]) - nobody;
        let second_gain = credits_after(&["ship2"]) - nobody;
        let both_gain = credits_after(&["ship1", "ship2"]) - nobody;
        assert!(
            first_gain > 0 && second_gain > 0,
            "each ship earns on its own"
        );
        assert_ne!(
            first_gain, second_gain,
            "a different payload earns differently"
        );
        assert_eq!(both_gain, first_gain + second_gain);
    }

    // TODO-003: on the wire a ship and a line are flat — the view reads
    // `ship.id` and `ship.line_options` side by side.
    #[test]
    fn test_snapshot_ships_and_lines_serialize_flat() {
        let snapshot = world_with_two_ships().snapshot();
        let ship = serde_json::to_value(&snapshot.ships[0]).expect("serializes");
        for key in ["id", "state", "line_id", "can_scrap", "line_options"] {
            assert!(ship.get(key).is_some(), "ship has `{key}` at the top level");
        }
        assert!(ship.get("ship").is_none());

        let line = serde_json::to_value(&snapshot.lines[0]).expect("serializes");
        for key in ["id", "name", "route_ids", "ship_names"] {
            assert!(line.get(key).is_some(), "line has `{key}` at the top level");
        }
        assert!(line.get("line").is_none());
    }

    // TODO-003: each line lists the ships running it, in fleet order.
    #[test]
    fn test_snapshot_lists_the_ships_running_each_line() {
        let mut world = world_with_two_ships();
        let none = world.snapshot();
        assert!(none.lines[0].ship_names.is_empty());

        world
            .assign_ship_to_line("ship2", "ferry-line")
            .expect("assign");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        let both = world.snapshot();
        assert_eq!(both.lines[0].ship_names, vec!["Ship 1", "Ship 2"]);
    }

    // ---- Line validation at boot (LIN-050 / 051 / 053) ------------------------

    #[test]
    fn test_from_seed_json_rejects_single_leg_line() {
        const SEED_ONE_LEG_LINE: &str = r#"{
          "tick": 0, "credits": 0,
          "bodies": [
            { "id": "earth", "name": "Earth", "position": [0, 0] },
            { "id": "earth-station", "name": "Earth Space Station", "position": [40, 0] }
          ],
          "routes": [
            { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth", "to_body_id": "earth-station", "duration_ticks": 3, "requires": ["atmospheric"] }
          ],
          "ships": [
            { "id": "ship1", "name": "Ship 1", "engine": { "engine_id": "chemical-mk1", "age": 0 }, "payload": { "payload_id": "passenger-1", "age": 0 }, "state": { "kind": "IdleAtBody", "body_id": "earth" } }
          ],
          "lines": [
            { "id": "bad-line", "name": "One Leg", "route_ids": ["earth-to-station"] }
          ]
        }"#;
        let err = World::from_seed_json(SEED_ONE_LEG_LINE)
            .expect_err("single-leg line must be rejected (LIN-051)");
        assert!(err.to_string().contains("at least 2 legs"), "got: {err}");
    }

    #[test]
    fn test_from_seed_json_rejects_dangling_route_in_line() {
        const SEED_DANGLING_ROUTE: &str = r#"{
          "tick": 0, "credits": 0,
          "bodies": [
            { "id": "earth", "name": "Earth", "position": [0, 0] },
            { "id": "earth-station", "name": "Earth Space Station", "position": [40, 0] }
          ],
          "routes": [
            { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth", "to_body_id": "earth-station", "duration_ticks": 3, "requires": ["atmospheric"] }
          ],
          "ships": [
            { "id": "ship1", "name": "Ship 1", "engine": { "engine_id": "chemical-mk1", "age": 0 }, "payload": { "payload_id": "passenger-1", "age": 0 }, "state": { "kind": "IdleAtBody", "body_id": "earth" } }
          ],
          "lines": [
            { "id": "bad-line", "name": "Dangling", "route_ids": ["earth-to-station", "ghost-route"] }
          ]
        }"#;
        let err = World::from_seed_json(SEED_DANGLING_ROUTE)
            .expect_err("line with unknown route must be rejected (LIN-053)");
        assert!(err.to_string().contains("ghost-route"), "got: {err}");
    }

    #[test]
    fn test_from_seed_json_rejects_unknown_engine() {
        const SEED_BAD_ENGINE: &str = r#"{
          "tick": 0, "credits": 0,
          "bodies": [
            { "id": "earth", "name": "Earth", "position": [0, 0] },
            { "id": "earth-station", "name": "Earth Space Station", "position": [40, 0] }
          ],
          "routes": [
            { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 3, "requires": ["atmospheric"] },
            { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 3, "requires": ["atmospheric"] }
          ],
          "ships": [
            { "id": "ship1", "name": "Ship 1", "engine": { "engine_id": "warp-core", "age": 0 }, "payload": { "payload_id": "passenger-1", "age": 0 }, "state": { "kind": "IdleAtBody", "body_id": "earth" } }
          ],
          "lines": [
            { "id": "ferry-line", "name": "Ferry Line", "route_ids": ["earth-to-station", "station-to-earth"] }
          ]
        }"#;
        let err = World::from_seed_json(SEED_BAD_ENGINE)
            .expect_err("unknown engine id must be rejected at load");
        assert!(err.to_string().contains("warp-core"), "got: {err}");
    }

    // LIN-058: a route that needs a capability outside the set never loads.
    #[test]
    fn test_from_seed_json_rejects_a_route_needing_an_unknown_capability() {
        let seed = SEED_WITH_LINE.replacen(
            r#""requires": ["atmospheric"]"#,
            r#""requires": ["warp"]"#,
            1,
        );
        assert_ne!(seed, SEED_WITH_LINE);
        let err = World::from_seed_json(&seed).expect_err("an unknown capability is rejected");
        assert!(format!("{err:#}").contains("warp"), "got: {err:#}");
    }

    // SHB-018 / LIN-056: a ship says what it can do and a line what it needs.
    #[test]
    fn test_snapshot_reports_the_capabilities_of_ships_and_lines() {
        let snapshot = World::from_seed_json(SEED_DEEP_SPACE_LINE)
            .expect("seed must load")
            .snapshot();
        assert_eq!(
            snapshot.ships[0].ship.capabilities,
            [Capability::Atmospheric].into()
        );
        let moon_line = snapshot
            .lines
            .iter()
            .find(|line| line.line.id == "moon-line")
            .expect("the deep-space line");
        assert_eq!(moon_line.requires, [Capability::DeepSpace].into());
    }

    // SHB-053: a game does not start on a world without a body ships are
    // delivered at.
    #[test]
    fn test_from_seed_json_rejects_a_world_without_a_delivery_body() {
        for (delivery, other) in [("earth-station", "orbital"), ("earth", "terra")] {
            let seed =
                SEED_WITH_LINE.replace(&format!(r#""{delivery}""#), &format!(r#""{other}""#));
            assert_ne!(seed, SEED_WITH_LINE);
            let err = World::from_seed_json(&seed).expect_err("no delivery body");
            assert!(
                format!("{err:#}").contains("where ships are delivered"),
                "{delivery}: {err:#}"
            );
        }
    }

    // SHB-015: a ship whose engine is not atmospheric is delivered at the station.
    #[test]
    fn test_a_ship_that_is_not_atmospheric_is_delivered_at_the_station() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world.credits = Credits::new(5_000_000);
        world
            .build_ship("tide-mk1", "passenger-1")
            .expect("the deep-space ship is built");
        assert_eq!(
            world.ships[1].state,
            ShipState::IdleAtBody {
                body_id: "earth-station".to_string()
            }
        );
        // An engine that gives nothing is built in orbit too.
        for engine in &mut world.config.engines {
            engine.capabilities.clear();
        }
        world
            .build_ship("chemical-mk1", "passenger-1")
            .expect("built");
        assert_eq!(
            world.ships[2].state,
            ShipState::IdleAtBody {
                body_id: "earth-station".to_string()
            }
        );
    }

    // LIN-016: when a ship is at no stop of a line and lacks a capability it
    // needs, the missing capability is the reason reported.
    #[test]
    fn test_missing_capabilities_are_reported_before_the_wrong_location() {
        let mut world = World::from_seed_json(SEED_DEEP_SPACE_LINE).expect("seed must load");
        world.bodies.push(crate::context::cartography::Body {
            id: "moon".into(),
            name: "Moon".into(),
            position: [70.0, 20.0],
        });
        world.ships[0].state = ShipState::IdleAtBody {
            body_id: "moon".into(),
        };
        let snapshot = world.snapshot();
        let option = option_for(&snapshot.ships[0], "moon-line");
        assert!(
            matches!(
                &option.blocker,
                Some(EligibilityBlocker::MissingCapabilities { .. })
            ),
            "got: {:?}",
            option.blocker
        );
        let err = world
            .assign_ship_to_line("ship1", "moon-line")
            .expect_err("refused");
        assert!(
            matches!(err, LogisticsError::MissingCapabilities { .. }),
            "got: {err:?}"
        );
    }

    // SHB-013 / LIN-012: a ship whose engine gives no capability lacks every
    // one a line needs, and still takes a line that needs none.
    #[test]
    fn test_a_ship_with_no_capability_takes_only_a_line_that_needs_none() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        for engine in &mut world.config.engines {
            engine.capabilities.clear();
        }
        assert!(world.snapshot().ships[0].ship.capabilities.is_empty());
        let err = world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect_err("the line needs what the ship lacks");
        assert!(
            matches!(
                &err,
                LogisticsError::MissingCapabilities { missing }
                    if *missing == [Capability::Atmospheric].into()
            ),
            "got: {err:?}"
        );

        for route in &mut world.routes {
            route.requires.clear();
        }
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("a line that needs nothing takes it");
    }

    // LIN-057 / LIN-012: a line that needs nothing is refused to no ship on
    // that ground.
    #[test]
    fn test_a_line_that_needs_nothing_takes_any_ship() {
        let seed =
            SEED_DEEP_SPACE_LINE.replace(r#""requires": ["deep-space"]"#, r#""requires": []"#);
        assert_ne!(seed, SEED_DEEP_SPACE_LINE);
        let world = World::from_seed_json(&seed).expect("seed must load");
        let snapshot = world.snapshot();
        let moon_line = snapshot
            .lines
            .iter()
            .find(|line| line.line.id == "moon-line")
            .expect("the line");
        assert!(moon_line.requires.is_empty());
        let option = snapshot.ships[0]
            .line_options
            .iter()
            .find(|option| option.line_id == "moon-line")
            .expect("the option");
        assert!(
            !matches!(
                option.blocker,
                Some(EligibilityBlocker::MissingCapabilities { .. })
            ),
            "got: {:?}",
            option.blocker
        );
    }

    #[test]
    fn test_from_seed_json_rejects_open_cycle_line() {
        // Legs that don't chain end-to-end: earth→station then moon→earth.
        const SEED_OPEN_CYCLE: &str = r#"{
          "tick": 0, "credits": 0,
          "bodies": [
            { "id": "earth", "name": "Earth", "position": [0, 0] },
            { "id": "earth-station", "name": "Earth Space Station", "position": [40, 0] },
            { "id": "moon", "name": "Moon", "position": [100, 0] }
          ],
          "routes": [
            { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth", "to_body_id": "earth-station", "duration_ticks": 3, "requires": ["atmospheric"] },
            { "id": "moon-to-earth",     "name": "Moon -> Earth",    "from_body_id": "moon",  "to_body_id": "earth",         "duration_ticks": 3, "requires": ["atmospheric"] }
          ],
          "ships": [
            { "id": "ship1", "name": "Ship 1", "engine": { "engine_id": "chemical-mk1", "age": 0 }, "payload": { "payload_id": "passenger-1", "age": 0 }, "state": { "kind": "IdleAtBody", "body_id": "earth" } }
          ],
          "lines": [
            { "id": "bad-line", "name": "Open Cycle", "route_ids": ["earth-to-station", "moon-to-earth"] }
          ]
        }"#;
        let err = World::from_seed_json(SEED_OPEN_CYCLE)
            .expect_err("open-cycle line must be rejected (LIN-050)");
        assert!(err.to_string().contains("not a closed cycle"), "got: {err}");
    }

    // ---- DEBT-039: a block or a leg the world no longer holds --------------
    // `validate` refuses such a world on start and load; these break it after,
    // as a command that skipped `validate` would, and the looper goes on.

    #[test]
    fn test_a_ship_whose_engine_is_gone_pays_and_ages_nothing() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world.ships[0].engine.engine_id = "gone".to_string();
        let credits = world.credits;
        world.advance_tick();
        assert_eq!(world.credits, credits);
        assert_eq!(world.ships[0].engine.age, 0);
        assert_eq!(world.tick, 1);
    }

    #[test]
    fn test_a_loading_ship_whose_leg_is_gone_parks_where_it_is() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        world.routes.retain(|route| route.id != "earth-to-station");
        for _ in 0..4 {
            world.advance_tick();
        }
        assert_eq!(
            world.ships[0].state,
            ShipState::IdleAtBody {
                body_id: "earth".to_string()
            },
        );
    }

    #[test]
    fn test_a_loading_ship_whose_payload_is_gone_parks_where_it_is() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        world.ships[0].payload.payload_id = "gone".to_string();
        for _ in 0..4 {
            world.advance_tick();
        }
        assert_eq!(
            world.ships[0].state,
            ShipState::IdleAtBody {
                body_id: "earth".to_string()
            },
        );
    }

    #[test]
    fn test_an_arriving_ship_whose_payload_is_gone_earns_no_fare() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        for _ in 0..4 {
            world.advance_tick();
        }
        assert!(matches!(world.ships[0].state, ShipState::InTransit { .. }));
        world.ships[0].payload.payload_id = "gone".to_string();
        let credits = world.credits;
        for _ in 0..3 {
            world.advance_tick();
        }
        assert_eq!(world.credits, credits);
    }

    #[test]
    fn test_the_snapshot_leaves_out_a_ship_whose_block_is_gone() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world.ships[0].engine.engine_id = "gone".to_string();
        assert!(world.snapshot().ships.is_empty());
    }

    // A line that asks for no capability takes the ship; it parks before it
    // leaves instead of flying without an engine.
    #[test]
    fn test_a_ship_whose_engine_is_gone_never_leaves_a_line_that_asks_nothing() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        for route in &mut world.routes {
            route.requires = Default::default();
        }
        world.ships[0].engine.engine_id = "gone".to_string();
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("a line that asks nothing takes any ship");
        for _ in 0..4 {
            world.advance_tick();
        }
        assert_eq!(
            world.ships[0].state,
            ShipState::IdleAtBody {
                body_id: "earth".to_string()
            },
        );
    }

    #[test]
    fn test_a_ship_whose_engine_is_gone_takes_no_line() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world.ships[0].engine.engine_id = "gone".to_string();
        assert!(matches!(
            world.assign_ship_to_line("ship1", "ferry-line"),
            Err(LogisticsError::MissingCapabilities { .. })
        ));
    }
}

#[cfg(test)]
mod build_tests {
    use super::{Credits, ShipState, World};
    use crate::context::fleet::{BuildBlocker, FleetError};

    const SEED_WITH_LINE: &str = r#"{
      "tick": 0, "credits": 0,
      "bodies": [
        { "id": "earth", "name": "Earth", "position": [0, 0] },
        { "id": "earth-station", "name": "Earth Space Station", "position": [40, 0] }
      ],
      "routes": [
        { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 3, "requires": ["atmospheric"] },
        { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 3, "requires": ["atmospheric"] }
      ],
      "ships": [
        { "id": "ship1", "name": "Ship 1", "engine": { "engine_id": "chemical-mk1", "age": 0 }, "payload": { "payload_id": "passenger-1", "age": 0 }, "state": { "kind": "IdleAtBody", "body_id": "earth" } }
      ],
      "lines": [
        { "id": "ferry-line", "name": "Ferry Line", "route_ids": ["earth-to-station", "station-to-earth"] }
      ]
    }"#;

    fn world_with_credits(amount: i64) -> World {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world.credits = Credits::new(amount);
        world
    }

    // SHB-017: preview reports derived stats for the baseline candidate.
    #[test]
    fn test_preview_build_reports_baseline_stats() {
        let world = world_with_credits(0);
        let preview = world
            .preview_build("chemical-mk1", "passenger-1")
            .expect("baseline candidate previews");
        assert_eq!(preview.speed, 1.0);
        assert_eq!(preview.capacity, 10);
        assert_eq!(preview.build_cost, 570_000);
        assert_eq!(preview.maintenance_per_tick, 25);
        assert_eq!(preview.fuel_per_leg, 200);
    }

    // SHB-017 / TODO-004: the Mk II previews as the stronger engine it is —
    // four times the speed of the baseline with the same payload — and builds.
    #[test]
    fn test_the_plasma_mk2_previews_and_builds() {
        let mut world = world_with_credits(2_000_000);
        let preview = world
            .preview_build("plasma-mk2", "passenger-1")
            .expect("the Mk II previews");
        assert_eq!(preview.speed, 4.0);
        assert_eq!(preview.build_cost, 1_270_000);
        assert!(preview.blocker.is_none());
        world
            .build_ship("plasma-mk2", "passenger-1")
            .expect("the Mk II is built");
        assert_eq!(world.credits.value(), 730_000);
        let built = world.snapshot().ships.remove(1);
        assert_eq!(built.ship.engine.mark, "Mk II");
        assert!(matches!(
            &built.ship.state,
            ShipState::IdleAtBody { body_id } if body_id == "earth"
        ));
    }

    // SHB-017: the preview carries the verdict — unaffordable, with the figures.
    #[test]
    fn test_preview_build_reports_insufficient_credits_as_blocker() {
        let world = world_with_credits(100);
        let preview = world
            .preview_build("chemical-mk1", "passenger-1")
            .expect("baseline candidate previews");
        assert_eq!(
            preview.blocker,
            Some(BuildBlocker::InsufficientCredits {
                required: 570_000,
                available: 100,
            })
        );
    }

    // SHB-017: one credit short is blocked — the rule is `credits < cost`.
    #[test]
    fn test_preview_build_is_blocked_one_credit_short() {
        let world = world_with_credits(569_999);
        let preview = world
            .preview_build("chemical-mk1", "passenger-1")
            .expect("baseline candidate previews");
        assert_eq!(
            preview.blocker,
            Some(BuildBlocker::InsufficientCredits {
                required: 570_000,
                available: 569_999,
            })
        );
    }

    // SHB-017/036: a player in debt is blocked, and told how deep the debt is.
    #[test]
    fn test_preview_build_reports_negative_credits_as_available() {
        let world = world_with_credits(-50);
        let preview = world
            .preview_build("chemical-mk1", "passenger-1")
            .expect("baseline candidate previews");
        assert_eq!(
            preview.blocker,
            Some(BuildBlocker::InsufficientCredits {
                required: 570_000,
                available: -50,
            })
        );
    }

    // SHB-012/017: the build is refused with the figures the preview announced.
    #[test]
    fn test_build_ship_is_refused_with_the_figures_the_preview_reported() {
        let mut world = world_with_credits(100);
        let blocker = world
            .preview_build("chemical-mk1", "passenger-1")
            .expect("baseline candidate previews")
            .blocker
            .expect("an unaffordable candidate is blocked");
        let err = world
            .build_ship("chemical-mk1", "passenger-1")
            .expect_err("unaffordable build must be rejected");
        let BuildBlocker::InsufficientCredits {
            required,
            available,
        } = blocker;
        assert!(matches!(
            err,
            FleetError::InsufficientCredits { required: r, available: a } if r == required && a == available
        ));
    }

    // SHB-017: credits that exactly cover the cost leave the build unblocked.
    #[test]
    fn test_preview_build_has_no_blocker_when_credits_cover_the_cost() {
        let world = world_with_credits(570_000);
        let preview = world
            .preview_build("chemical-mk1", "passenger-1")
            .expect("baseline candidate previews");
        assert_eq!(preview.blocker, None);
    }

    #[test]
    fn test_preview_build_unknown_engine_is_rejected() {
        let world = world_with_credits(0);
        let err = world
            .preview_build("warp-core", "passenger-1")
            .expect_err("unknown engine must be rejected");
        assert!(
            matches!(err, FleetError::EngineNotFound { ref engine_id } if engine_id == "warp-core")
        );
    }

    // SHB-010/011/015: build debits the combined cost and delivers an
    // atmospheric ship idle at Earth.
    #[test]
    fn test_build_ship_debits_cost_and_delivers_an_atmospheric_ship_at_earth() {
        let mut world = world_with_credits(600_000);
        world
            .build_ship("chemical-mk1", "passenger-1")
            .expect("affordable build must succeed");
        assert_eq!(world.ships.len(), 2);
        assert_eq!(world.credits.value(), 30_000);
        let built = &world.ships[1];
        assert_eq!(built.engine.engine_id, "chemical-mk1");
        assert_eq!(built.engine.age, 0);
        assert_eq!(
            built.state,
            ShipState::IdleAtBody {
                body_id: "earth".to_string()
            }
        );
    }

    // SHB-012: a build the player cannot afford is rejected, no ship created.
    #[test]
    fn test_build_ship_insufficient_credits_is_rejected() {
        let mut world = world_with_credits(0);
        let err = world
            .build_ship("chemical-mk1", "passenger-1")
            .expect_err("unaffordable build must be rejected");
        assert!(matches!(
            err,
            FleetError::InsufficientCredits {
                required: 570_000,
                available: 0
            }
        ));
        assert_eq!(world.ships.len(), 1, "no ship created on rejected build");
    }

    #[test]
    fn test_build_ship_unknown_payload_is_rejected() {
        let mut world = world_with_credits(10_000_000);
        let err = world
            .build_ship("chemical-mk1", "ghost-pod")
            .expect_err("unknown payload must be rejected");
        assert!(
            matches!(err, FleetError::PayloadNotFound { ref payload_id } if payload_id == "ghost-pod")
        );
    }

    // SHB-025: a ship's loadout is fixed after build — there is no refit path,
    // so the fitted block ids never change; only their age advances.
    #[test]
    fn test_ship_composition_is_fixed_after_build() {
        let mut world = world_with_credits(1_000_000);
        world
            .build_ship("ntr-mk1", "freight-2")
            .expect("affordable build");
        let built = &world.ships[1];
        assert_eq!(built.engine.engine_id, "ntr-mk1");
        assert_eq!(built.payload.payload_id, "freight-2");

        for _ in 0..5 {
            world.advance_tick();
        }

        let aged = &world.ships[1];
        assert_eq!(aged.engine.engine_id, "ntr-mk1", "engine id is immutable");
        assert_eq!(
            aged.payload.payload_id, "freight-2",
            "payload id is immutable"
        );
        assert_eq!(aged.engine.age, 5, "only age advances");
    }

    // SHB-040: scrapping an idle ship removes it.
    #[test]
    fn test_scrap_idle_ship_removes_it() {
        let mut world = world_with_credits(0);
        world
            .scrap_ship("ship1")
            .expect("idle ship can be scrapped");
        assert!(world.ships.is_empty());
    }

    // SHB-041: a ship in motion cannot be scrapped.
    #[test]
    fn test_scrap_busy_ship_is_rejected() {
        let mut world = world_with_credits(0);
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        let err = world
            .scrap_ship("ship1")
            .expect_err("a loading/in-motion ship cannot be scrapped");
        assert!(matches!(err, FleetError::ShipNotIdle));
        assert_eq!(world.ships.len(), 1, "ship not removed on rejected scrap");
    }

    // DEBT-019: the snapshot tells the view what an idle ship may do, and the
    // commands agree with it.
    #[test]
    fn test_snapshot_says_an_idle_ship_can_be_scrapped_and_not_unassigned() {
        let mut world = world_with_credits(0);
        let view = world.snapshot().ships.remove(0).ship;
        assert!(view.can_scrap);
        assert!(!view.can_unassign);
        assert_eq!(view.line_id, None);

        assert!(world.unassign_ship("ship1").is_err());
        assert!(world.scrap_ship("ship1").is_ok());
    }

    // DEBT-019: same for a ship running a line.
    #[test]
    fn test_snapshot_says_an_assigned_ship_can_be_unassigned_and_not_scrapped() {
        let mut world = world_with_credits(0);
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        let view = world.snapshot().ships.remove(0).ship;
        assert!(!view.can_scrap);
        assert!(view.can_unassign);
        assert_eq!(view.line_id.as_deref(), Some("ferry-line"));

        assert!(world.scrap_ship("ship1").is_err());
        assert!(world.unassign_ship("ship1").is_ok());
    }

    // DEBT-019: and for a ship in transit — the flag and the commands agree.
    #[test]
    fn test_snapshot_and_commands_agree_for_a_ship_in_transit() {
        let mut world = world_with_credits(0);
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        for _ in 0..20 {
            if matches!(world.ships[0].state, ShipState::InTransit { .. }) {
                break;
            }
            world.advance_tick();
        }
        assert!(matches!(world.ships[0].state, ShipState::InTransit { .. }));

        let view = world.snapshot().ships.remove(0).ship;
        assert!(!view.can_scrap);
        assert!(view.can_unassign);
        assert!(world.scrap_ship("ship1").is_err());
        assert!(world.unassign_ship("ship1").is_ok());
        // LIN-044/046: it stays assigned until it arrives; asking again is accepted.
        assert_eq!(
            world.snapshot().ships[0].ship.line_id.as_deref(),
            Some("ferry-line")
        );
        assert!(world.unassign_ship("ship1").is_ok());
    }

    /// `ship1` on its line and under way.
    fn world_with_a_ship_in_transit() -> World {
        let mut world = world_with_credits(0);
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        for _ in 0..20 {
            if matches!(world.ships[0].state, ShipState::InTransit { .. }) {
                break;
            }
            world.advance_tick();
        }
        assert!(matches!(world.ships[0].state, ShipState::InTransit { .. }));
        world
    }

    // LIN-047 / LIN-048: once unassigned in transit a ship says it is to park
    // on arrival and no longer offers the unassign, until it parks.
    #[test]
    fn test_a_ship_unassigned_in_transit_reports_it_is_to_park_until_it_parks() {
        let mut world = world_with_a_ship_in_transit();
        let before = world.snapshot().ships.remove(0);
        assert!(!before.parks_on_arrival);
        assert!(before.ship.can_unassign);

        world.unassign_ship("ship1").expect("unassign in transit");
        let pending = world.snapshot().ships.remove(0);
        assert!(pending.parks_on_arrival);
        assert!(!pending.ship.can_unassign);
        assert_eq!(pending.line_name.as_deref(), Some("Ferry Line"));

        // LIN-046: asking again is accepted and changes nothing.
        world.unassign_ship("ship1").expect("repeat is accepted");
        assert_eq!(world.snapshot().ships.remove(0), pending);

        for _ in 0..20 {
            if matches!(world.ships[0].state, ShipState::IdleAtBody { .. }) {
                break;
            }
            world.advance_tick();
        }
        let parked = world.snapshot().ships.remove(0);
        assert!(matches!(parked.ship.state, ShipState::IdleAtBody { .. }));
        assert!(!parked.parks_on_arrival);
        assert!(!parked.ship.can_unassign);
    }

    // LIN-047: a ship unassigned while loading parks at once and never reports
    // a park to come.
    #[test]
    fn test_a_ship_unassigned_while_loading_does_not_report_a_park_to_come() {
        let mut world = world_with_credits(0);
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        assert!(matches!(world.ships[0].state, ShipState::Loading { .. }));
        world
            .unassign_ship("ship1")
            .expect("unassign while loading");
        let ship = world.snapshot().ships.remove(0);
        assert!(matches!(ship.ship.state, ShipState::IdleAtBody { .. }));
        assert!(!ship.parks_on_arrival);
    }

    // LIN-047: a ship that is not in transit reports no park to come, even
    // marked as still to park (#91: a saved game may mark one).
    #[test]
    fn test_a_ship_not_in_transit_reports_no_park_to_come() {
        let mut world = world_with_credits(0);
        world.unassign_pending.insert("ship1".into());
        assert!(!world.snapshot().ships[0].parks_on_arrival);

        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign");
        assert!(matches!(world.ships[0].state, ShipState::Loading { .. }));
        assert!(!world.snapshot().ships[0].parks_on_arrival);
    }

    #[test]
    fn test_scrap_unknown_ship_is_rejected() {
        let mut world = world_with_credits(0);
        let err = world
            .scrap_ship("ghost")
            .expect_err("unknown ship must be rejected");
        assert!(matches!(err, FleetError::ShipNotFound { ref ship_id } if ship_id == "ghost"));
    }

    // SHB-010: ship ids come from a monotonic counter, so a scrap-then-build
    // sequence never reuses an id of a surviving ship.
    #[test]
    fn test_build_after_scrap_does_not_reuse_ship_id() {
        let mut world = world_with_credits(2_000_000);
        world
            .build_ship("chemical-mk1", "passenger-1")
            .expect("build ship2");
        assert_eq!(world.ships[1].id, "ship2");
        world.scrap_ship("ship1").expect("scrap the idle starter");
        world
            .build_ship("chemical-mk1", "passenger-1")
            .expect("build again");
        let ids: Vec<&str> = world.ships.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["ship2", "ship3"], "ids must stay unique");
    }
}

#[cfg(test)]
mod tests {
    use super::{Credits, PayloadType, ShipState, World};

    // The real shipped seed. Guards `assets/data/v0_world.json` against
    // malformed reference data.
    const SEED: &str = include_str!("../../../../../assets/data/v0_world.json");

    #[test]
    fn test_world_from_seed_json_loads_v0_world() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");
        assert_eq!(world.tick, 0);
        assert_eq!(world.bodies.len(), 3);
        assert_eq!(world.routes.len(), 4);
        assert_eq!(world.ships.len(), 1);
        assert_eq!(world.lines.len(), 2);
        // LIN-057: the Earth–Station routes need `atmospheric`, the
        // Station–Moon routes `deep-space`, 12 ticks each way.
        use crate::shared::domain::Capability;
        for route in &world.routes {
            let to_or_from_the_moon = route.from_body_id == "moon" || route.to_body_id == "moon";
            let needed = if to_or_from_the_moon {
                assert_eq!(route.duration_ticks, 12, "{}", route.id);
                Capability::DeepSpace
            } else {
                Capability::Atmospheric
            };
            assert_eq!(route.requires, [needed].into(), "{}", route.id);
        }
        // SHB-019: each catalog engine reports what it gives.
        let gives: Vec<_> = world
            .snapshot()
            .engine_catalog
            .into_iter()
            .map(|engine| {
                (
                    engine.id,
                    engine.capabilities.into_iter().collect::<Vec<_>>(),
                )
            })
            .collect();
        assert_eq!(
            gives,
            vec![
                ("chemical-mk1".to_string(), vec![Capability::Atmospheric]),
                ("ntr-mk1".to_string(), vec![Capability::Atmospheric]),
                ("plasma-mk1".to_string(), vec![Capability::Atmospheric]),
                ("plasma-mk2".to_string(), vec![Capability::Atmospheric]),
                ("tide-mk1".to_string(), vec![Capability::DeepSpace]),
            ]
        );
    }

    // TODO-004: a deep-space ship is delivered at the station, takes the Moon
    // run and is refused the Earth shuttle; an atmospheric ship, the reverse.
    #[test]
    fn test_a_deep_space_ship_runs_the_moon_and_an_atmospheric_one_the_shuttle() {
        use crate::context::logistics::LogisticsError;
        use crate::shared::domain::Capability;
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        world.credits = Credits::new(2_000_000);
        world
            .build_ship("tide-mk1", "freight-1")
            .expect("the deep-space freighter is built");
        let built = world.snapshot().ships.remove(1);
        assert_eq!(built.ship.capabilities, [Capability::DeepSpace].into());
        assert!(
            matches!(&built.ship.state, ShipState::IdleAtBody { body_id } if body_id == "earth-station"),
            "delivered at the station (SHB-015), got: {:?}",
            built.ship.state
        );

        let shuttle = world
            .assign_ship_to_line("ship2", "earth-station-shuttle")
            .expect_err("a deep-space ship cannot climb out of Earth's gravity");
        assert!(
            matches!(&shuttle, LogisticsError::MissingCapabilities { missing } if *missing == [Capability::Atmospheric].into()),
            "got: {shuttle:?}"
        );
        let moon = world
            .assign_ship_to_line("ship1", "station-moon-run")
            .expect_err("an atmospheric ship cannot fly to the Moon");
        assert!(
            matches!(&moon, LogisticsError::MissingCapabilities { missing } if *missing == [Capability::DeepSpace].into()),
            "got: {moon:?}"
        );

        // The Moon run trades like any other. With the station supplied, ice is
        // dearer on the Moon: the freighter loads at the station (MKT-030), is
        // paid the difference on the Moon (MKT-034), and leaves the Moon empty,
        // the station being the cheaper end.
        world
            .assign_ship_to_line("ship2", "station-moon-run")
            .expect("the deep-space ship takes the Moon run");
        for market in &mut world.markets {
            if market.body_id == "earth-station" {
                market.stock = 200;
            }
        }
        let bound_for = |world: &World| match &world.ships[1].state {
            ShipState::InTransit { to_body_id, .. } => Some(to_body_id.clone()),
            _ => None,
        };
        let run_until_bound_for = |world: &mut World, body: &str| {
            for _ in 0..60 {
                if bound_for(world).as_deref() == Some(body) {
                    return;
                }
                world.advance_tick();
            }
            panic!("ship2 never left for {body}");
        };
        run_until_bound_for(&mut world, "moon");
        assert_eq!(world.snapshot().ships[1].cargo_units, Some(10));
        run_until_bound_for(&mut world, "earth-station");
        let delivery = world
            .snapshot()
            .market
            .last_delivery
            .expect("the freighter delivered on the Moon");
        assert_eq!(delivery.ship_name, "Ship 2");
        assert_eq!(delivery.body_name, "Moon");
        assert!(delivery.earned.value() > 0, "{delivery:?}");
        assert_eq!(
            delivery.earned.value(),
            i64::from(delivery.units) * (delivery.sold_at.value() - delivery.bought_at.value()),
            "{delivery:?}"
        );
        assert_eq!(
            world.snapshot().ships[1].cargo_units,
            None,
            "nothing is carried back to the cheaper station"
        );
    }

    // LIN-025 reads each body's place: the shipped world gives one to every
    // body, and no two share it (they would be drawn on top of each other).
    #[test]
    fn test_v0_world_bodies_sit_at_distinct_places() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");
        assert_eq!(world.bodies[0].position, [0.0, 0.0]);
        assert_eq!(world.bodies[1].position, [40.0, 0.0]);
        for (index, body) in world.bodies.iter().enumerate() {
            for other in &world.bodies[index + 1..] {
                assert_ne!(body.position, other.position, "{} / {}", body.id, other.id);
            }
        }
    }

    // LIN-027 / LIN-029: a ship reports what it is doing by name, with its tick
    // counts in transit. LIN-044: it names the line it runs.
    #[test]
    fn test_snapshot_names_what_each_ship_is_doing() {
        use super::ShipActivity;
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        let idle = world.snapshot().ships.remove(0);
        assert_eq!(
            idle.activity,
            ShipActivity::Idle {
                body_name: "Earth".into()
            }
        );
        assert_eq!(idle.line_name, None);

        let line = world.lines[0].clone();
        world
            .assign_ship_to_line("ship1", &line.id)
            .expect("assign");
        let mut seen_loading = false;
        let mut seen_in_transit = false;
        for _ in 0..40 {
            world.advance_tick();
            let view = world.snapshot().ships.remove(0);
            assert_eq!(view.line_name.as_deref(), Some(line.name.as_str()));
            match (&view.ship.state, &view.activity) {
                (
                    ShipState::Loading { body_id, .. },
                    ShipActivity::Loading {
                        body_name,
                        route_name,
                    },
                ) if body_id == "earth-station" => {
                    assert_eq!(body_name, "Earth Space Station");
                    assert_eq!(route_name, "Station → Earth");
                    seen_loading = true;
                }
                (
                    ShipState::InTransit {
                        from_body_id,
                        progress_ticks: state_progress,
                        duration_ticks: state_duration,
                        ..
                    },
                    ShipActivity::InTransit {
                        from_name,
                        to_name,
                        progress_ticks,
                        duration_ticks,
                    },
                ) if from_body_id == "earth" => {
                    assert_eq!(from_name, "Earth");
                    assert_eq!(to_name, "Earth Space Station");
                    assert_eq!(
                        (progress_ticks, duration_ticks),
                        (state_progress, state_duration)
                    );
                    seen_in_transit = true;
                }
                (ShipState::Loading { .. }, ShipActivity::Loading { .. })
                | (ShipState::InTransit { .. }, ShipActivity::InTransit { .. })
                | (ShipState::IdleAtBody { .. }, ShipActivity::Idle { .. }) => {}
                (state, activity) => panic!("{state:?} reported as {activity:?}"),
            }
        }
        assert!(seen_loading && seen_in_transit);
    }

    // LIN-054 / LIN-028: a line card counts its legs and a line option names its line.
    #[test]
    fn test_snapshot_counts_legs_and_names_line_options() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");
        let snapshot = world.snapshot();
        assert_eq!(snapshot.lines[0].leg_count, 2);
        let option = &snapshot.ships[0].line_options[0];
        assert_eq!(option.line_name, world.lines[0].name);
    }

    // LIN-025: a ship that is not moving is where its body is.
    #[test]
    fn test_snapshot_places_an_idle_ship_on_its_body() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");
        let snapshot = world.snapshot();
        assert_eq!(snapshot.bodies[1].position, [40.0, 0.0]);
        assert_eq!(snapshot.ships[0].position, [0.0, 0.0]);
        assert_eq!(snapshot.ships[0].ship.leg_progress_percent, 0);
    }

    // LIN-025: through its cycle, a ship in transit is along its leg in
    // proportion to the ticks already travelled, and a loading ship is on its
    // body. LIN-026: in transit it reports that share in whole percent.
    #[test]
    fn test_snapshot_places_a_ship_through_its_cycle() {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        let line_id = world.lines[0].id.clone();
        world
            .assign_ship_to_line("ship1", &line_id)
            .expect("assign");
        let mut seen_mid_leg = false;
        let mut seen_loading_at_station = false;
        for _ in 0..40 {
            world.advance_tick();
            let view = world.snapshot().ships.remove(0);
            match &view.ship.state {
                ShipState::InTransit {
                    from_body_id,
                    progress_ticks,
                    duration_ticks,
                    ..
                } if from_body_id == "earth"
                    && *progress_ticks > 0
                    && progress_ticks < duration_ticks =>
                {
                    let share = f64::from(*progress_ticks) / f64::from(*duration_ticks);
                    assert!((view.position[0] - 40.0 * share).abs() < 1e-9);
                    assert_eq!(view.position[1], 0.0);
                    let percent = u32::from(view.ship.leg_progress_percent);
                    assert_eq!(percent, progress_ticks * 100 / duration_ticks);
                    seen_mid_leg = true;
                }
                ShipState::Loading { body_id, .. } if body_id == "earth-station" => {
                    assert_eq!(view.position, [40.0, 0.0]);
                    seen_loading_at_station = true;
                }
                _ => {}
            }
        }
        assert!(seen_mid_leg, "never part-way along the earth → station leg");
        assert!(seen_loading_at_station, "never loading at the station");
    }

    #[test]
    fn test_shb_054_a_new_game_holds_the_cost_of_the_cheapest_freighter() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");
        let balance = &world.config;
        let engine = balance.engines.iter().map(|e| e.build_cost).min();
        let freight = balance
            .payloads
            .iter()
            .filter(|p| p.payload_type == PayloadType::Freight)
            .map(|p| p.build_cost)
            .min();
        assert_eq!(
            world.credits.value(),
            engine.expect("an engine in the catalog")
                + freight.expect("a freight payload in the catalog")
        );
    }

    #[test]
    fn test_seed_baseline_ship_is_chemical_passenger() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");
        assert_eq!(world.ships[0].engine.engine_id, "chemical-mk1");
        assert_eq!(world.ships[0].payload.payload_id, "passenger-1");
    }

    // SHB-040: scrapping the last ship leaves an empty fleet — the snapshot
    // stays infallible (no panic) with empty ships + eligibilities.
    #[test]
    fn test_snapshot_with_empty_fleet_is_infallible() {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        world
            .scrap_ship("ship1")
            .expect("idle starter can be scrapped");
        let snapshot = world.snapshot();
        assert!(snapshot.ships.is_empty());
    }
}

#[cfg(test)]
mod save_tests {
    use super::{SavedGame, World, SAVE_VERSION};
    use crate::context::fleet::ShipState;

    const SEED: &str = include_str!("../../../../../assets/data/v0_world.json");

    /// A world as it comes back from the save file.
    fn through_the_file(world: &World) -> World {
        let json = serde_json::to_string(&world.to_save()).expect("a save serializes");
        let saved: SavedGame = serde_json::from_str(&json).expect("a save parses");
        World::from_save(saved).expect("a save of a valid world loads")
    }

    fn running_world() -> World {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        let line_id = world.lines[0].id.clone();
        world
            .assign_ship_to_line("ship1", &line_id)
            .expect("assign");
        for _ in 0..6 {
            world.advance_tick();
        }
        world
    }

    /// Why a tampered save is refused.
    fn refusal(tamper: impl FnOnce(&mut World)) -> String {
        let mut saved = running_world().to_save();
        tamper(&mut saved.world);
        format!(
            "{:#}",
            World::from_save(saved).expect_err("a tampered save is refused")
        )
    }

    // SAV-010 / SAV-020: what is loaded is what was saved — ships, credits, clock.
    #[test]
    fn test_a_saved_world_loads_back_identical() {
        let world = running_world();
        let saved = world.to_save();
        assert_eq!(saved.version, SAVE_VERSION);
        assert_eq!(saved.world.tick, 6);
        assert_eq!(through_the_file(&world).snapshot(), world.snapshot());
    }

    // SAV-015 / ENG-023: a loaded world goes on exactly as the saved one would have.
    #[test]
    fn test_a_loaded_world_progresses_like_the_saved_one() {
        let mut world = running_world();
        let mut loaded = through_the_file(&world);
        for _ in 0..40 {
            world.advance_tick();
            loaded.advance_tick();
            assert_eq!(loaded.snapshot(), world.snapshot());
        }
    }

    // SAV-011: a ship unassigned mid-leg still parks after a load.
    #[test]
    fn test_a_pending_unassignment_survives_the_save() {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        let line_id = world.lines[0].id.clone();
        world
            .assign_ship_to_line("ship1", &line_id)
            .expect("assign");
        while !matches!(world.ships[0].state, ShipState::InTransit { .. }) {
            world.advance_tick();
        }
        world.unassign_ship("ship1").expect("unassign in transit");
        assert!(world.to_save().world.unassign_pending.contains("ship1"));

        let mut loaded = through_the_file(&world);
        for _ in 0..40 {
            world.advance_tick();
            loaded.advance_tick();
        }
        assert!(loaded.ships[0].line_id().is_none(), "the ship parked");
        assert_eq!(loaded.snapshot(), world.snapshot());
    }

    // SAV-011: the id counter is saved, so a ship built after a load never
    // takes the id of one built before.
    #[test]
    fn test_the_ship_id_counter_survives_the_save() {
        let world = running_world();
        assert_eq!(world.to_save().world.next_ordinal, 2);
        assert_eq!(through_the_file(&world).to_save().world.next_ordinal, 2);
    }

    // SAV-023: a save that parses but does not hold a valid world is refused,
    // each for its own reason.
    #[test]
    fn test_a_save_holding_an_invalid_world_is_refused() {
        let reused = refusal(|world| world.next_ordinal = 1);
        assert!(reused.contains("numbers the next ship 1"), "{reused}");

        let exhausted = refusal(|world| world.next_ordinal = u32::MAX);
        assert!(exhausted.contains("numbers the next ship"), "{exhausted}");

        let stranger = refusal(|world| {
            world.unassign_pending.insert("ship9".into());
        });
        assert!(stranger.contains("parks unknown ship"), "{stranger}");

        let twin = refusal(|world| {
            let copy = world.ships[0].clone();
            world.ships.push(copy);
        });
        assert!(twin.contains("duplicate ship id"), "{twin}");
    }

    // SAV-023: each check on the saved world rejects for its own reason.
    #[test]
    fn test_each_check_on_a_saved_world_rejects() {
        type Tamper = Box<dyn FnOnce(&mut World)>;
        let cases: Vec<(&str, Tamper)> = vec![
            (
                "duplicate body id",
                Box::new(|world| world.bodies.push(world.bodies[0].clone())),
            ),
            (
                "duplicate route id",
                Box::new(|world| world.routes.push(world.routes[0].clone())),
            ),
            (
                "duplicate line id",
                Box::new(|world| world.lines.push(world.lines[0].clone())),
            ),
            (
                "must have a positive duration",
                Box::new(|world| world.routes[0].duration_ticks = 0),
            ),
            (
                "references unknown from body",
                Box::new(|world| world.routes[0].from_body_id = "mars".into()),
            ),
            (
                "references unknown to body",
                Box::new(|world| world.routes[0].to_body_id = "mars".into()),
            ),
            (
                "references unknown engine",
                Box::new(|world| world.ships[0].engine.engine_id = "warp".into()),
            ),
            (
                "references unknown payload",
                Box::new(|world| world.ships[0].payload.payload_id = "ark".into()),
            ),
            (
                "references unknown body",
                Box::new(|world| {
                    world.ships[0].state = ShipState::IdleAtBody {
                        body_id: "mars".into(),
                    }
                }),
            ),
            (
                "where ships are delivered",
                Box::new(|world| world.bodies.retain(|body| body.id != "earth-station")),
            ),
            (
                "where ships are delivered",
                Box::new(|world| world.bodies.retain(|body| body.id != "earth")),
            ),
            (
                "references unknown route",
                Box::new(|world| {
                    world.ships[0].state = ShipState::Loading {
                        line_id: world.lines[0].id.clone(),
                        route_id: "nowhere".into(),
                        body_id: "earth".into(),
                        dwell_ticks: 0,
                    }
                }),
            ),
            (
                "references unknown line",
                Box::new(|world| {
                    world.ships[0].state = ShipState::Loading {
                        line_id: "ghost-line".into(),
                        route_id: world.routes[0].id.clone(),
                        body_id: "earth".into(),
                        dwell_ticks: 0,
                    }
                }),
            ),
            (
                "progress exceeds duration",
                Box::new(|world| {
                    world.ships[0].state = ShipState::InTransit {
                        line_id: world.lines[0].id.clone(),
                        route_id: world.routes[0].id.clone(),
                        from_body_id: "earth".into(),
                        to_body_id: "earth-station".into(),
                        progress_ticks: 9,
                        duration_ticks: 3,
                    }
                }),
            ),
        ];
        for (reason, tamper) in cases {
            let refused = refusal(tamper);
            assert!(
                refused.contains(reason),
                "expected {reason:?}, got {refused:?}"
            );
        }
    }

    // SAV-011: after a load, a ship built takes a number no ship ever had —
    // even one scrapped before the save.
    #[test]
    fn test_a_ship_built_after_a_load_never_reuses_a_scrapped_id() {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        world.credits = super::Credits::new(10_000_000);
        world
            .build_ship("chemical-mk1", "passenger-1")
            .expect("ship2");
        world
            .build_ship("chemical-mk1", "passenger-1")
            .expect("ship3");
        world.scrap_ship("ship3").expect("scrap ship3");

        let mut loaded = through_the_file(&world);
        loaded
            .build_ship("chemical-mk1", "passenger-1")
            .expect("a new ship");

        let ids: Vec<&str> = loaded.ships.iter().map(|ship| ship.id.as_str()).collect();
        assert_eq!(ids, vec!["ship1", "ship2", "ship4"]);
    }

    // SAV-023: a counter below a ship already built is refused even when the
    // very next id is free.
    #[test]
    fn test_a_counter_below_a_built_ship_is_refused() {
        let gap = refusal(|world| {
            let mut later = world.ships[0].clone();
            later.id = "ship4".into();
            later.state = ShipState::IdleAtBody {
                body_id: "earth".into(),
            };
            world.ships.push(later);
            world.next_ordinal = 2;
        });
        assert!(gap.contains("ship4 already built"), "{gap}");
    }
}

#[cfg(test)]
mod market_tests {
    use super::{Credits, Flow, ShipState, World};
    use crate::context::economy::Trend;

    const SEED: &str = include_str!("../../../../../assets/data/v0_world.json");

    /// The starting world with its ship refitted as a 10-unit freighter and
    /// put on the shuttle line.
    fn freighter_world() -> World {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        world.ships[0].payload.payload_id = "freight-1".into();
        let line_id = world.lines[0].id.clone();
        world
            .assign_ship_to_line("ship1", &line_id)
            .expect("assign");
        world
    }

    fn stock(world: &World, body_id: &str) -> u32 {
        world
            .markets
            .iter()
            .find(|market| market.body_id == body_id)
            .expect("the body trades")
            .stock
    }

    /// Advance until the ship arrives somewhere, and say where.
    fn run_to_next_arrival(world: &mut World) -> String {
        let mut was_in_transit = false;
        for _ in 0..60 {
            world.advance_tick();
            match &world.ships[0].state {
                ShipState::InTransit { .. } => was_in_transit = true,
                ShipState::Loading { body_id, .. } | ShipState::IdleAtBody { body_id }
                    if was_in_transit =>
                {
                    return body_id.clone()
                }
                _ => {}
            }
        }
        panic!("the ship never arrived");
    }

    // MKT-010: the starting world has a market at each of its three bodies.
    #[test]
    fn test_the_starting_world_trades_at_its_three_bodies() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");
        let market = world.snapshot().market;
        assert_eq!(market.resource_name, "water ice");
        let rows: Vec<_> = market
            .rows
            .iter()
            .map(|row| {
                (
                    row.body_name.as_str(),
                    row.flow,
                    row.stock,
                    row.price.value(),
                )
            })
            .collect();
        assert_eq!(
            rows,
            vec![
                ("Earth", Flow::Produces { per_tick: 4 }, 1200, 25),
                ("Earth Space Station", Flow::Uses { per_tick: 3 }, 60, 400),
                ("Moon", Flow::Uses { per_tick: 2 }, 40, 400),
            ]
        );
        assert_eq!(market.last_delivery, None);
    }

    // MKT-011 / MKT-023: each tick the source fills, the sink empties, and the
    // price is reported moving against the stock.
    #[test]
    fn test_each_tick_bodies_make_and_use_the_resource() {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        world.markets[1].stock = 200;
        world.advance_tick();
        assert_eq!(stock(&world, "earth"), 1204);
        assert_eq!(stock(&world, "earth-station"), 197);
        let rows = world.snapshot().market.rows;
        assert_eq!(
            rows[0].trend,
            Trend::Down,
            "more ice at Earth: 25 became 24"
        );
        assert_eq!(
            rows[1].trend,
            Trend::Up,
            "less at the station: 150 became 152"
        );

        world.markets[0].flow_per_tick = 0;
        world.advance_tick();
        assert_eq!(world.snapshot().market.rows[0].trend, Trend::Steady);
    }

    // MKT-030 / MKT-033 / MKT-034: a freighter loads at the cheap end, unloads
    // at the dear end, and earns the price difference on every unit.
    #[test]
    fn test_a_freighter_moves_stock_and_earns_the_price_difference() {
        let mut world = freighter_world();
        let before = world.credits;

        // Departure: 10 units leave Earth at Earth's price.
        while !matches!(world.ships[0].state, ShipState::InTransit { .. }) {
            world.advance_tick();
        }
        let view = world.snapshot();
        assert_eq!(view.ships[0].cargo_units, Some(10));
        let ticks_so_far = world.tick as u32;
        // MKT-037: the body made its flow before the freighter loaded, and the
        // price kept is that of the stock just before the units left (MKT-032).
        assert_eq!(
            world.cargo["ship1"].unit_cost.value(),
            i64::from(30_000 / (1200 + 4 * ticks_so_far))
        );
        assert_eq!(stock(&world, "earth"), 1200 + 4 * ticks_so_far - 10);

        let sink_before = stock(&world, "earth-station");
        let credits_at_departure = world.credits;
        let tick_at_departure = world.tick;
        let arrived_at = run_to_next_arrival(&mut world);
        assert_eq!(arrived_at, "earth-station");
        let ticks_in_transit = (world.tick - tick_at_departure) as u32;

        let delivery = world
            .snapshot()
            .market
            .last_delivery
            .expect("a delivery was made");
        assert_eq!(delivery.ship_name, "Ship 1");
        assert_eq!(delivery.body_name, "Earth Space Station");
        assert_eq!(delivery.units, 10);
        assert_eq!(
            delivery.sold_at.value(),
            400,
            "the station is at its ceiling"
        );
        assert_eq!(
            delivery.earned.value(),
            (delivery.sold_at.value() - delivery.bought_at.value()) * 10
        );
        assert!(delivery.bought_at.value() < 30, "Earth is cheap");
        assert_eq!(
            world.snapshot().ships[0].cargo_units,
            None,
            "the hold is empty"
        );
        // The station used 3 a tick meanwhile, then received the 10 units.
        assert_eq!(
            stock(&world, "earth-station"),
            sink_before - 3 * ticks_in_transit + 10
        );
        // In transit the ship pays its maintenance each tick (25 for these
        // blocks) and is credited the delivery: nothing else moves the credits.
        assert_eq!(
            world.credits.value() - credits_at_departure.value(),
            delivery.earned.value() - 25 * i64::from(ticks_in_transit)
        );
        assert!(
            before.value() > credits_at_departure.value(),
            "fuel was paid at departure"
        );
    }

    // MKT-034: a freighter earns no fare; a passenger ship still earns its fare.
    #[test]
    fn test_freight_earns_the_margin_and_passengers_keep_the_fare() {
        let mut passenger = World::from_seed_json(SEED).expect("seed world should be valid");
        let line_id = passenger.lines[0].id.clone();
        passenger
            .assign_ship_to_line("ship1", &line_id)
            .expect("assign");
        let mut freighter = freighter_world();

        run_to_next_arrival(&mut passenger);
        run_to_next_arrival(&mut freighter);

        // Same ship, same costs: the two differ only by what the arrival paid.
        let fare = 1000;
        let margin = freighter
            .snapshot()
            .market
            .last_delivery
            .expect("delivered")
            .earned
            .value();
        assert_eq!(
            freighter.credits.value() - passenger.credits.value(),
            margin - fare
        );
        assert_eq!(passenger.snapshot().market.last_delivery, None);
    }

    // MKT-030: on a leg where the resource is not dearer at the destination,
    // the freighter leaves empty and its arrival pays nothing.
    #[test]
    fn test_a_freighter_travels_empty_when_the_leg_does_not_pay() {
        let mut world = freighter_world();
        run_to_next_arrival(&mut world);
        let after_first = world.credits;
        let first = world.snapshot().market.last_delivery;

        // Back toward Earth: the station is dearer than Earth, so nothing is loaded.
        while !matches!(world.ships[0].state, ShipState::InTransit { .. }) {
            world.advance_tick();
        }
        assert_eq!(world.snapshot().ships[0].cargo_units, None);
        let arrived_at = run_to_next_arrival(&mut world);
        assert_eq!(arrived_at, "earth");

        assert_eq!(
            world.snapshot().market.last_delivery,
            first,
            "no new delivery"
        );
        assert!(
            world.credits.value() < after_first.value(),
            "only costs since"
        );
    }

    // MKT-020: enough deliveries bring the dear price down — the market answers.
    #[test]
    fn test_deliveries_bring_the_price_down_at_the_destination() {
        let mut world = freighter_world();
        // A 60-unit hold on an engine strong enough to keep the trip short:
        // it brings more than the station uses meanwhile.
        world.ships[0].payload.payload_id = "freight-3".into();
        world.ships[0].engine.engine_id = "plasma-mk1".into();
        let dear = world.snapshot().market.rows[1].price.value();
        for _ in 0..6 {
            run_to_next_arrival(&mut world);
        }
        let now = world.snapshot().market.rows[1].price.value();
        assert!(now < dear, "from {dear} to {now}");
    }

    // MKT-037 / MKT-032: two freighters leaving in one tick load in fleet
    // order, and the second pays the price the first one's loading left.
    #[test]
    fn test_freighters_leaving_together_load_in_fleet_order() {
        let mut world = two_freighters();
        world.markets[0].stock = 310;
        world.markets[0].flow_per_tick = 0;

        while !matches!(world.ships[0].state, ShipState::InTransit { .. }) {
            world.advance_tick();
        }

        // 310 units price at 96; after 10 leave, 300 price at 100.
        assert_eq!(world.cargo["ship1"].unit_cost.value(), 96);
        assert_eq!(world.cargo["ship2"].unit_cost.value(), 100);
        assert_eq!(stock(&world, "earth"), 290);
    }

    /// A freighter world with a second identical freighter, both on the line.
    fn two_freighters() -> World {
        let mut world = freighter_world();
        let mut second = world.ships[0].clone();
        second.id = "ship2".into();
        second.name = "Ship 2".into();
        world.ships.push(second);
        world
    }

    // MKT-037 / MKT-034 / MKT-041: two freighters arriving in one tick unload
    // in fleet order; each sells at the price before its own units are added,
    // and the latest delivery is the last one.
    #[test]
    fn test_freighters_arriving_together_unload_in_fleet_order() {
        let mut world = two_freighters();
        world.markets[0].stock = 310;
        world.markets[0].flow_per_tick = 0;
        world.markets[1].stock = 200;
        world.markets[1].flow_per_tick = 0;

        run_to_next_arrival(&mut world);

        // 200 units price at 150: Ship 1 sold there. Its 10 units make 210,
        // priced at 142: Ship 2 sold there — not at 136, the price after its own.
        let latest = world.snapshot().market.last_delivery.expect("delivered");
        assert_eq!(latest.ship_name, "Ship 2");
        assert_eq!(latest.sold_at.value(), 142);
        assert_eq!(latest.bought_at.value(), 100);
        assert_eq!(latest.earned.value(), 420);
        assert_eq!(stock(&world, "earth-station"), 220);
    }

    // MKT-035 / MKT-012: when the price fell below the loaded price during the
    // leg, the delivery is credited nothing — and what a full body cannot take is lost.
    #[test]
    fn test_a_delivery_into_a_glut_earns_nothing_and_overflows() {
        let mut world = freighter_world();
        while !matches!(world.ships[0].state, ShipState::InTransit { .. }) {
            world.advance_tick();
        }
        world.markets[1].stock = 1995;
        world.markets[1].flow_per_tick = 0;
        let credits_before = world.credits;
        let tick_before = world.tick;

        run_to_next_arrival(&mut world);

        let delivery = world.snapshot().market.last_delivery.expect("delivered");
        assert_eq!(delivery.units, 10, "every unit carried is reported");
        assert_eq!(delivery.sold_at.value(), 20);
        assert_eq!(delivery.earned.value(), 0);
        assert_eq!(stock(&world, "earth-station"), 2000, "the excess is lost");
        let ticks = (world.tick - tick_before) as i64;
        assert_eq!(world.credits.value(), credits_before.value() - 25 * ticks);
    }

    // MKT-036: a freighter unassigned mid-leg still unloads and is credited, then parks.
    #[test]
    fn test_a_freighter_unassigned_mid_leg_still_delivers() {
        let mut world = freighter_world();
        while !matches!(world.ships[0].state, ShipState::InTransit { .. }) {
            world.advance_tick();
        }
        world.unassign_ship("ship1").expect("unassign in transit");

        run_to_next_arrival(&mut world);

        assert!(matches!(world.ships[0].state, ShipState::IdleAtBody { .. }));
        let delivery = world.snapshot().market.last_delivery.expect("delivered");
        assert_eq!(delivery.units, 10);
        assert!(delivery.earned.value() > 0);
        assert_eq!(world.snapshot().ships[0].cargo_units, None);
    }

    // MKT-030: equal prices do not pay, and neither does a stop that trades nothing.
    #[test]
    fn test_a_freighter_leaves_empty_when_prices_are_equal_or_a_stop_trades_nothing() {
        let mut level = freighter_world();
        for market in &mut level.markets {
            market.stock = 300;
            market.flow_per_tick = 0;
        }
        while !matches!(level.ships[0].state, ShipState::InTransit { .. }) {
            level.advance_tick();
        }
        assert_eq!(level.snapshot().ships[0].cargo_units, None);
        assert_eq!(stock(&level, "earth"), 300);

        let mut one_sided = freighter_world();
        one_sided
            .markets
            .retain(|market| market.body_id != "earth-station");
        while !matches!(one_sided.ships[0].state, ShipState::InTransit { .. }) {
            one_sided.advance_tick();
        }
        assert_eq!(one_sided.snapshot().ships[0].cargo_units, None);
    }

    // MKT-023 / SAV-011: a price on the move is reported the same after a load.
    #[test]
    fn test_a_moving_price_is_reported_the_same_after_a_load() {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        world.markets[1].stock = 200;
        world.advance_tick();
        assert_eq!(world.snapshot().market.rows[1].trend, Trend::Up);

        let json = serde_json::to_string(&world.to_save()).expect("serializes");
        let loaded = World::from_save(serde_json::from_str(&json).expect("parses")).expect("loads");
        assert_eq!(loaded.snapshot().market.rows[1].trend, Trend::Up);
    }

    // MKT-014: a game does not start on figures the price rule cannot work with.
    #[test]
    fn test_incoherent_market_figures_are_refused() {
        let coherent = World::from_seed_json(SEED).expect("seed world should be valid");
        assert!(coherent.validate().is_ok());
        let breakers: Vec<fn(&mut World)> = vec![
            |world| world.config.market.target_stock = 0,
            |world| world.config.market.max_stock = 0,
            |world| world.config.market.min_price = -1,
            |world| world.config.market.min_price = world.config.market.max_price + 1,
        ];
        for breaker in breakers {
            let mut world = coherent.clone();
            // Keep the stocks legal so only the figures are at fault.
            for market in &mut world.markets {
                market.stock = 0;
            }
            breaker(&mut world);
            let refused = format!("{:#}", world.validate().expect_err("refused"));
            assert!(
                refused.contains("market figures are incoherent"),
                "{refused}"
            );
        }
    }

    // MKT-013: units held by a passenger ship, or bound for a body that does
    // not trade, are refused — at the start of a game as on a load.
    #[test]
    fn test_a_hold_needs_a_freighter_bound_for_a_market() {
        let hold = crate::context::economy::Cargo {
            units: 1,
            unit_cost: Credits::new(1),
        };
        let mut in_transit = freighter_world();
        while !matches!(in_transit.ships[0].state, ShipState::InTransit { .. }) {
            in_transit.advance_tick();
        }
        assert!(in_transit.validate().is_ok(), "a real hold is fine");

        let mut passenger = in_transit.clone();
        passenger.ships[0].payload.payload_id = "passenger-1".into();
        let refused = format!("{:#}", passenger.validate().expect_err("refused"));
        assert!(
            refused.contains("is not a freighter in transit to a market"),
            "{refused}"
        );

        let mut overloaded = in_transit.clone();
        overloaded.cargo.insert(
            "ship1".into(),
            crate::context::economy::Cargo {
                units: 11,
                unit_cost: Credits::new(1),
            },
        );
        let refused = format!("{:#}", overloaded.validate().expect_err("refused"));
        assert!(
            refused.contains("holds more units than its payload takes"),
            "{refused}"
        );

        let mut nowhere = in_transit.clone();
        nowhere
            .markets
            .retain(|market| market.body_id != "earth-station");
        nowhere.cargo.insert("ship1".into(), hold);
        let refused = format!("{:#}", nowhere.validate().expect_err("refused"));
        assert!(
            refused.contains("is not a freighter in transit to a market"),
            "{refused}"
        );
    }

    // SAV-011: cargo in a hold and the latest delivery survive a save.
    #[test]
    fn test_cargo_and_the_latest_delivery_survive_a_save() {
        let mut world = freighter_world();
        // One full delivery, then on to the next leg that pays, saved mid-leg
        // with units in the hold.
        run_to_next_arrival(&mut world);
        run_to_next_arrival(&mut world);
        while world.snapshot().ships[0].cargo_units.is_none() {
            world.advance_tick();
        }
        let json = serde_json::to_string(&world.to_save()).expect("serializes");
        let mut loaded =
            World::from_save(serde_json::from_str(&json).expect("parses")).expect("loads");
        assert_eq!(loaded.snapshot().ships[0].cargo_units, Some(10));
        assert_eq!(loaded.snapshot().market, world.snapshot().market);
        // SAV-015: the loaded game delivers exactly as the saved one would have.
        run_to_next_arrival(&mut world);
        run_to_next_arrival(&mut loaded);
        assert_eq!(loaded.snapshot(), world.snapshot());

        let mut tampered = world.to_save();
        tampered.world.cargo.insert(
            "ship9".into(),
            crate::context::economy::Cargo {
                units: 1,
                unit_cost: Credits::new(1),
            },
        );
        let refused = format!("{:#}", World::from_save(tampered).expect_err("refused"));
        assert!(
            refused.contains("is not a freighter in transit to a market"),
            "{refused}"
        );

        // A hold on a ship that is not in transit is refused too.
        let mut parked = World::from_seed_json(SEED).expect("valid").to_save();
        parked.world.ships[0].payload.payload_id = "freight-1".into();
        parked.world.cargo.insert(
            "ship1".into(),
            crate::context::economy::Cargo {
                units: 1,
                unit_cost: Credits::new(1),
            },
        );
        let refused = format!("{:#}", World::from_save(parked).expect_err("refused"));
        assert!(
            refused.contains("is not a freighter in transit to a market"),
            "{refused}"
        );
    }

    // MKT-013: a market at a body that does not exist, or a second one at the
    // same body, is refused when the world is checked.
    #[test]
    fn test_a_market_needs_one_known_body() {
        let mut saved = World::from_seed_json(SEED).expect("valid").to_save();
        saved.world.markets[0].body_id = "mars".into();
        let refused = format!("{:#}", World::from_save(saved).expect_err("refused"));
        assert!(
            refused.contains("market references unknown body"),
            "{refused}"
        );

        let mut saved = World::from_seed_json(SEED).expect("valid").to_save();
        let twin = saved.world.markets[0].clone();
        saved.world.markets.push(twin);
        let refused = format!("{:#}", World::from_save(saved).expect_err("refused"));
        assert!(refused.contains("duplicate market"), "{refused}");

        let mut saved = World::from_seed_json(SEED).expect("valid").to_save();
        saved.world.markets[0].stock = 2001;
        let refused = format!("{:#}", World::from_save(saved).expect_err("refused"));
        assert!(refused.contains("holds more than a body can"), "{refused}");
    }
}
