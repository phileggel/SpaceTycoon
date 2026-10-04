use std::collections::BTreeSet;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::context::cartography::{Body, Route};
use crate::context::economy::Credits;
use crate::context::fleet::{
    engine_fuel, engine_maintenance, load_balance, payload_maintenance, payload_revenue, speed,
    transit_ticks, BalanceConfig, BuildBlocker, BuildPreview, EngineSpec, FleetError, PayloadSpec,
    Ship, ShipEngine, ShipPayload, ShipState, ShipView, Tier,
};
use crate::context::logistics::{EligibilityBlocker, Line, LineEligibility, LogisticsError};

/// The body a freshly built ship is placed at (SHB-015).
const HOME_BODY_ID: &str = "earth";

/// Rank of a route `min_tier` string in the low→high ladder, or `None` for an
/// unknown tier (turned into a load-time diagnostic by `validate`).
fn tier_rank_of(min_tier: &str) -> Option<u8> {
    Tier::from_label(min_tier).map(Tier::rank)
}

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
pub const SAVE_VERSION: u32 = 1;

/// A saved game (SAV-010): the world and the format it was written in.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct SavedGame {
    pub version: u32,
    pub world: World,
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
    pub bodies: Vec<Body>,
    pub routes: Vec<Route>,
    pub ships: Vec<FleetShip>,
    pub lines: Vec<LineCard>,
    pub engine_catalog: Vec<EngineSpec>,
    pub payload_catalog: Vec<PayloadSpec>,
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

    /// The tier a ship's engine qualifies it for (SHB-013).
    fn ship_tier(&self, ship: &Ship) -> Tier {
        self.config
            .engine(&ship.engine.engine_id)
            .expect("ship engine validated at boot")
            .tier
    }

    /// `(power, size)` of the ship at `index` — the inputs to speed and the
    /// operating economy. Both resolved from the catalog.
    fn ship_power_size(&self, index: usize) -> (u32, u32) {
        let ship = &self.ships[index];
        let power = self
            .config
            .engine(&ship.engine.engine_id)
            .expect("ship engine validated at boot")
            .power;
        let size = self
            .config
            .payload(&ship.payload.payload_id)
            .expect("ship payload validated at boot")
            .size;
        (power, size)
    }

    /// Assign a ship to a line (LIN-010/011). Rejection precedence: tier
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

        // Tier (LIN-012): the ship's engine tier must satisfy the line.
        let required_tier = line.required_tier(&self.routes);
        let required_rank = tier_rank_of(required_tier).expect("route tier validated at boot");
        let ship_tier = self.ship_tier(ship);
        if ship_tier.rank() < required_rank {
            return Err(LogisticsError::TierTooLow {
                ship_class: ship_tier.label().to_string(),
                required_tier: required_tier.to_string(),
            });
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

        if !self.ships[index].can_unassign() {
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
    /// unaffordable), and spawn the ship idle at Earth.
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

        self.credits = self.credits.spend(Credits::new(cost));
        let ordinal = self.next_ordinal;
        self.next_ordinal += 1;
        self.ships.push(Ship::assemble(
            format!("ship{ordinal}"),
            format!("Ship {ordinal}"),
            engine_id.to_string(),
            payload_id.to_string(),
            HOME_BODY_ID.to_string(),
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

        // Pass 0 — operating costs + ageing for every ship, every tick, idle
        // or moving (SHB-030/032/034/035). Maintenance may push credits below
        // zero (SHB-036).
        for index in 0..self.ships.len() {
            let (power, size) = self.ship_power_size(index);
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

            let size = self.ship_power_size(index).1;
            self.credits = self
                .credits
                .add(Credits::new(payload_revenue(size, &self.config.economy)));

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

            let route = self
                .routes
                .iter()
                .find(|route| route.id == route_id)
                .expect("Loading ship references a route validated at boot");
            let to_body_id = route.to_body_id.clone();
            let base_travel = route.duration_ticks;
            let (power, size) = self.ship_power_size(index);
            self.credits = self
                .credits
                .spend(Credits::new(engine_fuel(power, &self.config.economy)));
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
            bodies: self.bodies.clone(),
            routes: self.routes.clone(),
            ships: self
                .ships
                .iter()
                .map(|ship| FleetShip {
                    ship: self.resolve_ship(ship),
                    position: self.ship_position(ship),
                    activity: self.ship_activity(ship),
                    line_name: ship.line_id().map(|line_id| self.line_name(line_id)),
                    line_options: self.line_options_for(ship),
                })
                .collect(),
            lines: self
                .lines
                .iter()
                .map(|line| LineCard {
                    line: line.clone(),
                    leg_count: u32::try_from(line.route_ids.len()).unwrap_or(u32::MAX),
                    ship_names: self.ships_running(line),
                })
                .collect(),
            engine_catalog: self.config.engines.clone(),
            payload_catalog: self.config.payloads.clone(),
        }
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
    fn resolve_ship(&self, ship: &Ship) -> ShipView {
        let engine = self
            .config
            .engine(&ship.engine.engine_id)
            .expect("ship engine validated at boot");
        let payload = self
            .config
            .payload(&ship.payload.payload_id)
            .expect("ship payload validated at boot");
        ShipView {
            id: ship.id.clone(),
            name: ship.name.clone(),
            engine: ShipEngine::resolve(engine, ship.engine.age),
            payload: ShipPayload::resolve(payload, ship.payload.age),
            state: ship.state.clone(),
            line_id: ship.line_id().map(str::to_string),
            can_scrap: ship.can_scrap(),
            can_unassign: ship.can_unassign(),
            leg_progress_percent: ship.leg_progress_percent(),
        }
    }

    /// Why a ship idle at `body_id` cannot take `line`: tier first, then
    /// location (LIN-012, LIN-014).
    fn line_blocker_for(
        &self,
        ship: &Ship,
        body_id: &str,
        line: &Line,
    ) -> Option<EligibilityBlocker> {
        let required_tier = line.required_tier(&self.routes);
        let required_rank = tier_rank_of(required_tier).expect("route tier validated at boot");
        let ship_tier = self.ship_tier(ship);
        if ship_tier.rank() < required_rank {
            return Some(EligibilityBlocker::TierTooLow {
                ship_class: ship_tier.label().to_string(),
                required_tier: required_tier.to_string(),
            });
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

        for route in &self.routes {
            if route.duration_ticks == 0 {
                bail!("route {} must have a positive duration", route.id);
            }
            if tier_rank_of(&route.min_tier).is_none() {
                bail!(
                    "route {} declares unknown min_tier '{}'",
                    route.id,
                    route.min_tier
                );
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
        { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 3, "min_tier": "ferry" },
        { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 3, "min_tier": "ferry" }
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
        { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 3, "min_tier": "ferry" },
        { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 3, "min_tier": "ferry" }
      ],
      "ships": [
        { "id": "ship1", "name": "Ship 1", "engine": { "engine_id": "chemical-mk1", "age": 0 }, "payload": { "payload_id": "passenger-1", "age": 0 }, "state": { "kind": "IdleAtBody", "body_id": "earth-station" } }
      ],
      "lines": [
        { "id": "ferry-line", "name": "Ferry Line", "route_ids": ["earth-to-station", "station-to-earth"] }
      ]
    }"#;

    // A lunar-tier line: the ferry-tier baseline engine cannot fly it (LIN-012).
    const SEED_LOW_TIER_SHIP: &str = r#"{
      "tick": 0,
      "credits": 0,
      "bodies": [
        { "id": "earth", "name": "Earth", "position": [0, 0] },
        { "id": "earth-station", "name": "Earth Space Station", "position": [40, 0] }
      ],
      "routes": [
        { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 3, "min_tier": "lunar" },
        { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 3, "min_tier": "lunar" }
      ],
      "ships": [
        { "id": "ship1", "name": "Ship 1", "engine": { "engine_id": "chemical-mk1", "age": 0 }, "payload": { "payload_id": "passenger-1", "age": 0 }, "state": { "kind": "IdleAtBody", "body_id": "earth" } }
      ],
      "lines": [
        { "id": "lunar-line", "name": "Lunar Line", "route_ids": ["earth-to-station", "station-to-earth"] }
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
    fn test_assign_ship_to_line_tier_too_low_is_rejected() {
        let mut world = World::from_seed_json(SEED_LOW_TIER_SHIP).expect("seed must load");
        let err = world
            .assign_ship_to_line("ship1", "lunar-line")
            .expect_err("ferry engine cannot fly a lunar-tier line");
        assert!(
            matches!(
                err,
                LogisticsError::TierTooLow { ref ship_class, ref required_tier }
                if ship_class == "ferry" && required_tier == "lunar"
            ),
            "expected TierTooLow{{ferry, lunar}}, got: {err:?}"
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
            { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 3, "min_tier": "ferry" },
            { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 3, "min_tier": "ferry" }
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
        assert_eq!(snapshot.engine_catalog.len(), 3);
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
    fn test_snapshot_line_option_tier_too_low_has_tier_blocker() {
        let world = World::from_seed_json(SEED_LOW_TIER_SHIP).expect("seed must load");
        let snapshot = world.snapshot();
        let option = option_for(&snapshot.ships[0], "lunar-line");
        assert!(!option.eligible);
        assert!(
            matches!(
                option.blocker,
                Some(EligibilityBlocker::TierTooLow { ref ship_class, ref required_tier })
                if ship_class == "ferry" && required_tier == "lunar"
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
            { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth", "to_body_id": "earth-station", "duration_ticks": 3, "min_tier": "ferry" }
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
            { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth", "to_body_id": "earth-station", "duration_ticks": 3, "min_tier": "ferry" }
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
            { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 3, "min_tier": "ferry" },
            { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 3, "min_tier": "ferry" }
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
            { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth", "to_body_id": "earth-station", "duration_ticks": 3, "min_tier": "ferry" },
            { "id": "moon-to-earth",     "name": "Moon -> Earth",    "from_body_id": "moon",  "to_body_id": "earth",         "duration_ticks": 3, "min_tier": "ferry" }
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
        { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 3, "min_tier": "ferry" },
        { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 3, "min_tier": "ferry" }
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

    // SHB-010/011/015: build debits the combined cost and spawns idle at Earth.
    #[test]
    fn test_build_ship_debits_cost_and_spawns_idle_at_earth() {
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
        assert!(world.snapshot().ships[0].ship.can_unassign);
        assert!(world.unassign_ship("ship1").is_ok());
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
    use super::{Credits, ShipState, World};

    // The real shipped seed. Guards `assets/data/v0_world.json` against
    // malformed reference data.
    const SEED: &str = include_str!("../../../../assets/data/v0_world.json");

    #[test]
    fn test_world_from_seed_json_loads_v0_world() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");
        assert_eq!(world.tick, 0);
        assert_eq!(world.bodies.len(), 2);
        assert_eq!(world.routes.len(), 2);
        assert_eq!(world.ships.len(), 1);
        assert_eq!(world.lines.len(), 1);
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
                    assert_eq!(route_name, "Station -> Earth");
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
    fn test_credits_start_at_zero_in_seed_world() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");
        assert_eq!(world.credits, Credits::zero());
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

    const SEED: &str = include_str!("../../../../assets/data/v0_world.json");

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
                "unknown min_tier",
                Box::new(|world| world.routes[0].min_tier = "warp".into()),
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
