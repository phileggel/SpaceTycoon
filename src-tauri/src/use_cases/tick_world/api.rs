use tauri::State;
use tokio::sync::{mpsc, oneshot, watch};

use super::actor::WorldCommand;
use super::error::{TickWorldError, TickWorldTask};
use super::speed::{change_speed, Cadence, SimSpeed, SpeedControl, TickRates};
use super::{SavedGame, World, WorldSnapshot};
use spacetycoon_engine::context::fleet::BuildPreview;

/// App-managed handle to the engine. Holds only senders — the `World` lives
/// inside the actor task and the speed control lives in the channel the
/// scheduler watches — so there is no lock and no global mutable state
/// reachable from a command. `tick_rates` is the fixed table the scheduler
/// ticks by, kept to answer each speed with its tick period (ENG-032).
pub struct TickWorldState {
    cmd_tx: mpsc::Sender<WorldCommand>,
    speed_tx: watch::Sender<SpeedControl>,
    tick_rates: TickRates,
}

impl TickWorldState {
    pub fn new(
        cmd_tx: mpsc::Sender<WorldCommand>,
        speed_tx: watch::Sender<SpeedControl>,
        tick_rates: TickRates,
    ) -> Self {
        Self {
            cmd_tx,
            speed_tx,
            tick_rates,
        }
    }

    /// Apply `change` to the speed control and answer the cadence the world
    /// now runs at (ENG-032); the typed internal error when the scheduler is
    /// gone.
    fn change_cadence(
        &self,
        change: impl FnOnce(&mut SpeedControl),
    ) -> Result<Cadence, TickWorldError> {
        change_speed(&self.speed_tx, change)
            .map(|speed| self.tick_rates.cadence(speed))
            .ok_or_else(scheduler_gone)
    }

    /// The game as it would be saved now, read by the looper between two
    /// messages (SAV-010).
    pub async fn export(&self) -> Result<SavedGame, TickWorldTask> {
        let (reply, rx) = oneshot::channel();
        self.cmd_tx
            .send(WorldCommand::Export { reply })
            .await
            .map_err(|_| looper_gone())?;
        rx.await.map_err(|_| looper_gone())
    }

    /// Replace the running world with a loaded one (SAV-020). The world is
    /// paused first, outside any build, so no tick lands on the loaded world
    /// before the player picks a speed. Answers the cadence it now runs at.
    pub async fn restore(&self, world: World) -> Result<Cadence, TickWorldTask> {
        let paused = self
            .change_cadence(|control| *control = SpeedControl::default())
            .map_err(|_| TickWorldTask::UnknownError)?;
        let (reply, rx) = oneshot::channel();
        self.cmd_tx
            .send(WorldCommand::Restore {
                world: Box::new(world),
                reply,
            })
            .await
            .map_err(|_| looper_gone())?;
        rx.await.map_err(|_| looper_gone())?;
        Ok(paused)
    }

    /// The player picks a speed (ENG-030).
    pub fn select_speed(&self, speed: SimSpeed) -> Result<Cadence, TickWorldError> {
        self.change_cadence(|control| control.select(speed))
    }

    /// The player starts composing a ship (SHB-064).
    pub fn begin_composing(&self) -> Result<Cadence, TickWorldError> {
        self.change_cadence(SpeedControl::begin_build)
    }

    /// The player stops composing a ship (SHB-065).
    pub fn end_composing(&self) -> Result<Cadence, TickWorldError> {
        self.change_cadence(SpeedControl::end_build)
    }

    /// Ask the looper for the current world; the typed internal error when it
    /// is gone.
    async fn snapshot(&self) -> Result<WorldSnapshot, TickWorldError> {
        let (reply, rx) = oneshot::channel();
        self.cmd_tx
            .send(WorldCommand::Snapshot { reply })
            .await
            .map_err(|_| actor_gone())?;
        rx.await.map_err(|_| actor_gone())
    }
}

/// The actor's channel is closed — the owning task is gone, which nothing
/// recovers from. Log and map to the typed internal error.
fn actor_gone() -> TickWorldError {
    looper_gone().into()
}

fn looper_gone() -> TickWorldTask {
    tracing::error!("world actor unavailable");
    TickWorldTask::UnknownError
}

#[tauri::command]
#[specta::specta]
pub async fn get_world_snapshot(
    state: State<'_, TickWorldState>,
) -> Result<WorldSnapshot, TickWorldError> {
    state.snapshot().await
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

/// Select the simulation speed (ENG-030) and return the cadence the world now
/// runs at. The scheduler watches it and retunes its cadence; `Pause` stops
/// ticks. Fails only if the scheduler task is gone, which is unrecoverable.
#[tauri::command]
#[specta::specta]
pub fn set_sim_speed(
    state: State<'_, TickWorldState>,
    speed: SimSpeed,
) -> Result<Cadence, TickWorldError> {
    state.select_speed(speed)
}

/// The player starts composing a ship: the world pauses (SHB-064). Returns the
/// cadence the world now runs at.
#[tauri::command]
#[specta::specta]
pub fn begin_build(state: State<'_, TickWorldState>) -> Result<Cadence, TickWorldError> {
    state.begin_composing()
}

/// The player leaves the build, built or cancelled: the speed selected before
/// is back (SHB-065). Returns the cadence the world now runs at. Safe to call
/// when no build is open: a view that has just started says so this way, so a
/// reload during a build cannot leave the world paused for nobody.
#[tauri::command]
#[specta::specta]
pub fn end_build(state: State<'_, TickWorldState>) -> Result<Cadence, TickWorldError> {
    state.end_composing()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::use_cases::tick_world::speed::Cadence;

    type Channels = (mpsc::Receiver<WorldCommand>, watch::Receiver<SpeedControl>);

    fn state() -> (TickWorldState, Channels) {
        let (cmd_tx, cmd_rx) = mpsc::channel(1);
        let (speed_tx, speed_rx) = watch::channel(SpeedControl::default());
        let tick_rates: TickRates =
            serde_json::from_str(r#"{ "pause": 0, "slow": 1, "medium": 2, "fast": 4 }"#)
                .expect("valid rates");
        (
            TickWorldState::new(cmd_tx, speed_tx, tick_rates),
            (cmd_rx, speed_rx),
        )
    }

    fn is_unknown_error(error: &TickWorldError) -> bool {
        matches!(error, TickWorldError::Task(TickWorldTask::UnknownError))
    }

    // ENG-032: each change of cadence answers the effective speed with its
    // tick period, none while the world is paused.
    #[test]
    fn test_change_cadence_answers_the_effective_speed_and_its_tick_period() {
        let (state, _channels) = state();
        let medium = Cadence {
            speed: SimSpeed::Medium,
            tick_period_ms: Some(500),
            speeds: SimSpeed::ALL.to_vec(),
        };
        let paused = Cadence {
            speed: SimSpeed::Pause,
            tick_period_ms: None,
            speeds: SimSpeed::ALL.to_vec(),
        };
        let selected = state.change_cadence(|control| control.select(SimSpeed::Medium));
        assert_eq!(selected.ok(), Some(medium.clone()));
        let building = state.change_cadence(SpeedControl::begin_build);
        assert_eq!(building.ok(), Some(paused));
        let resumed = state.change_cadence(SpeedControl::end_build);
        assert_eq!(resumed.ok(), Some(medium));
    }

    // A dead scheduler is the typed internal error, not a string.
    #[test]
    fn test_change_cadence_reports_a_gone_scheduler_as_unknown_error() {
        let (state, (_cmd_rx, speed_rx)) = state();
        drop(speed_rx);
        let error = state
            .change_cadence(SpeedControl::end_build)
            .expect_err("the scheduler is gone");
        assert!(is_unknown_error(&error), "got: {error:?}");
    }

    // A dead looper is the typed internal error, whether it is gone before the
    // request or drops it unanswered.
    #[tokio::test]
    async fn test_snapshot_reports_a_gone_looper_as_unknown_error() {
        let (state, (cmd_rx, _speed_rx)) = state();
        drop(cmd_rx);
        let error = state.snapshot().await.expect_err("the looper is gone");
        assert!(is_unknown_error(&error), "got: {error:?}");

        let (state, (mut cmd_rx, _speed_rx)) = super::tests::state();
        let looper = tokio::spawn(async move {
            // Receive the request and drop it without replying.
            let _ = cmd_rx.recv().await;
        });
        let error = state.snapshot().await.expect_err("the request was dropped");
        assert!(is_unknown_error(&error), "got: {error:?}");
        looper.await.expect("looper task");
    }

    // The commands themselves, through the `State` Tauri hands them: a dead
    // looper or scheduler reaches the wire as the typed internal error.
    #[tokio::test]
    async fn test_commands_report_dead_tasks_as_unknown_error() {
        use tauri::Manager;
        let (state, (cmd_rx, speed_rx)) = state();
        drop(cmd_rx);
        drop(speed_rx);
        let app = tauri::test::mock_app();
        app.manage(state);

        let snapshot = get_world_snapshot(app.state()).await;
        assert!(is_unknown_error(&snapshot.expect_err("the looper is gone")));
        let selected = set_sim_speed(app.state(), SimSpeed::Fast);
        assert!(is_unknown_error(
            &selected.expect_err("the scheduler is gone")
        ));
        let begun = begin_build(app.state());
        assert!(is_unknown_error(&begun.expect_err("the scheduler is gone")));
        let ended = end_build(app.state());
        assert!(is_unknown_error(&ended.expect_err("the scheduler is gone")));
    }

    // The speed commands answer the cadence through the same `State`.
    #[test]
    fn test_speed_commands_answer_the_cadence() {
        use tauri::Manager;
        let (state, _channels) = state();
        let app = tauri::test::mock_app();
        app.manage(state);

        let selected = set_sim_speed(app.state(), SimSpeed::Slow).expect("scheduler alive");
        assert_eq!(selected.tick_period_ms, Some(1000));
        let begun = begin_build(app.state()).expect("scheduler alive");
        assert_eq!(begun.speed, SimSpeed::Pause);
        let ended = end_build(app.state()).expect("scheduler alive");
        assert_eq!(ended.speed, SimSpeed::Slow);
    }
}
