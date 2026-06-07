use std::collections::HashSet;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::context::cartography::{Body, Route};
use crate::context::economy::{Credits, JOURNEY_REWARD};
use crate::context::logistics::{EligibilityBlocker, Line, LineEligibility, LogisticsError};

/// Capability tiers, ordered low → high.
/// A ship of tier N can use any route whose `min_tier` rank ≤ N.
const TIERS: &[&str] = &["ferry", "lunar", "planetar", "system", "intergalactic"];

fn tier_rank(tier: &str) -> Option<u8> {
    TIERS
        .iter()
        .position(|candidate| *candidate == tier)
        .map(|rank| rank as u8)
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct Ship {
    pub id: String,
    pub name: String,
    pub class: String,
    pub state: ShipState,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(tag = "kind")]
pub enum ShipState {
    IdleAtBody {
        body_id: String,
    },
    Loading {
        line_id: String,
        route_id: String,
        body_id: String,
    },
    InTransit {
        line_id: String,
        route_id: String,
        from_body_id: String,
        to_body_id: String,
        progress_ticks: u32,
        duration_ticks: u32,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct World {
    pub tick: u64,
    pub credits: Credits,
    pub bodies: Vec<Body>,
    pub routes: Vec<Route>,
    pub ships: Vec<Ship>,
    pub lines: Vec<Line>,
    /// Ids of ships unassigned mid-transit: each finishes its current leg,
    /// earns the arrival reward, then parks idle (LIN-041). Runtime-only —
    /// never seeded or sent over the wire. A future full-`World` save would
    /// drop this in-flight set; acceptable in V0 (no full-`World` persistence
    /// yet) — tracked in docs/techdebt.md.
    #[serde(skip)]
    unassign_pending: HashSet<String>,
}

/// World plus precomputed per-line eligibility for a single ship.
/// V0 hardcodes `ship1`; expands to per-ship eligibility when fleet
/// management lands. Eligibility/blocker types live in the `logistics` BC.
/// Read-only projection — serialized to the FE, never deserialized — so it
/// derives `Serialize` (+ `specta::Type`) but not `Deserialize`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, specta::Type)]
pub struct WorldSnapshot {
    pub tick: u64,
    pub credits: Credits,
    pub bodies: Vec<Body>,
    pub routes: Vec<Route>,
    pub ships: Vec<Ship>,
    pub lines: Vec<Line>,
    pub line_eligibilities: Vec<LineEligibility>,
}

impl World {
    pub fn from_seed_json(seed: &str) -> Result<Self> {
        let world: Self = serde_json::from_str(seed).context("parsing V0 world seed JSON")?;
        // No `.context(...)` wrap: `validate` already yields a specific
        // diagnostic (which line failed and why) that callers assert on.
        world.validate()?;
        Ok(world)
    }

    /// Assign a ship to a line; it begins shuttling the cycle from its
    /// current stop (LIN-010/011). Rejection precedence: tier (LIN-012) →
    /// busy (LIN-013) → not-at-a-stop (LIN-014), plus unknown-id lookups.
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

        // Tier (LIN-012): the ship must satisfy the line's required tier.
        let required_tier = line.required_tier(&self.routes);
        let ship_rank = tier_rank(&ship.class).expect("ship class validated at boot");
        let required_rank = tier_rank(required_tier).expect("route tier validated at boot");
        if ship_rank < required_rank {
            return Err(LogisticsError::TierTooLow {
                ship_class: ship.class.clone(),
                required_tier: required_tier.to_string(),
            });
        }

        // Busy (LIN-013): only an idle ship can be assigned.
        let body_id = match &ship.state {
            ShipState::IdleAtBody { body_id } => body_id.clone(),
            _ => return Err(LogisticsError::ShipBusy),
        };

        // Location (LIN-014): the ship's body must be a stop on the line,
        // i.e. have an outgoing leg.
        let route_id = self.outgoing_leg(&line, &body_id).ok_or_else(|| {
            LogisticsError::ShipNotAtLineStop {
                ship_body_id: body_id.clone(),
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
        };
        Ok(())
    }

    /// Remove a ship from its line (LIN-040). While loading, park
    /// immediately at the dwell stop (LIN-042); while in transit, finish
    /// the current leg and park on arrival (LIN-041, honored by the tick).
    pub fn unassign_ship(&mut self, ship_id: &str) -> Result<(), LogisticsError> {
        let index = self
            .ships
            .iter()
            .position(|ship| ship.id == ship_id)
            .ok_or_else(|| LogisticsError::ShipNotFound {
                ship_id: ship_id.to_string(),
            })?;

        match &self.ships[index].state {
            ShipState::IdleAtBody { .. } => Err(LogisticsError::ShipNotAssigned {
                ship_id: ship_id.to_string(),
            }),
            ShipState::Loading { body_id, .. } => {
                let body_id = body_id.clone();
                self.ships[index].state = ShipState::IdleAtBody { body_id };
                Ok(())
            }
            ShipState::InTransit { .. } => {
                self.unassign_pending.insert(ship_id.to_string());
                Ok(())
            }
        }
    }

    /// The route id of the leg of `line` that departs `body_id`, if any.
    /// For a validated cyclic line, every stop has exactly one outgoing leg,
    /// so this also yields the "next leg" after arriving at `body_id`.
    fn outgoing_leg(&self, line: &Line, body_id: &str) -> Option<String> {
        line.route_ids
            .iter()
            .filter_map(|rid| self.routes.iter().find(|route| &route.id == rid))
            .find(|route| route.from_body_id == body_id)
            .map(|route| route.id.clone())
    }

    pub fn advance_tick(&mut self) {
        self.tick += 1;

        // Pass 1 — InTransit ships advance. On arrival each earns the journey
        // reward (LIN-030) and then either parks (unassign pending, LIN-041)
        // or auto-continues to the next leg of its line (LIN-022/023).
        // `just_continued` marks ships that entered Loading on THIS tick so
        // Pass 2 does not also promote them — one state-step per tick (LIN-024).
        let mut arrivals: u32 = 0;
        let mut just_continued: HashSet<usize> = HashSet::new();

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
            arrivals += 1;

            let ship_id = self.ships[index].id.clone();
            if self.unassign_pending.remove(&ship_id) {
                // LIN-041: unassigned mid-transit — finish the leg, park idle.
                self.ships[index].state = ShipState::IdleAtBody {
                    body_id: arrival_body,
                };
            } else if let Some(line) = self.lines.iter().find(|line| line.id == line_id).cloned() {
                if let Some(next_route_id) = self.outgoing_leg(&line, &arrival_body) {
                    // LIN-022/023: continue into the next leg's embarkation dwell.
                    self.ships[index].state = ShipState::Loading {
                        line_id,
                        route_id: next_route_id,
                        body_id: arrival_body,
                    };
                    just_continued.insert(index);
                } else {
                    // Unreachable for a validated cyclic line; park rather than panic.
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

        for _ in 0..arrivals {
            self.credits = self.credits.add(JOURNEY_REWARD);
        }

        // Pass 2 — Loading ships (except those that continued this tick)
        // depart into transit. Index iteration avoids holding a mutable
        // `self.ships` borrow across the `self.routes` lookup.
        for index in 0..self.ships.len() {
            if just_continued.contains(&index) {
                continue;
            }
            let (line_id, route_id, from_body_id) = match &self.ships[index].state {
                ShipState::Loading {
                    line_id,
                    route_id,
                    body_id,
                } => (line_id.clone(), route_id.clone(), body_id.clone()),
                _ => continue,
            };
            let route = self
                .routes
                .iter()
                .find(|route| route.id == route_id)
                .expect("Loading ship references a route validated at boot");
            let to_body_id = route.to_body_id.clone();
            let duration_ticks = route.duration_ticks;
            self.ships[index].state = ShipState::InTransit {
                line_id,
                route_id,
                from_body_id,
                to_body_id,
                progress_ticks: 0,
                duration_ticks,
            };
        }
    }

    /// Returns the world plus per-line eligibility for the given ship
    /// (LIN-016). Eligibility precedence (tier → busy → not-at-a-stop)
    /// matches the rejection order in `assign_ship_to_line`, so a disabled
    /// line button's reason agrees with the error a click would produce.
    pub fn snapshot_for_ship(&self, ship_id: &str) -> Result<WorldSnapshot> {
        let ship = self
            .ships
            .iter()
            .find(|ship| ship.id == ship_id)
            .ok_or_else(|| anyhow::anyhow!("ship not found: {ship_id}"))?;

        let line_eligibilities = self
            .lines
            .iter()
            .map(|line| {
                let blocker = self.line_blocker_for(ship, line);
                LineEligibility {
                    line_id: line.id.clone(),
                    eligible: blocker.is_none(),
                    blocker,
                }
            })
            .collect();

        Ok(WorldSnapshot {
            tick: self.tick,
            credits: self.credits,
            bodies: self.bodies.clone(),
            routes: self.routes.clone(),
            ships: self.ships.clone(),
            lines: self.lines.clone(),
            line_eligibilities,
        })
    }

    fn line_blocker_for(&self, ship: &Ship, line: &Line) -> Option<EligibilityBlocker> {
        // Ranks are validated at world load; unwrap is safe.
        let required_tier = line.required_tier(&self.routes);
        let ship_rank = tier_rank(&ship.class).expect("ship class validated at boot");
        let required_rank = tier_rank(required_tier).expect("route tier validated at boot");
        if ship_rank < required_rank {
            return Some(EligibilityBlocker::TierTooLow {
                ship_class: ship.class.clone(),
                required_tier: required_tier.to_string(),
            });
        }
        let body_id = match &ship.state {
            ShipState::IdleAtBody { body_id } => body_id,
            _ => return Some(EligibilityBlocker::ShipBusy),
        };
        if self.outgoing_leg(line, body_id).is_some() {
            None
        } else {
            Some(EligibilityBlocker::ShipNotAtLineStop {
                ship_body_id: body_id.clone(),
            })
        }
    }

    fn validate(&self) -> Result<()> {
        for route in &self.routes {
            if route.duration_ticks == 0 {
                bail!("route {} must have a positive duration", route.id);
            }

            if tier_rank(&route.min_tier).is_none() {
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
            if tier_rank(&ship.class).is_none() {
                bail!("ship {} has unknown class '{}'", ship.id, ship.class);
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

        // Lines are fixed reference data validated at load: closed cycle
        // (LIN-050), ≥2 legs (LIN-051), and routes-exist (LIN-053).
        for line in &self.lines {
            line.validate(&self.routes)
                .map_err(|message| anyhow::anyhow!(message))?;
        }

        Ok(())
    }
}

// ---------------------------------------------------------------------------
// LIN tests — ship-lines spec. These tests reference types and methods that
// do not yet exist (LogisticsError, Line, updated ShipState / WorldSnapshot
// with line_id / line_eligibilities). They will not compile until the
// implementation pass lands. That is intentional — they are the red baseline.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod lin_tests {
    use super::{Credits, ShipState, World};
    use crate::context::logistics::LogisticsError;

    // -----------------------------------------------------------------------
    // Shared inline fixtures
    // -----------------------------------------------------------------------

    /// A seed with a valid 2-leg Earth ↔ Station ferry line.
    /// The line's route_ids reference the two routes that already exist in
    /// the standard seed; ship1 starts idle at "earth".
    const SEED_WITH_LINE: &str = r#"{
      "tick": 0,
      "credits": 0,
      "bodies": [
        { "id": "earth", "name": "Earth" },
        { "id": "earth-station", "name": "Earth Space Station" }
      ],
      "routes": [
        { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 5, "min_tier": "ferry" },
        { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 5, "min_tier": "ferry" }
      ],
      "ships": [
        { "id": "ship1", "name": "Ship 1", "class": "ferry", "state": { "kind": "IdleAtBody", "body_id": "earth" } }
      ],
      "lines": [
        { "id": "ferry-line", "name": "Ferry Line", "route_ids": ["earth-to-station", "station-to-earth"] }
      ]
    }"#;

    /// Same as SEED_WITH_LINE but ship1 starts at earth-station (second stop)
    /// so we can test assignment from any stop on the line.
    const SEED_SHIP_AT_STATION: &str = r#"{
      "tick": 0,
      "credits": 0,
      "bodies": [
        { "id": "earth", "name": "Earth" },
        { "id": "earth-station", "name": "Earth Space Station" }
      ],
      "routes": [
        { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 5, "min_tier": "ferry" },
        { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 5, "min_tier": "ferry" }
      ],
      "ships": [
        { "id": "ship1", "name": "Ship 1", "class": "ferry", "state": { "kind": "IdleAtBody", "body_id": "earth-station" } }
      ],
      "lines": [
        { "id": "ferry-line", "name": "Ferry Line", "route_ids": ["earth-to-station", "station-to-earth"] }
      ]
    }"#;

    /// Same world but ship1 has a sub-ferry class ("cargo") so tier checks
    /// fail against the ferry-tier line.
    const SEED_LOW_TIER_SHIP: &str = r#"{
      "tick": 0,
      "credits": 0,
      "bodies": [
        { "id": "earth", "name": "Earth" },
        { "id": "earth-station", "name": "Earth Space Station" }
      ],
      "routes": [
        { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 3, "min_tier": "lunar" },
        { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 3, "min_tier": "lunar" }
      ],
      "ships": [
        { "id": "ship1", "name": "Ship 1", "class": "ferry", "state": { "kind": "IdleAtBody", "body_id": "earth" } }
      ],
      "lines": [
        { "id": "lunar-line", "name": "Lunar Line", "route_ids": ["earth-to-station", "station-to-earth"] }
      ]
    }"#;

    // -----------------------------------------------------------------------
    // assign_ship_to_line — happy path (LIN-011)
    // -----------------------------------------------------------------------

    // LIN-011: an idle ship at a line stop is placed in Loading state on that
    // stop's outgoing leg after assignment.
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
            },
            "ship should be Loading on the first outgoing leg from Earth"
        );
    }

    // LIN-011: a ship idle at the second stop (earth-station) can also be
    // assigned — it joins the cycle from that stop's outgoing leg.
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
            },
            "ship at Station should be Loading on the station-to-earth leg"
        );
    }

    // LIN-011: a ship parked idle (by a prior unassignment) is immediately
    // eligible for re-assignment with no waiting tick.
    #[test]
    fn test_assign_ship_after_unassign_is_immediately_reeligible() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");

        // Assign, then unassign (while loading → parks immediately per LIN-042).
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("initial assign must succeed");
        world
            .unassign_ship("ship1")
            .expect("unassign while loading must succeed");

        // Ship should now be idle at earth again — re-assign must work.
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("re-assignment of idle parked ship must succeed");

        assert!(
            matches!(world.ships[0].state, ShipState::Loading { .. }),
            "re-assigned ship must be in Loading state"
        );
    }

    // -----------------------------------------------------------------------
    // assign_ship_to_line — error paths
    // -----------------------------------------------------------------------

    // LIN-012: ship class tier below the line's required tier → TierTooLow.
    #[test]
    fn test_assign_ship_to_line_tier_too_low_is_rejected() {
        let mut world = World::from_seed_json(SEED_LOW_TIER_SHIP).expect("seed must load");

        let err = world
            .assign_ship_to_line("ship1", "lunar-line")
            .expect_err("ferry ship cannot fly a lunar-tier line");

        assert!(
            matches!(
                err,
                LogisticsError::TierTooLow {
                    ref ship_class,
                    ref required_tier
                } if ship_class == "ferry" && required_tier == "lunar"
            ),
            "expected TierTooLow{{ferry, lunar}}, got: {err:?}"
        );
    }

    // LIN-013: ship already loading → ShipBusy.
    #[test]
    fn test_assign_ship_to_line_already_loading_is_rejected_ship_busy() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");

        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("first assign must succeed");

        let err = world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect_err("ship already loading must be rejected");

        assert!(
            matches!(err, LogisticsError::ShipBusy),
            "expected ShipBusy, got: {err:?}"
        );
    }

    // LIN-013: ship in transit → ShipBusy.
    #[test]
    fn test_assign_ship_to_line_in_transit_is_rejected_ship_busy() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");

        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign must succeed");
        world.advance_tick(); // Loading → InTransit

        let err = world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect_err("ship in transit must be rejected");

        assert!(
            matches!(err, LogisticsError::ShipBusy),
            "expected ShipBusy, got: {err:?}"
        );
    }

    // LIN-014: ship's body is not a stop on the line → ShipNotAtLineStop.
    #[test]
    fn test_assign_ship_to_line_not_at_a_stop_is_rejected() {
        // We need a world where the ship is at a body that is NOT on the line.
        // Use a 3-body world: ship at "moon" but ferry-line only covers earth / station.
        const SEED_SHIP_OFF_LINE: &str = r#"{
          "tick": 0,
          "credits": 0,
          "bodies": [
            { "id": "earth", "name": "Earth" },
            { "id": "earth-station", "name": "Earth Space Station" },
            { "id": "moon", "name": "Moon" }
          ],
          "routes": [
            { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 5, "min_tier": "ferry" },
            { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 5, "min_tier": "ferry" }
          ],
          "ships": [
            { "id": "ship1", "name": "Ship 1", "class": "ferry", "state": { "kind": "IdleAtBody", "body_id": "moon" } }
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
            matches!(
                err,
                LogisticsError::ShipNotAtLineStop { ref ship_body_id } if ship_body_id == "moon"
            ),
            "expected ShipNotAtLineStop{{moon}}, got: {err:?}"
        );
    }

    // Unknown ship id → ShipNotFound.
    #[test]
    fn test_assign_ship_to_line_unknown_ship_is_rejected() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");

        let err = world
            .assign_ship_to_line("ghost", "ferry-line")
            .expect_err("unknown ship id must be rejected");

        assert!(
            matches!(err, LogisticsError::ShipNotFound { ref ship_id } if ship_id == "ghost"),
            "expected ShipNotFound{{ghost}}, got: {err:?}"
        );
    }

    // Unknown line id → LineNotFound.
    #[test]
    fn test_assign_ship_to_line_unknown_line_is_rejected() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");

        let err = world
            .assign_ship_to_line("ship1", "ghost-line")
            .expect_err("unknown line id must be rejected");

        assert!(
            matches!(err, LogisticsError::LineNotFound { ref line_id } if line_id == "ghost-line"),
            "expected LineNotFound{{ghost-line}}, got: {err:?}"
        );
    }

    // -----------------------------------------------------------------------
    // advance_tick auto-shuttle (LIN-020 / 021 / 022 / 023 / 024)
    // -----------------------------------------------------------------------

    // LIN-020: one tick in Loading state before InTransit begins.
    #[test]
    fn test_advance_tick_loading_dwell_is_exactly_one_tick() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign must succeed");

        // Tick 1: Loading → InTransit (progress 0, duration 5).
        world.advance_tick();

        assert_eq!(
            world.ships[0].state,
            ShipState::InTransit {
                line_id: "ferry-line".to_string(),
                route_id: "earth-to-station".to_string(),
                from_body_id: "earth".to_string(),
                to_body_id: "earth-station".to_string(),
                progress_ticks: 0,
                duration_ticks: 5,
            },
            "after 1 tick the ship must be InTransit with progress 0"
        );
    }

    // LIN-021: InTransit lasts for the leg's duration_ticks (5 ticks after
    // the loading dwell tick).
    #[test]
    fn test_advance_tick_transit_lasts_duration_ticks() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign must succeed");

        // Tick 1: Loading → InTransit(0/5)
        // Ticks 2-5: progress 1-4 — still in transit
        for _ in 0..5 {
            world.advance_tick();
        }

        // After 5 ticks the ship should still be InTransit (progress 4, duration 5).
        assert!(
            matches!(
                world.ships[0].state,
                ShipState::InTransit { progress_ticks, duration_ticks, .. }
                if progress_ticks < duration_ticks
            ),
            "ship must still be InTransit after 5 ticks (duration=5, progress=4)"
        );
    }

    // LIN-022: on arrival the ship automatically enters Loading on the next leg
    // (no player action; no tick gap).
    #[test]
    fn test_advance_tick_arrival_automatically_enters_loading_on_next_leg() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign must succeed");

        // Tick 1: Loading → InTransit(0/5)
        // Ticks 2-5: progress 1-4
        // Tick 6: progress reaches 5 = duration → arrival → auto-continue
        //   → Loading on station-to-earth at earth-station
        for _ in 0..6 {
            world.advance_tick();
        }

        assert_eq!(
            world.ships[0].state,
            ShipState::Loading {
                line_id: "ferry-line".to_string(),
                route_id: "station-to-earth".to_string(),
                body_id: "earth-station".to_string(),
            },
            "after first leg completion ship must be Loading on the return leg"
        );
    }

    // LIN-023: after the last leg the ship wraps to the first leg (cyclic).
    #[test]
    fn test_advance_tick_cyclic_wrap_last_to_first_leg() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign must succeed");

        // Complete a full round trip:
        //   1 Loading + 5 InTransit = 6 ticks → arrive station → Loading return leg
        //   1 Loading + 5 InTransit = 6 more ticks → arrive earth → wrap to first leg
        for _ in 0..12 {
            world.advance_tick();
        }

        // After 12 ticks (one full loop) the ship must be loading on the first
        // leg again (earth-to-station at earth).
        assert_eq!(
            world.ships[0].state,
            ShipState::Loading {
                line_id: "ferry-line".to_string(),
                route_id: "earth-to-station".to_string(),
                body_id: "earth".to_string(),
            },
            "after one full cycle ship must wrap back to the first leg"
        );
    }

    // LIN-024: a ship that just arrived (enters Loading on the next leg within
    // the same tick) does NOT also advance into InTransit on that same tick.
    #[test]
    fn test_advance_tick_continuation_is_one_state_step_per_tick() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign must succeed");

        // Advance to the arrival tick (tick 6).
        for _ in 0..6 {
            world.advance_tick();
        }

        // On tick 6 the ship arrived and continued to Loading. It must NOT
        // have also advanced to InTransit within the same tick.
        assert!(
            matches!(world.ships[0].state, ShipState::Loading { .. }),
            "freshly continued ship must still be Loading after the arrival tick (LIN-024)"
        );
    }

    // -----------------------------------------------------------------------
    // Reward — LIN-030
    // -----------------------------------------------------------------------

    // LIN-030: reward is credited on each arrival (not on assignment or departure).
    // First arrival is at earth-station after 6 ticks.
    #[test]
    fn test_reward_credited_on_each_arrival_not_on_assignment() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        let initial_credits = world.credits;

        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign must succeed");

        // No reward on assignment.
        assert_eq!(
            world.credits, initial_credits,
            "no reward on assignment (LIN-030)"
        );

        // 5 ticks — ship is mid-transit, no arrival yet.
        for _ in 0..5 {
            world.advance_tick();
        }
        assert_eq!(
            world.credits, initial_credits,
            "no reward before first arrival (LIN-030)"
        );

        // Tick 6 — arrival at earth-station.
        world.advance_tick();
        assert_eq!(
            world.credits.value(),
            initial_credits.value() + 1000,
            "reward of 1000 must be credited on arrival (LIN-030)"
        );
    }

    // LIN-030: second arrival also earns a reward (cumulative).
    #[test]
    fn test_reward_credited_on_second_arrival_cumulative() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");

        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign must succeed");

        // 12 ticks = two arrivals (station at tick 6, earth at tick 12).
        for _ in 0..12 {
            world.advance_tick();
        }

        assert_eq!(
            world.credits.value(),
            2000,
            "two arrivals must yield 2000 credits total (LIN-030)"
        );
    }

    // -----------------------------------------------------------------------
    // unassign_ship — LIN-041 / 042 / 043
    // -----------------------------------------------------------------------

    // LIN-042: unassigning while in Loading dwell parks the ship immediately
    // at the current stop (no departure).
    #[test]
    fn test_unassign_while_loading_parks_immediately() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign must succeed");
        // Ship is now Loading at earth.

        world
            .unassign_ship("ship1")
            .expect("unassign while loading must succeed");

        assert_eq!(
            world.ships[0].state,
            ShipState::IdleAtBody {
                body_id: "earth".to_string()
            },
            "unassign while loading must park idle at the dwell stop (LIN-042)"
        );
    }

    // LIN-042: no reward is awarded when unassigning during the loading dwell
    // (the ship never departed).
    #[test]
    fn test_unassign_while_loading_awards_no_reward() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign must succeed");
        world
            .unassign_ship("ship1")
            .expect("unassign while loading must succeed");

        assert_eq!(
            world.credits,
            Credits::zero(),
            "no reward when unassigning during loading dwell (LIN-042)"
        );
    }

    // LIN-041: unassigning while in transit sets a pending-unassign flag so
    // the ship finishes the current leg, earns the reward, then parks idle.
    // After exactly `duration_ticks` more ticks the ship must be IdleAtBody
    // with the reward credited.
    #[test]
    fn test_unassign_in_transit_finishes_leg_rewards_then_parks() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign must succeed");

        // Tick 1: Loading → InTransit(0/5). Unassign mid-transit.
        world.advance_tick();
        world
            .unassign_ship("ship1")
            .expect("unassign in transit must succeed");

        // Remaining transit: 5 more ticks (progress 0 → 5 → arrival).
        for _ in 0..5 {
            world.advance_tick();
        }

        // Ship must be idle at earth-station (the arrival body).
        assert_eq!(
            world.ships[0].state,
            ShipState::IdleAtBody {
                body_id: "earth-station".to_string()
            },
            "ship must be parked idle at arrival stop after completing the leg (LIN-041)"
        );

        // Reward must have been credited on arrival (LIN-030 via LIN-041).
        assert_eq!(
            world.credits.value(),
            1000,
            "reward must be credited on the arrival that finalises the unassignment (LIN-041)"
        );
    }

    // LIN-041: after unassign-in-transit the ship must NOT continue to the
    // next leg — it parks instead.
    #[test]
    fn test_unassign_in_transit_parks_not_continues() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign must succeed");

        // Enter transit, then unassign.
        world.advance_tick(); // Loading → InTransit
        world.unassign_ship("ship1").expect("unassign must succeed");

        // Advance past arrival.
        for _ in 0..6 {
            world.advance_tick();
        }

        // Ship must be IdleAtBody, not Loading on the return leg.
        assert!(
            matches!(world.ships[0].state, ShipState::IdleAtBody { .. }),
            "after unassign-in-transit the ship must park, not continue the cycle (LIN-041)"
        );
    }

    // LIN-043: unassigning a ship that is already idle (not assigned to any
    // line) → ShipNotAssigned.
    #[test]
    fn test_unassign_free_ship_returns_ship_not_assigned() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        // ship1 starts idle — never assigned.

        let err = world
            .unassign_ship("ship1")
            .expect_err("unassigning a free ship must be rejected");

        assert!(
            matches!(err, LogisticsError::ShipNotAssigned { ref ship_id } if ship_id == "ship1"),
            "expected ShipNotAssigned{{ship1}}, got: {err:?}"
        );
    }

    // LIN-043: unassigning an unknown ship id → ShipNotFound.
    #[test]
    fn test_unassign_unknown_ship_returns_ship_not_found() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");

        let err = world
            .unassign_ship("ghost")
            .expect_err("unknown ship id must be rejected");

        assert!(
            matches!(err, LogisticsError::ShipNotFound { ref ship_id } if ship_id == "ghost"),
            "expected ShipNotFound{{ghost}}, got: {err:?}"
        );
    }

    // -----------------------------------------------------------------------
    // WorldSnapshot — line_eligibilities (LIN-016)
    // -----------------------------------------------------------------------

    // LIN-016: the snapshot must include a line_eligibility entry for every
    // line in the world.
    #[test]
    fn test_snapshot_contains_line_eligibilities_for_every_line() {
        let world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");

        let snapshot = world.snapshot_for_ship("ship1").expect("ship1 exists");

        assert_eq!(
            snapshot.line_eligibilities.len(),
            world.lines.len(),
            "snapshot must have one LineEligibility entry per Line"
        );
    }

    // LIN-016: idle ferry at Earth for the ferry-line → eligible = true, no blocker.
    #[test]
    fn test_snapshot_line_eligibility_idle_at_stop_is_eligible() {
        let world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");

        let snapshot = world.snapshot_for_ship("ship1").expect("ship1 exists");
        let elig = snapshot
            .line_eligibilities
            .iter()
            .find(|e| e.line_id == "ferry-line")
            .expect("ferry-line eligibility must be present");

        assert!(elig.eligible, "idle ferry at a line stop must be eligible");
        assert_eq!(elig.blocker, None, "no blocker when eligible");
    }

    // LIN-016: ship not at any stop → ShipNotAtLineStop blocker.
    #[test]
    fn test_snapshot_line_eligibility_ship_off_line_has_not_at_stop_blocker() {
        const SEED_SHIP_OFF_LINE: &str = r#"{
          "tick": 0,
          "credits": 0,
          "bodies": [
            { "id": "earth", "name": "Earth" },
            { "id": "earth-station", "name": "Earth Space Station" },
            { "id": "moon", "name": "Moon" }
          ],
          "routes": [
            { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 5, "min_tier": "ferry" },
            { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth",         "duration_ticks": 5, "min_tier": "ferry" }
          ],
          "ships": [
            { "id": "ship1", "name": "Ship 1", "class": "ferry", "state": { "kind": "IdleAtBody", "body_id": "moon" } }
          ],
          "lines": [
            { "id": "ferry-line", "name": "Ferry Line", "route_ids": ["earth-to-station", "station-to-earth"] }
          ]
        }"#;
        let world = World::from_seed_json(SEED_SHIP_OFF_LINE).expect("seed must load");

        let snapshot = world.snapshot_for_ship("ship1").expect("ship1 exists");
        let elig = snapshot
            .line_eligibilities
            .iter()
            .find(|e| e.line_id == "ferry-line")
            .expect("ferry-line eligibility must be present");

        assert!(!elig.eligible);
        assert!(
            matches!(
                elig.blocker,
                Some(crate::context::logistics::EligibilityBlocker::ShipNotAtLineStop { ref ship_body_id })
                if ship_body_id == "moon"
            ),
            "blocker must be ShipNotAtLineStop{{moon}}, got: {:?}",
            elig.blocker
        );
    }

    // LIN-016: ship tier too low → TierTooLow blocker with the line's
    // required tier in the payload.
    #[test]
    fn test_snapshot_line_eligibility_tier_too_low_has_tier_blocker() {
        let world = World::from_seed_json(SEED_LOW_TIER_SHIP).expect("seed must load");

        let snapshot = world.snapshot_for_ship("ship1").expect("ship1 exists");
        let elig = snapshot
            .line_eligibilities
            .iter()
            .find(|e| e.line_id == "lunar-line")
            .expect("lunar-line eligibility must be present");

        assert!(!elig.eligible);
        assert!(
            matches!(
                elig.blocker,
                Some(crate::context::logistics::EligibilityBlocker::TierTooLow {
                    ref ship_class,
                    ref required_tier
                }) if ship_class == "ferry" && required_tier == "lunar"
            ),
            "blocker must be TierTooLow{{ferry, lunar}}, got: {:?}",
            elig.blocker
        );
    }

    // LIN-016: ship is loading (busy) → ShipBusy blocker.
    #[test]
    fn test_snapshot_line_eligibility_ship_busy_has_ship_busy_blocker() {
        let mut world = World::from_seed_json(SEED_WITH_LINE).expect("seed must load");
        world
            .assign_ship_to_line("ship1", "ferry-line")
            .expect("assign must succeed");
        // Ship is now Loading — busy.

        let snapshot = world.snapshot_for_ship("ship1").expect("ship1 exists");
        let elig = snapshot
            .line_eligibilities
            .iter()
            .find(|e| e.line_id == "ferry-line")
            .expect("ferry-line eligibility must be present");

        assert!(!elig.eligible);
        assert!(
            matches!(
                elig.blocker,
                Some(crate::context::logistics::EligibilityBlocker::ShipBusy)
            ),
            "blocker must be ShipBusy, got: {:?}",
            elig.blocker
        );
    }

    // -----------------------------------------------------------------------
    // Line validation at boot (LIN-050 / 051 / 053) — from_seed_json
    // -----------------------------------------------------------------------

    // LIN-051: world seed with a single-leg line must fail to load.
    #[test]
    fn test_from_seed_json_rejects_single_leg_line() {
        const SEED_ONE_LEG_LINE: &str = r#"{
          "tick": 0,
          "credits": 0,
          "bodies": [
            { "id": "earth", "name": "Earth" },
            { "id": "earth-station", "name": "Earth Space Station" }
          ],
          "routes": [
            { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth", "to_body_id": "earth-station", "duration_ticks": 5, "min_tier": "ferry" }
          ],
          "ships": [
            { "id": "ship1", "name": "Ship 1", "class": "ferry", "state": { "kind": "IdleAtBody", "body_id": "earth" } }
          ],
          "lines": [
            { "id": "bad-line", "name": "One Leg", "route_ids": ["earth-to-station"] }
          ]
        }"#;
        let err = World::from_seed_json(SEED_ONE_LEG_LINE)
            .expect_err("single-leg line must be rejected at load (LIN-051)");
        assert!(
            err.to_string().contains("at least 2 legs"),
            "expected '≥2 legs' in error, got: {err}"
        );
    }

    // LIN-053: world seed with a line referencing an unknown route must fail.
    #[test]
    fn test_from_seed_json_rejects_dangling_route_in_line() {
        const SEED_DANGLING_ROUTE: &str = r#"{
          "tick": 0,
          "credits": 0,
          "bodies": [
            { "id": "earth", "name": "Earth" },
            { "id": "earth-station", "name": "Earth Space Station" }
          ],
          "routes": [
            { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth", "to_body_id": "earth-station", "duration_ticks": 5, "min_tier": "ferry" }
          ],
          "ships": [
            { "id": "ship1", "name": "Ship 1", "class": "ferry", "state": { "kind": "IdleAtBody", "body_id": "earth" } }
          ],
          "lines": [
            { "id": "bad-line", "name": "Dangling", "route_ids": ["earth-to-station", "ghost-route"] }
          ]
        }"#;
        let err = World::from_seed_json(SEED_DANGLING_ROUTE)
            .expect_err("line with unknown route must be rejected at load (LIN-053)");
        assert!(
            err.to_string().contains("ghost-route"),
            "expected 'ghost-route' in error, got: {err}"
        );
    }

    // LIN-050: world seed with a line that doesn't close (open cycle) must fail.
    #[test]
    fn test_from_seed_json_rejects_open_cycle_line() {
        const SEED_OPEN_CYCLE: &str = r#"{
          "tick": 0,
          "credits": 0,
          "bodies": [
            { "id": "earth", "name": "Earth" },
            { "id": "earth-station", "name": "Earth Space Station" },
            { "id": "moon", "name": "Moon" }
          ],
          "routes": [
            { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth",         "to_body_id": "earth-station", "duration_ticks": 5, "min_tier": "ferry" },
            { "id": "earth-to-moon",    "name": "Earth -> Moon",    "from_body_id": "earth",         "to_body_id": "moon",          "duration_ticks": 10, "min_tier": "ferry" }
          ],
          "ships": [
            { "id": "ship1", "name": "Ship 1", "class": "ferry", "state": { "kind": "IdleAtBody", "body_id": "earth" } }
          ],
          "lines": [
            { "id": "bad-line", "name": "Open Cycle", "route_ids": ["earth-to-station", "earth-to-moon"] }
          ]
        }"#;
        // earth-to-station ends at earth-station; earth-to-moon starts at earth ≠ earth-station.
        let err = World::from_seed_json(SEED_OPEN_CYCLE)
            .expect_err("open-cycle line must be rejected at load (LIN-050)");
        assert!(
            err.to_string().contains("not a closed cycle"),
            "expected 'not a closed cycle' in error, got: {err}"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{Credits, World};

    // The real shipped seed. These tests guard `assets/data/v0_world.json`
    // against malformed reference data (the LIN behavior is covered by
    // `lin_tests` above using inline fixtures).
    const SEED: &str = include_str!("../../../../assets/data/v0_world.json");

    #[test]
    fn test_world_from_seed_json_loads_v0_world() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");

        assert_eq!(world.tick, 0);
        assert_eq!(world.bodies.len(), 2);
        assert_eq!(world.routes.len(), 2);
        assert_eq!(world.ships.len(), 1);
        assert_eq!(
            world.lines.len(),
            1,
            "v0 seed ships the Earth<->Station line"
        );
    }

    #[test]
    fn test_credits_start_at_zero_in_seed_world() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");
        assert_eq!(world.credits, Credits::zero());
    }

    #[test]
    fn test_snapshot_for_unknown_ship_errors() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");
        assert!(world.snapshot_for_ship("ghost").is_err());
    }
}
