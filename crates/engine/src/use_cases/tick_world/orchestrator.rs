use anyhow::{Context, Result};

use super::world::{World, WorldSnapshot};
use crate::context::fleet::{BuildPreview, FleetError};
use crate::context::logistics::LogisticsError;

const V0_WORLD_SEED: &str = include_str!("../../../../../assets/data/v0_world.json");

pub fn load_initial_world() -> Result<World> {
    World::from_seed_json(V0_WORLD_SEED).context("loading V0 world seed")
}

pub fn snapshot(world: &World) -> WorldSnapshot {
    world.snapshot()
}

pub fn assign_ship_to_line(
    world: &mut World,
    ship_id: &str,
    line_id: &str,
) -> Result<WorldSnapshot, LogisticsError> {
    world.assign_ship_to_line(ship_id, line_id)?;
    Ok(world.snapshot())
}

pub fn unassign_ship(world: &mut World, ship_id: &str) -> Result<WorldSnapshot, LogisticsError> {
    world.unassign_ship(ship_id)?;
    Ok(world.snapshot())
}

pub fn advance_tick(world: &mut World) -> WorldSnapshot {
    world.advance_tick();
    world.snapshot()
}

pub fn build_ship(
    world: &mut World,
    engine_id: &str,
    payload_id: &str,
) -> Result<WorldSnapshot, FleetError> {
    world.build_ship(engine_id, payload_id)?;
    Ok(world.snapshot())
}

pub fn preview_build(
    world: &World,
    engine_id: &str,
    payload_id: &str,
) -> Result<BuildPreview, FleetError> {
    world.preview_build(engine_id, payload_id)
}

pub fn scrap_ship(world: &mut World, ship_id: &str) -> Result<WorldSnapshot, FleetError> {
    world.scrap_ship(ship_id)?;
    Ok(world.snapshot())
}
