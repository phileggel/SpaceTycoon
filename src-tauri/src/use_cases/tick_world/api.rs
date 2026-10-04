use tauri::State;
use tokio::sync::{mpsc, oneshot, watch};

use super::actor::WorldCommand;
use super::error::{TickWorldError, TickWorldTask};
use super::speed::{change_speed, SimSpeed, SpeedControl};
use super::world::WorldSnapshot;
use crate::context::fleet::BuildPreview;

/// Message logged when the world actor's channel is closed — i.e. the owning
/// task is gone. Unrecoverable, surfaced as an opaque internal error (a plain
/// string for the read commands, the typed `UnknownError` for mutating ones).
const ACTOR_UNAVAILABLE: &str = "world actor unavailable";

/// App-managed handle to the engine. Holds only senders — the `World` lives
/// inside the actor task and the speed control lives in the channel the
/// scheduler watches — so there is no lock and no global mutable state
/// reachable from a command.
pub struct TickWorldState {
    cmd_tx: mpsc::Sender<WorldCommand>,
    speed_tx: watch::Sender<SpeedControl>,
}

impl TickWorldState {
    pub fn new(cmd_tx: mpsc::Sender<WorldCommand>, speed_tx: watch::Sender<SpeedControl>) -> Self {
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

/// The scheduler's end of the speed channel is closed (task gone) — log and
/// map to the typed internal error.
fn scheduler_gone() -> TickWorldError {
    tracing::error!("scheduler unavailable");
    TickWorldTask::UnknownError.into()
}

/// Select the simulation speed (ENG-030) and return the speed the world now
/// runs at. The scheduler watches it and retunes its cadence; `Pause` stops
/// ticks. Fails only if the scheduler task is gone, which is unrecoverable.
#[tauri::command]
#[specta::specta]
pub fn set_sim_speed(
    state: State<'_, TickWorldState>,
    speed: SimSpeed,
) -> Result<SimSpeed, String> {
    change_speed(&state.speed_tx, |control| control.select(speed))
        .ok_or_else(|| "scheduler unavailable".to_string())
}

/// The player starts composing a ship: the world pauses (SHB-064). Returns the
/// speed the world now runs at.
#[tauri::command]
#[specta::specta]
pub fn begin_build(state: State<'_, TickWorldState>) -> Result<SimSpeed, TickWorldError> {
    change_speed(&state.speed_tx, SpeedControl::begin_build).ok_or_else(scheduler_gone)
}

/// The player leaves the build, built or cancelled: the speed selected before
/// is back (SHB-065). Returns the speed the world now runs at. Safe to call
/// when no build is open: a view that has just started says so this way, so a
/// reload during a build cannot leave the world paused for nobody.
#[tauri::command]
#[specta::specta]
pub fn end_build(state: State<'_, TickWorldState>) -> Result<SimSpeed, TickWorldError> {
    change_speed(&state.speed_tx, SpeedControl::end_build).ok_or_else(scheduler_gone)
}
