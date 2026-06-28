use tauri::State;
use tokio::sync::{mpsc, oneshot};

use super::actor::{self, WorldCommand};
use super::error::{TickWorldError, TickWorldTask};
use super::world::{World, WorldSnapshot};
use crate::context::fleet::BuildPreview;

/// Message logged when the world actor's channel is closed — i.e. the owning
/// task is gone. Unrecoverable, surfaced as an opaque internal error (a plain
/// string for the read commands, the typed `UnknownError` for mutating ones).
const ACTOR_UNAVAILABLE: &str = "world actor unavailable";

/// App-managed handle to the world actor. Holds only the command sender — the
/// `World` itself lives inside the single actor task, so there is no lock and
/// no global mutable state reachable from a command.
pub struct TickWorldState {
    tx: mpsc::Sender<WorldCommand>,
}

impl TickWorldState {
    pub fn new(world: World) -> Self {
        Self {
            tx: actor::spawn(world),
        }
    }
}

/// The actor's channel is closed (task gone) — log and map to the typed
/// internal error for the mutating command surface.
fn actor_gone() -> TickWorldError {
    tracing::error!("{ACTOR_UNAVAILABLE}");
    TickWorldTask::UnknownError.into()
}

#[tauri::command]
#[specta::specta]
pub async fn get_world_snapshot(state: State<'_, TickWorldState>) -> Result<WorldSnapshot, String> {
    let tx = state.tx.clone();
    let (reply, rx) = oneshot::channel();
    tx.send(WorldCommand::Snapshot { reply })
        .await
        .map_err(|_| ACTOR_UNAVAILABLE.to_string())?;
    rx.await.map_err(|_| ACTOR_UNAVAILABLE.to_string())
}

#[tauri::command]
#[specta::specta]
pub async fn assign_ship_to_line(
    state: State<'_, TickWorldState>,
    ship_id: String,
    line_id: String,
) -> Result<WorldSnapshot, TickWorldError> {
    let tx = state.tx.clone();
    let (reply, rx) = oneshot::channel();
    tx.send(WorldCommand::Assign {
        ship_id,
        line_id,
        reply,
    })
    .await
    .map_err(|_| actor_gone())?;
    let outcome = rx.await.map_err(|_| actor_gone())?;
    Ok(outcome?)
}

#[tauri::command]
#[specta::specta]
pub async fn unassign_ship(
    state: State<'_, TickWorldState>,
    ship_id: String,
) -> Result<WorldSnapshot, TickWorldError> {
    let tx = state.tx.clone();
    let (reply, rx) = oneshot::channel();
    tx.send(WorldCommand::Unassign { ship_id, reply })
        .await
        .map_err(|_| actor_gone())?;
    let outcome = rx.await.map_err(|_| actor_gone())?;
    Ok(outcome?)
}

#[tauri::command]
#[specta::specta]
pub async fn build_ship(
    state: State<'_, TickWorldState>,
    engine_id: String,
    payload_id: String,
) -> Result<WorldSnapshot, TickWorldError> {
    let tx = state.tx.clone();
    let (reply, rx) = oneshot::channel();
    tx.send(WorldCommand::Build {
        engine_id,
        payload_id,
        reply,
    })
    .await
    .map_err(|_| actor_gone())?;
    let outcome = rx.await.map_err(|_| actor_gone())?;
    Ok(outcome?)
}

#[tauri::command]
#[specta::specta]
pub async fn preview_build(
    state: State<'_, TickWorldState>,
    engine_id: String,
    payload_id: String,
) -> Result<BuildPreview, TickWorldError> {
    let tx = state.tx.clone();
    let (reply, rx) = oneshot::channel();
    tx.send(WorldCommand::Preview {
        engine_id,
        payload_id,
        reply,
    })
    .await
    .map_err(|_| actor_gone())?;
    let outcome = rx.await.map_err(|_| actor_gone())?;
    Ok(outcome?)
}

#[tauri::command]
#[specta::specta]
pub async fn scrap_ship(
    state: State<'_, TickWorldState>,
    ship_id: String,
) -> Result<WorldSnapshot, TickWorldError> {
    let tx = state.tx.clone();
    let (reply, rx) = oneshot::channel();
    tx.send(WorldCommand::Scrap { ship_id, reply })
        .await
        .map_err(|_| actor_gone())?;
    let outcome = rx.await.map_err(|_| actor_gone())?;
    Ok(outcome?)
}

#[tauri::command]
#[specta::specta]
pub async fn advance_tick(state: State<'_, TickWorldState>) -> Result<WorldSnapshot, String> {
    let tx = state.tx.clone();
    let (reply, rx) = oneshot::channel();
    tx.send(WorldCommand::AdvanceTick { reply })
        .await
        .map_err(|_| ACTOR_UNAVAILABLE.to_string())?;
    rx.await.map_err(|_| ACTOR_UNAVAILABLE.to_string())
}
