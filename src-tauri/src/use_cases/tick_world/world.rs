use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Body {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Route {
    pub id: String,
    pub name: String,
    pub from_body_id: String,
    pub to_body_id: String,
    pub duration_ticks: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Ship {
    pub id: String,
    pub name: String,
    pub state: ShipState,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind")]
pub enum ShipState {
    IdleAtBody {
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

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct World {
    pub tick: u64,
    pub bodies: Vec<Body>,
    pub routes: Vec<Route>,
    pub ships: Vec<Ship>,
}

impl World {
    pub fn from_seed_json(seed: &str) -> Result<Self> {
        let world: Self = serde_json::from_str(seed)?;
        world.validate()?;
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

        match &ship.state {
            ShipState::IdleAtBody { body_id } if body_id == &route.from_body_id => {
                ship.state = ShipState::InTransit {
                    route_id: route.id,
                    from_body_id: route.from_body_id,
                    to_body_id: route.to_body_id,
                    progress_ticks: 0,
                    duration_ticks: route.duration_ticks,
                };
                Ok(())
            }
            ShipState::IdleAtBody { body_id } => {
                bail!(
                    "ship {ship_id} is at {body_id}, but route {route_id} starts at {}",
                    route.from_body_id
                )
            }
            ShipState::InTransit { .. } => bail!("ship {ship_id} is already in transit"),
        }
    }

    pub fn advance_tick(&mut self) {
        self.tick += 1;

        for ship in &mut self.ships {
            let ShipState::InTransit {
                route_id: _,
                from_body_id: _,
                to_body_id,
                progress_ticks,
                duration_ticks,
            } = &mut ship.state
            else {
                continue;
            };

            *progress_ticks += 1;
            if progress_ticks >= duration_ticks {
                ship.state = ShipState::IdleAtBody {
                    body_id: to_body_id.clone(),
                };
            }
        }
    }

    fn validate(&self) -> Result<()> {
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
            match &ship.state {
                ShipState::IdleAtBody { body_id } => {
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
    use super::{ShipState, World};

    const SEED: &str = include_str!("../../../../assets/data/v0_world.json");

    #[test]
    fn test_world_from_seed_json_loads_v0_world() {
        let world = World::from_seed_json(SEED).expect("seed world should be valid");

        assert_eq!(world.tick, 0);
        assert_eq!(world.bodies.len(), 2);
        assert_eq!(world.routes.len(), 1);
        assert_eq!(world.ships.len(), 1);
    }

    #[test]
    fn test_assign_ship_to_route_idle_at_route_origin_starts_transit() {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");

        world
            .assign_ship_to_route("ship1", "earth-moon")
            .expect("ship should be assignable from Earth");

        assert_eq!(
            world.ships[0].state,
            ShipState::InTransit {
                route_id: "earth-moon".to_string(),
                from_body_id: "earth".to_string(),
                to_body_id: "moon".to_string(),
                progress_ticks: 0,
                duration_ticks: 5,
            }
        );
    }

    #[test]
    fn test_advance_tick_increments_progress_and_arrives_at_destination() {
        let mut world = World::from_seed_json(SEED).expect("seed world should be valid");
        world
            .assign_ship_to_route("ship1", "earth-moon")
            .expect("ship should be assignable from Earth");

        for _ in 0..5 {
            world.advance_tick();
        }

        assert_eq!(world.tick, 5);
        assert_eq!(
            world.ships[0].state,
            ShipState::IdleAtBody {
                body_id: "moon".to_string()
            }
        );
    }
}
