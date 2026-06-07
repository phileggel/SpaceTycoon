use anyhow::{Context, Result};

use super::world::{World, WorldSnapshot};
use crate::context::logistics::LogisticsError;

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

/// Snapshot for the player ship. Infallible in practice — `PLAYER_SHIP_ID`
/// is an invariant of every loaded world — so the command boundary can
/// return the domain `LogisticsError` cleanly without an anyhow seam.
fn player_snapshot(world: &World) -> WorldSnapshot {
    world
        .snapshot_for_ship(PLAYER_SHIP_ID)
        .expect("player ship is always present in a loaded world")
}

pub fn assign_ship_to_line(
    world: &mut World,
    ship_id: &str,
    line_id: &str,
) -> Result<WorldSnapshot, LogisticsError> {
    world.assign_ship_to_line(ship_id, line_id)?;
    Ok(player_snapshot(world))
}

pub fn unassign_ship(world: &mut World, ship_id: &str) -> Result<WorldSnapshot, LogisticsError> {
    world.unassign_ship(ship_id)?;
    Ok(player_snapshot(world))
}

pub fn advance_tick(world: &mut World) -> Result<WorldSnapshot> {
    world.advance_tick();
    snapshot(world)
}
