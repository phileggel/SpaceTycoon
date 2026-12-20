//! What a shell asks of the running world. Every method is a thin sender over the
//! looper's queue or the scheduler's speed channel.

use tokio::sync::{mpsc, oneshot, watch};

use spacetycoon_engine::context::fleet::BuildPreview;
use spacetycoon_engine::use_cases::tick_world::{
    Cadence, SavedGame, SimSpeed, SpeedControl, TickRates, World, WorldSnapshot,
};

use crate::actor::WorldCommand;
use crate::error::{TickWorldError, TickWorldTask};

/// The handle to the world. Holds only senders — the `World` lives inside the
/// actor task and the speed control lives in the channel the scheduler watches —
/// so there is no lock and no global mutable state reachable from a command.
/// `tick_rates` is the fixed table the scheduler ticks by, kept to answer each
/// speed with its tick period (ENG-032).
pub struct WorldHandle {
    cmd_tx: mpsc::Sender<WorldCommand>,
    speed_tx: watch::Sender<SpeedControl>,
    tick_rates: TickRates,
}

impl WorldHandle {
    pub(crate) fn new(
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

    /// Queue a command and wait for the looper's reply; the typed internal error
    /// when the looper is gone, before the command or before its answer.
    async fn ask<T>(
        &self,
        command: impl FnOnce(oneshot::Sender<T>) -> WorldCommand,
    ) -> Result<T, TickWorldTask> {
        let (reply, answer) = oneshot::channel();
        self.cmd_tx
            .send(command(reply))
            .await
            .map_err(|_| looper_gone())?;
        answer.await.map_err(|_| looper_gone())
    }

    /// Apply `change` to the speed control and answer the cadence the world
    /// now runs at (ENG-032); the typed internal error when the scheduler is
    /// gone.
    fn change_cadence(
        &self,
        change: impl FnOnce(&mut SpeedControl),
    ) -> Result<Cadence, TickWorldTask> {
        change_speed(&self.speed_tx, change)
            .map(|speed| self.tick_rates.cadence(speed))
            .ok_or_else(scheduler_gone)
    }

    /// The world as it is now.
    pub async fn snapshot(&self) -> Result<WorldSnapshot, TickWorldError> {
        Ok(self.ask(|reply| WorldCommand::Snapshot { reply }).await?)
    }

    /// The player puts a ship on a line.
    pub async fn assign_ship_to_line(
        &self,
        ship_id: String,
        line_id: String,
    ) -> Result<(), TickWorldError> {
        let asked = self.ask(|reply| WorldCommand::Assign {
            ship_id,
            line_id,
            reply,
        });
        Ok(asked.await??)
    }

    /// The player takes a ship off its line.
    pub async fn unassign_ship(&self, ship_id: String) -> Result<(), TickWorldError> {
        let asked = self.ask(|reply| WorldCommand::Unassign { ship_id, reply });
        Ok(asked.await??)
    }

    /// The player builds a ship (SHB-015).
    pub async fn build_ship(
        &self,
        engine_id: String,
        payload_id: String,
    ) -> Result<(), TickWorldError> {
        let asked = self.ask(|reply| WorldCommand::Build {
            engine_id,
            payload_id,
            reply,
        });
        Ok(asked.await??)
    }

    /// What building a ship would give and cost.
    pub async fn preview_build(
        &self,
        engine_id: String,
        payload_id: String,
    ) -> Result<BuildPreview, TickWorldError> {
        let asked = self.ask(|reply| WorldCommand::Preview {
            engine_id,
            payload_id,
            reply,
        });
        Ok(asked.await??)
    }

    /// The player scraps a ship.
    pub async fn scrap_ship(&self, ship_id: String) -> Result<(), TickWorldError> {
        let asked = self.ask(|reply| WorldCommand::Scrap { ship_id, reply });
        Ok(asked.await??)
    }

    /// The player picks a speed (ENG-030).
    pub fn select_speed(&self, speed: SimSpeed) -> Result<Cadence, TickWorldError> {
        Ok(self.change_cadence(|control| control.select(speed))?)
    }

    /// The player starts composing a ship (SHB-064).
    pub fn begin_composing(&self) -> Result<Cadence, TickWorldError> {
        Ok(self.change_cadence(SpeedControl::begin_build)?)
    }

    /// The player stops composing a ship (SHB-065).
    pub fn end_composing(&self) -> Result<Cadence, TickWorldError> {
        Ok(self.change_cadence(SpeedControl::end_build)?)
    }

    /// The game as it would be saved now, read by the looper between two
    /// messages (SAV-010).
    pub(crate) async fn export(&self) -> Result<SavedGame, TickWorldTask> {
        self.ask(|reply| WorldCommand::Export { reply }).await
    }

    /// Replace the running world with a loaded one (SAV-020). The world is
    /// paused first, outside any build, so no tick lands on the loaded world
    /// before the player picks a speed. Answers the cadence it now runs at.
    pub(crate) async fn restore(&self, world: World) -> Result<Cadence, TickWorldTask> {
        let paused = self.change_cadence(|control| *control = SpeedControl::default())?;
        let world = Box::new(world);
        self.ask(|reply| WorldCommand::Restore { world, reply })
            .await?;
        Ok(paused)
    }
}

/// The looper is gone, which nothing recovers from.
fn looper_gone() -> TickWorldTask {
    tracing::error!("world actor unavailable");
    TickWorldTask::UnknownError
}

/// The scheduler's end of the speed channel is closed: it is gone.
fn scheduler_gone() -> TickWorldTask {
    tracing::error!("scheduler unavailable");
    TickWorldTask::UnknownError
}

/// Apply `change` to the speed control and return the speed the world now runs
/// at. The scheduler is woken only when that speed changed. `None` when the
/// scheduler is gone (its end of the channel is closed).
fn change_speed(
    speed_tx: &watch::Sender<SpeedControl>,
    change: impl FnOnce(&mut SpeedControl),
) -> Option<SimSpeed> {
    if speed_tx.is_closed() {
        return None;
    }
    // Read the result under the same lock as the change, so the speed returned
    // is the one this call produced even if another command follows at once.
    let mut now = SimSpeed::Pause;
    speed_tx.send_if_modified(|control| {
        let before = control.effective();
        change(control);
        now = control.effective();
        now != before
    });
    Some(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    type Channels = (mpsc::Receiver<WorldCommand>, watch::Receiver<SpeedControl>);

    fn state() -> (WorldHandle, Channels) {
        let (cmd_tx, cmd_rx) = mpsc::channel(1);
        let (speed_tx, speed_rx) = watch::channel(SpeedControl::default());
        let tick_rates: TickRates =
            serde_json::from_str(r#"{ "pause": 0, "slow": 1, "medium": 2, "fast": 4 }"#)
                .expect("valid rates");
        (
            WorldHandle::new(cmd_tx, speed_tx, tick_rates),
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
        assert_eq!(error, TickWorldTask::UnknownError);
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

    // The scheduler is told only when the speed the world runs at changes.
    #[test]
    fn test_change_speed_reports_the_effective_speed_and_notifies_on_change_only() {
        let (tx, mut rx) = watch::channel(SpeedControl::default());
        rx.mark_unchanged();

        assert_eq!(
            change_speed(&tx, |c| c.select(SimSpeed::Medium)),
            Some(SimSpeed::Medium)
        );
        assert!(rx.has_changed().expect("open"));
        rx.mark_unchanged();

        assert_eq!(
            change_speed(&tx, SpeedControl::begin_build),
            Some(SimSpeed::Pause)
        );
        assert!(rx.has_changed().expect("open"));
        rx.mark_unchanged();

        // Still composing: selecting another speed does not move the world.
        assert_eq!(
            change_speed(&tx, |c| c.select(SimSpeed::Fast)),
            Some(SimSpeed::Pause)
        );
        assert!(!rx.has_changed().expect("open"));

        assert_eq!(
            change_speed(&tx, SpeedControl::end_build),
            Some(SimSpeed::Fast)
        );
        assert!(rx.has_changed().expect("open"));
    }

    // SHB-067/068: a view that starts ends any composing; with none in effect
    // that answers the current speed and wakes nobody.
    #[test]
    fn test_change_speed_end_build_with_no_build_open_changes_nothing() {
        let (tx, mut rx) = watch::channel(SpeedControl::default());
        change_speed(&tx, |c| c.select(SimSpeed::Slow));
        rx.mark_unchanged();

        assert_eq!(
            change_speed(&tx, SpeedControl::end_build),
            Some(SimSpeed::Slow)
        );
        assert!(!rx.has_changed().expect("open"));
    }

    // A closed channel means the scheduler is gone: nothing can change.
    #[test]
    fn test_change_speed_reports_a_gone_scheduler() {
        let (tx, rx) = watch::channel(SpeedControl::default());
        drop(rx);
        assert_eq!(change_speed(&tx, |c| c.select(SimSpeed::Fast)), None);
    }
}
