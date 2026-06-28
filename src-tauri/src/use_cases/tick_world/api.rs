use tauri::State;
use tokio::sync::{mpsc, oneshot, watch};

use super::actor::WorldCommand;
use super::error::{TickWorldError, TickWorldTask};
use super::speed::SimSpeed;
use super::world::WorldSnapshot;
use crate::context::fleet::BuildPreview;

/// Message logged when the world actor's channel is closed — i.e. the owning
/// task is gone. Unrecoverable, surfaced as an opaque internal error (a plain
/// string for the read commands, the typed `UnknownError` for mutating ones).
const ACTOR_UNAVAILABLE: &str = "world actor unavailable";

/// App-managed handle to the engine. Holds only senders — the `World` lives
/// inside the actor task and the speed lives in the scheduler — so there is no
/// lock and no global mutable state reachable from a command.
pub struct TickWorldState {
    cmd_tx: mpsc::Sender<WorldCommand>,
    speed_tx: watch::Sender<SimSpeed>,
}

impl TickWorldState {
    pub fn new(cmd_tx: mpsc::Sender<WorldCommand>, speed_tx: watch::Sender<SimSpeed>) -> Self {
        Self { cmd_tx, speed_tx }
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
    let tx = state.cmd_tx.clone();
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
) -> Result<(), TickWorldError> {
    let tx = state.cmd_tx.clone();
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
) -> Result<(), TickWorldError> {
    let tx = state.cmd_tx.clone();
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
) -> Result<(), TickWorldError> {
    let tx = state.cmd_tx.clone();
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
    let tx = state.cmd_tx.clone();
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
) -> Result<(), TickWorldError> {
    let tx = state.cmd_tx.clone();
    let (reply, rx) = oneshot::channel();
    tx.send(WorldCommand::Scrap { ship_id, reply })
        .await
        .map_err(|_| actor_gone())?;
    let outcome = rx.await.map_err(|_| actor_gone())?;
    Ok(outcome?)
}

/// Set the simulation speed (ENG-030). The scheduler watches this value and
/// retunes its cadence; `Pause` stops ticks. Fails only if the scheduler task
/// is gone, which is unrecoverable.
#[tauri::command]
#[specta::specta]
pub fn set_sim_speed(state: State<'_, TickWorldState>, speed: SimSpeed) -> Result<(), String> {
    state
        .speed_tx
        .send(speed)
        .map_err(|_| "scheduler unavailable".to_string())
}
