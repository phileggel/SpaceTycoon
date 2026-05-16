use std::sync::Mutex;

use tauri::State;

use super::{
    orchestrator,
    world::{World, WorldSnapshot},
};

pub struct TickWorldState {
    world: Mutex<World>,
}

impl TickWorldState {
    pub fn new(world: World) -> Self {
        Self {
            world: Mutex::new(world),
        }
    }
}

#[tauri::command]
#[specta::specta]
pub fn get_world_snapshot(state: State<'_, TickWorldState>) -> Result<WorldSnapshot, String> {
    let world = state
        .world
        .lock()
        .map_err(|_| "world state lock poisoned".to_string())?;

    orchestrator::snapshot(&world).map_err(|error| error.to_string())
}

#[tauri::command]
#[specta::specta]
pub fn assign_ship_to_route(
    state: State<'_, TickWorldState>,
    ship_id: String,
    route_id: String,
) -> Result<WorldSnapshot, String> {
    let mut world = state
        .world
        .lock()
        .map_err(|_| "world state lock poisoned".to_string())?;

    orchestrator::assign_ship_to_route(&mut world, &ship_id, &route_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
#[specta::specta]
pub fn advance_tick(state: State<'_, TickWorldState>) -> Result<WorldSnapshot, String> {
    let mut world = state
        .world
        .lock()
        .map_err(|_| "world state lock poisoned".to_string())?;

    orchestrator::advance_tick(&mut world).map_err(|error| error.to_string())
}
