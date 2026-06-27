use std::sync::RwLock;

use tauri::State;

use super::{
    error::{TickWorldError, TickWorldTask},
    orchestrator,
    world::{World, WorldSnapshot},
};
use crate::context::fleet::BuildPreview;

/// App-managed world state. A single `RwLock` over the whole `World`:
/// reads (`get_world_snapshot`) take a shared lock, mutations take an
/// exclusive one. Coarse single-lock + global-singleton smell is tracked in
/// docs/techdebt.md (the eventual model is a tick-owning actor).
pub struct TickWorldState {
    world: RwLock<World>,
}

impl TickWorldState {
    pub fn new(world: World) -> Self {
        Self {
            world: RwLock::new(world),
        }
    }
}

#[tauri::command]
#[specta::specta]
pub fn get_world_snapshot(state: State<'_, TickWorldState>) -> Result<WorldSnapshot, String> {
    let world = state
        .world
        .read()
        .map_err(|_| "world state lock poisoned".to_string())?;

    Ok(orchestrator::snapshot(&world))
}

#[tauri::command]
#[specta::specta]
pub fn assign_ship_to_line(
    state: State<'_, TickWorldState>,
    ship_id: String,
    line_id: String,
) -> Result<WorldSnapshot, TickWorldError> {
    let mut world = state.world.write().map_err(|_| {
        tracing::error!("assign_ship_to_line: world state lock poisoned");
        TickWorldTask::UnknownError
    })?;

    Ok(orchestrator::assign_ship_to_line(
        &mut world, &ship_id, &line_id,
    )?)
}

#[tauri::command]
#[specta::specta]
pub fn unassign_ship(
    state: State<'_, TickWorldState>,
    ship_id: String,
) -> Result<WorldSnapshot, TickWorldError> {
    let mut world = state.world.write().map_err(|_| {
        tracing::error!("unassign_ship: world state lock poisoned");
        TickWorldTask::UnknownError
    })?;

    Ok(orchestrator::unassign_ship(&mut world, &ship_id)?)
}

#[tauri::command]
#[specta::specta]
pub fn build_ship(
    state: State<'_, TickWorldState>,
    engine_id: String,
    payload_id: String,
) -> Result<WorldSnapshot, TickWorldError> {
    let mut world = state.world.write().map_err(|_| {
        tracing::error!("build_ship: world state lock poisoned");
        TickWorldTask::UnknownError
    })?;

    Ok(orchestrator::build_ship(
        &mut world,
        &engine_id,
        &payload_id,
    )?)
}

#[tauri::command]
#[specta::specta]
pub fn preview_build(
    state: State<'_, TickWorldState>,
    engine_id: String,
    payload_id: String,
) -> Result<BuildPreview, TickWorldError> {
    let world = state.world.read().map_err(|_| {
        tracing::error!("preview_build: world state lock poisoned");
        TickWorldTask::UnknownError
    })?;

    Ok(orchestrator::preview_build(
        &world,
        &engine_id,
        &payload_id,
    )?)
}

#[tauri::command]
#[specta::specta]
pub fn scrap_ship(
    state: State<'_, TickWorldState>,
    ship_id: String,
) -> Result<WorldSnapshot, TickWorldError> {
    let mut world = state.world.write().map_err(|_| {
        tracing::error!("scrap_ship: world state lock poisoned");
        TickWorldTask::UnknownError
    })?;

    Ok(orchestrator::scrap_ship(&mut world, &ship_id)?)
}

#[tauri::command]
#[specta::specta]
pub fn advance_tick(state: State<'_, TickWorldState>) -> Result<WorldSnapshot, String> {
    let mut world = state
        .world
        .write()
        .map_err(|_| "world state lock poisoned".to_string())?;

    Ok(orchestrator::advance_tick(&mut world))
}
