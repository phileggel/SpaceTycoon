use anyhow::{Context, Result};

use super::world::{World, WorldSnapshot};

const V0_WORLD_SEED: &str = include_str!("../../../../assets/data/v0_world.json");

/// V0 has a single player ship hardcoded by id. Expands to a real
/// "currently selected ship" once fleet management lands.
const PLAYER_SHIP_ID: &str = "ship1";

pub fn load_initial_world() -> Result<World> {
    World::from_seed_json(V0_WORLD_SEED).context("loading V0 world seed")
}

pub fn snapshot(world: &World) -> Result<WorldSnapshot> {
    world
        .snapshot_for_ship(PLAYER_SHIP_ID)
        .context("building world snapshot")
}

pub fn assign_ship_to_route(
    world: &mut World,
    ship_id: &str,
    route_id: &str,
) -> Result<WorldSnapshot> {
    world
        .assign_ship_to_route(ship_id, route_id)
        .context("assigning ship to route")?;
    snapshot(world)
}

pub fn advance_tick(world: &mut World) -> Result<WorldSnapshot> {
    world.advance_tick();
    snapshot(world)
}
