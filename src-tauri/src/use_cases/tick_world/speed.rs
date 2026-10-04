//! Player-chosen simulation speed. The enum is the player's *intent* about how
//! fast the world should advance; mapping a speed to a concrete tick rate (Hz)
//! is the scheduler's job (ENG-030). `Pause` emits no ticks.

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

/// The four sim speeds the player can select. Decoupled from the render clock:
/// this controls only how often the scheduler enqueues a `Tick` (ENG-021/030).
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum SimSpeed {
    Pause,
    Slow,
    Medium,
    Fast,
}

/// The speed the player selected, and whether a ship is being composed. The
/// scheduler runs the world at `effective()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeedControl {
    selected: SimSpeed,
    building: bool,
}

impl Default for SpeedControl {
    /// The game starts paused, outside the build view.
    fn default() -> Self {
        Self {
            selected: SimSpeed::Pause,
            building: false,
        }
    }
}

impl SpeedControl {
    /// The player picks a speed (ENG-030). While a ship is being composed it
    /// takes effect when the build ends.
    pub fn select(&mut self, speed: SimSpeed) {
        self.selected = speed;
    }

    /// The player starts composing a ship: the world stops (SHB-064).
    pub fn begin_build(&mut self) {
        self.building = true;
    }

    /// The player leaves the build: the selected speed is back (SHB-065).
    pub fn end_build(&mut self) {
        self.building = false;
    }

    /// The speed the world runs at: paused while a ship is being composed,
    /// the selected speed otherwise.
    pub fn effective(&self) -> SimSpeed {
        if self.building {
            SimSpeed::Pause
        } else {
            self.selected
        }
    }
}

/// Apply `change` to the speed control and return the speed the world now runs
/// at. The scheduler is woken only when that speed changed. `None` when the
/// scheduler is gone (its end of the channel is closed).
pub fn change_speed(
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
    use tokio::sync::watch;

    // ENG-030: the world runs at the speed the player selected.
    #[test]
    fn test_effective_speed_is_the_selected_one() {
        let mut control = SpeedControl::default();
        assert_eq!(control.effective(), SimSpeed::Pause);
        control.select(SimSpeed::Fast);
        assert_eq!(control.effective(), SimSpeed::Fast);
    }

    // SHB-064: composing a ship pauses the world, whatever speed was selected.
    #[test]
    fn test_begin_build_pauses_the_world() {
        let mut control = SpeedControl::default();
        control.select(SimSpeed::Medium);
        control.begin_build();
        assert_eq!(control.effective(), SimSpeed::Pause);
    }

    // SHB-065: leaving the build brings back the speed selected before it.
    #[test]
    fn test_end_build_restores_the_speed_selected_before() {
        let mut control = SpeedControl::default();
        control.select(SimSpeed::Medium);
        control.begin_build();
        control.end_build();
        assert_eq!(control.effective(), SimSpeed::Medium);
    }

    // SHB-064: a speed selected while composing applies once the build ends.
    #[test]
    fn test_select_during_build_applies_after_the_build() {
        let mut control = SpeedControl::default();
        control.select(SimSpeed::Slow);
        control.begin_build();
        control.select(SimSpeed::Fast);
        assert_eq!(control.effective(), SimSpeed::Pause);
        control.end_build();
        assert_eq!(control.effective(), SimSpeed::Fast);
    }

    // SHB-067: composing is a single state.
    #[test]
    fn test_begin_and_end_build_are_idempotent() {
        let mut control = SpeedControl::default();
        control.select(SimSpeed::Slow);
        control.end_build();
        assert_eq!(control.effective(), SimSpeed::Slow);
        control.begin_build();
        control.begin_build();
        control.end_build();
        assert_eq!(control.effective(), SimSpeed::Slow);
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
