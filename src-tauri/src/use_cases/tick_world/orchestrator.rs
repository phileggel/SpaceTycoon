use anyhow::{Context, Result};

use super::world::World;

const V0_WORLD_SEED: &str = include_str!("../../../../assets/data/v0_world.json");

pub fn load_initial_world() -> Result<World> {
    World::from_seed_json(V0_WORLD_SEED).context("loading V0 world seed")
}

pub fn assign_ship_to_route(world: &mut World, ship_id: &str, route_id: &str) -> Result<World> {
    world
        .assign_ship_to_route(ship_id, route_id)
        .context("assigning ship to route")?;
    Ok(world.clone())
}

pub fn advance_tick(world: &mut World) -> World {
    world.advance_tick();
    world.clone()
}
