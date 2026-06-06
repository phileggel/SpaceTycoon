use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::context::cartography::{Body, Route};
use crate::context::economy::{Credits, JOURNEY_REWARD};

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
        route_id: String,
        body_id: String,
    },
    InTransit {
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
}

/// Reason a ship cannot use a given route. Mirrors the rejection
/// branches of `assign_ship_to_route` in the same priority order
/// (tier → busy → wrong-origin), so the FE can render disabled-state
/// reasons that match the error a click would have produced.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum EligibilityBlocker {
    TierTooLow {
        ship_class: String,
        route_min_tier: String,
    },
    ShipBusy,
    WrongOrigin {
        ship_body_id: String,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct RouteEligibility {
    pub route_id: String,
    pub eligible: bool,
    pub blocker: Option<EligibilityBlocker>,
}

/// World plus precomputed per-route eligibility for a single ship.
/// V0 hardcodes `ship1`; expands to per-ship eligibility when fleet
/// management lands.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
pub struct WorldSnapshot {
    pub tick: u64,
    pub credits: Credits,
    pub bodies: Vec<Body>,
    pub routes: Vec<Route>,
    pub ships: Vec<Ship>,
    pub route_eligibilities: Vec<RouteEligibility>,
}

impl World {
    pub fn from_seed_json(seed: &str) -> Result<Self> {
        let world: Self = serde_json::from_str(seed).context("parsing V0 world seed JSON")?;
        world.validate().context("validating V0 world seed")?;
        Ok(world)
    }

    pub fn assign_ship_to_route(&mut self, ship_id: &str, route_id: &str) -> Result<()> {
        let route = self
            .routes
            .iter()
            .find(|route| route.id == route_id)
            .ok_or_else(|| anyhow::anyhow!("route not found: {route_id}"))?
            .clone();

        let ship = self
            .ships
            .iter_mut()
            .find(|ship| ship.id == ship_id)
            .ok_or_else(|| anyhow::anyhow!("ship not found: {ship_id}"))?;

        let ship_rank = tier_rank(&ship.class)
            .ok_or_else(|| anyhow::anyhow!("ship {ship_id} has unknown class '{}'", ship.class))?;
        let route_rank = tier_rank(&route.min_tier).ok_or_else(|| {
            anyhow::anyhow!(
                "route {route_id} requires unknown tier '{}'",
                route.min_tier
            )
        })?;
        if ship_rank < route_rank {
            bail!(
                "ship class '{}' cannot use route requiring tier '{}'",
                ship.class,
                route.min_tier
            );
        }

        match &ship.state {
            ShipState::IdleAtBody { body_id } if body_id == &route.from_body_id => {
                ship.state = ShipState::Loading {
                    route_id: route.id,
                    body_id: route.from_body_id,
                };
                Ok(())
            }
            ShipState::IdleAtBody { body_id } => {
                bail!(
                    "ship {ship_id} is at {body_id}, but route {route_id} starts at {}",
                    route.from_body_id
                )
            }
            ShipState::Loading { .. } => bail!("ship {ship_id} is already loading"),
            ShipState::InTransit { .. } => bail!("ship {ship_id} is already in transit"),
        }
    }

    pub fn advance_tick(&mut self) {
        self.tick += 1;

        // Pass 1 — InTransit ships advance and may arrive. Runs before the
        // Loading pass so a ship freshly promoted from Loading on this tick
        // does NOT also have its progress incremented.
        let mut arrivals: u32 = 0;
        for ship in &mut self.ships {
            if let ShipState::InTransit {
                to_body_id,
                progress_ticks,
                duration_ticks,
                ..
            } = &mut ship.state
            {
                *progress_ticks += 1;
                if progress_ticks >= duration_ticks {
                    ship.state = ShipState::IdleAtBody {
                        body_id: to_body_id.clone(),
                    };
                    arrivals += 1;
                }
            }
        }
        // Journey-gain: every InTransit → IdleAtBody transition this tick
        // earns JOURNEY_REWARD. Borrow-checker keeps this outside the loop.
        for _ in 0..arrivals {
            self.credits = self.credits.add(JOURNEY_REWARD);
        }

        // Pass 2 — Loading ships transition to InTransit. Needs an immutable
        // borrow of `self.routes`, so we iterate by index to avoid holding a
        // mutable borrow of `self.ships` across the route lookup.
        for index in 0..self.ships.len() {
            let (route_id, from_body_id) = match &self.ships[index].state {
                ShipState::Loading { route_id, body_id } => (route_id.clone(), body_id.clone()),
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
                route_id,
                from_body_id,
                to_body_id,
                progress_ticks: 0,
                duration_ticks,
            };
        }
    }

    /// Returns the world plus per-route eligibility for the given ship.
    /// Eligibility precedence (tier → busy → wrong-origin) matches
    /// the rejection order in `assign_ship_to_route` so the FE's
    /// disabled-state reason always agrees with the error a click
    /// would have produced.
    pub fn snapshot_for_ship(&self, ship_id: &str) -> Result<WorldSnapshot> {
        let ship = self
            .ships
            .iter()
            .find(|ship| ship.id == ship_id)
            .ok_or_else(|| anyhow::anyhow!("ship not found: {ship_id}"))?;

        let route_eligibilities = self
            .routes
            .iter()
            .map(|route| {
                let blocker = Self::eligibility_for(ship, route);
                RouteEligibility {
                    route_id: route.id.clone(),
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
            route_eligibilities,
        })
    }

    fn eligibility_for(ship: &Ship, route: &Route) -> Option<EligibilityBlocker> {
        // Ranks are validated at world load; unwrap is safe.
        let ship_rank = tier_rank(&ship.class).expect("ship class validated at boot");
        let route_rank = tier_rank(&route.min_tier).expect("route tier validated at boot");
        if ship_rank < route_rank {
            return Some(EligibilityBlocker::TierTooLow {
                ship_class: ship.class.clone(),
                route_min_tier: route.min_tier.clone(),
            });
        }
        match &ship.state {
            ShipState::Loading { .. } | ShipState::InTransit { .. } => {
                Some(EligibilityBlocker::ShipBusy)
            }
            ShipState::IdleAtBody { body_id } if body_id != &route.from_body_id => {
                Some(EligibilityBlocker::WrongOrigin {
                    ship_body_id: body_id.clone(),
                })
            }
            ShipState::IdleAtBody { .. } => None,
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
                ShipState::Loading { route_id, body_id } => {
                    if !self.routes.iter().any(|route| route.id == *route_id) {
                        bail!("ship {} references unknown route {route_id}", ship.id);
                    }
                    if !self.bodies.iter().any(|body| body.id == *body_id) {
                        bail!("ship {} references unknown body {body_id}", ship.id);
                    }
                }
                ShipState::InTransit {
                    route_id,
                    from_body_id,
                    to_body_id,
                    progress_ticks,
                    duration_ticks,
                } => {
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

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Credits, EligibilityBlocker, ShipState, World};

    const SEED: &str = include_str!("../../../../assets/data/v0_world.json");

    // Fixture with a Moon body + lunar-tier routes. The shipped seed
    // (`v0_world.json`) is the Earth<->Station ferry loop only; the lunar
    // tier stays reserved in the validator, so tier-gating tests exercise
    // it through this fixture rather than production data.
    const SEED_WITH_LUNAR: &str = r#"{
      "tick": 0,
      "credits": 0,
      "bodies": [
        { "id": "earth", "name": "Earth" },
        { "id": "earth-station", "name": "Earth Space Station" },
        { "id": "moon", "name": "Moon" }
      ],
      "routes": [
        { "id": "earth-to-station", "name": "Earth -> Station", "from_body_id": "earth", "to_body_id": "earth-station", "duration_ticks": 5, "min_tier": "ferry" },
        { "id": "station-to-earth", "name": "Station -> Earth", "from_body_id": "earth-station", "to_body_id": "earth", "duration_ticks": 5, "min_tier": "ferry" },
        { "id": "station-to-moon", "name": "Station -> Moon", "from_body_id": "earth-station", "to_body_id": "moon", "duration_ticks": 15, "min_tier": "lunar" },
        { "id": "moon-to-station", "name": "Moon -> Station", "from_body_id": "moon", "to_body_id": "earth-station", "duration_ticks": 15, "min_tier": "lunar" }
      ],
      "ships": [
        { "id": "ship1", "name": "Ship 1", "class": "ferry", "state": { "kind": "IdleAtBody", "body_id": "earth" } }
      ]
    }"#;

    #[test]
    fn test_world_from_seed_json_loads_v0_world() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");

        assert_eq!(world.tick, 0);
        assert_eq!(world.bodies.len(), 2);
        assert_eq!(world.routes.len(), 2);
        assert_eq!(world.ships.len(), 1);
    }

    #[test]
    fn test_assign_ship_to_ferry_route_enters_loading_at_origin() {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");

        world
            .assign_ship_to_route("ship1", "earth-to-station")
            .expect("ferry ship at Earth should accept earth-to-station route");

        assert_eq!(
            world.ships[0].state,
            ShipState::Loading {
                route_id: "earth-to-station".to_string(),
                body_id: "earth".to_string(),
            }
        );
    }

    #[test]
    fn test_assign_ferry_to_lunar_route_is_rejected_by_tier() {
        let mut world = World::from_seed_json(SEED_WITH_LUNAR).expect("seed world should be valid");
        // Move the ferry to the station so the origin check passes; then the tier check should fail.
        world
            .assign_ship_to_route("ship1", "earth-to-station")
            .expect("ferry ship at Earth should accept earth-to-station route");
        for _ in 0..6 {
            world.advance_tick();
        }
        assert_eq!(
            world.ships[0].state,
            ShipState::IdleAtBody {
                body_id: "earth-station".to_string()
            }
        );

        let error = world
            .assign_ship_to_route("ship1", "station-to-moon")
            .expect_err("ferry tier cannot satisfy lunar tier route");
        assert!(
            error
                .to_string()
                .contains("cannot use route requiring tier"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn test_advance_tick_loading_transitions_to_in_transit_progress_zero() {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        world
            .assign_ship_to_route("ship1", "earth-to-station")
            .expect("assignment should succeed");

        world.advance_tick();

        assert_eq!(world.tick, 1);
        assert_eq!(
            world.ships[0].state,
            ShipState::InTransit {
                route_id: "earth-to-station".to_string(),
                from_body_id: "earth".to_string(),
                to_body_id: "earth-station".to_string(),
                progress_ticks: 0,
                duration_ticks: 5,
            }
        );
    }

    #[test]
    fn test_full_journey_earth_to_station_is_six_ticks() {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        world
            .assign_ship_to_route("ship1", "earth-to-station")
            .expect("assignment should succeed");

        // Tick 1: Loading → InTransit progress 0
        // Tick 2-5: InTransit progress 1-4
        // Tick 6: InTransit progress 5 (= duration), arrives → IdleAtBody at station
        for _ in 0..6 {
            world.advance_tick();
        }

        assert_eq!(world.tick, 6);
        assert_eq!(
            world.ships[0].state,
            ShipState::IdleAtBody {
                body_id: "earth-station".to_string()
            }
        );
    }

    #[test]
    fn test_assign_to_route_not_at_origin_is_rejected() {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");

        let error = world
            .assign_ship_to_route("ship1", "station-to-earth")
            .expect_err("ship at Earth cannot start a route from the station");
        assert!(
            error.to_string().contains("but route"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn test_assign_while_loading_is_rejected() {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        world
            .assign_ship_to_route("ship1", "earth-to-station")
            .expect("first assignment should succeed");

        let error = world
            .assign_ship_to_route("ship1", "earth-to-station")
            .expect_err("ship already loading cannot be re-assigned");
        assert!(
            error.to_string().contains("already loading"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn test_snapshot_for_ship_returns_eligibility_for_every_route() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");

        let snapshot = world
            .snapshot_for_ship("ship1")
            .expect("ship1 exists in seed");

        assert_eq!(snapshot.route_eligibilities.len(), world.routes.len());
    }

    #[test]
    fn test_eligibility_ferry_at_earth_can_use_earth_to_station() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");

        let snapshot = world.snapshot_for_ship("ship1").unwrap();
        let elig = snapshot
            .route_eligibilities
            .iter()
            .find(|elig| elig.route_id == "earth-to-station")
            .expect("earth-to-station route eligibility should be present");

        assert!(
            elig.eligible,
            "ferry at Earth on ferry route should be eligible"
        );
        assert_eq!(elig.blocker, None);
    }

    #[test]
    fn test_eligibility_ferry_cannot_use_lunar_route_due_to_tier() {
        let world = World::from_seed_json(SEED_WITH_LUNAR).expect("seed world should be valid");

        let snapshot = world.snapshot_for_ship("ship1").unwrap();
        let elig = snapshot
            .route_eligibilities
            .iter()
            .find(|elig| elig.route_id == "station-to-moon")
            .expect("station-to-moon route eligibility should be present");

        assert!(!elig.eligible);
        assert_eq!(
            elig.blocker,
            Some(EligibilityBlocker::TierTooLow {
                ship_class: "ferry".to_string(),
                route_min_tier: "lunar".to_string(),
            })
        );
    }

    #[test]
    fn test_eligibility_wrong_origin_when_route_starts_elsewhere() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");

        let snapshot = world.snapshot_for_ship("ship1").unwrap();
        let elig = snapshot
            .route_eligibilities
            .iter()
            .find(|elig| elig.route_id == "station-to-earth")
            .expect("station-to-earth route eligibility should be present");

        assert!(!elig.eligible);
        assert_eq!(
            elig.blocker,
            Some(EligibilityBlocker::WrongOrigin {
                ship_body_id: "earth".to_string(),
            })
        );
    }

    #[test]
    fn test_eligibility_busy_ship_blocks_tier_compatible_routes_as_busy() {
        // Loading the ferry; precedence is tier → busy → wrong-origin, so
        // ferry-compatible routes report ShipBusy while lunar routes keep
        // reporting TierTooLow (the more fundamental block).
        let mut world = World::from_seed_json(SEED_WITH_LUNAR).expect("seed world should be valid");
        world
            .assign_ship_to_route("ship1", "earth-to-station")
            .expect("assignment should succeed");

        let snapshot = world.snapshot_for_ship("ship1").unwrap();
        let earth_to_station = snapshot
            .route_eligibilities
            .iter()
            .find(|elig| elig.route_id == "earth-to-station")
            .unwrap();
        assert_eq!(earth_to_station.blocker, Some(EligibilityBlocker::ShipBusy));

        let station_to_moon = snapshot
            .route_eligibilities
            .iter()
            .find(|elig| elig.route_id == "station-to-moon")
            .unwrap();
        assert!(matches!(
            station_to_moon.blocker,
            Some(EligibilityBlocker::TierTooLow { .. })
        ));
    }

    #[test]
    fn test_snapshot_for_unknown_ship_errors() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");

        let error = world
            .snapshot_for_ship("ghost-ship")
            .expect_err("unknown ship should error");
        assert!(error.to_string().contains("ship not found"));
    }

    #[test]
    fn test_credits_start_at_zero_in_seed_world() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");

        assert_eq!(world.credits, Credits::zero());
    }

    #[test]
    fn test_credits_award_journey_reward_on_arrival() {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        world
            .assign_ship_to_route("ship1", "earth-to-station")
            .expect("assignment should succeed");

        // Tick 1: Loading → InTransit (no arrival yet — credits unchanged)
        // Ticks 2-5: progress 1-4 (no arrival)
        // Tick 6: progress reaches duration (5) → arrival → +1000 credits
        for _ in 0..6 {
            world.advance_tick();
        }

        assert_eq!(world.credits, Credits::new(1000));
    }

    #[test]
    fn test_credits_unchanged_during_loading_and_transit() {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        world
            .assign_ship_to_route("ship1", "earth-to-station")
            .expect("assignment should succeed");

        // 5 ticks: 1 Loading→InTransit + 4 progress ticks. No arrival yet.
        for _ in 0..5 {
            world.advance_tick();
        }

        assert_eq!(world.credits, Credits::zero());
    }
}
