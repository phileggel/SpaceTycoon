//! Player-chosen simulation speed. The enum is the player's *intent* about how
//! fast the world should advance; `TickRates` maps a speed to the time between
//! two ticks (ENG-030), which the scheduler keeps and every speed answer
//! reports (ENG-032). `Pause` emits no ticks.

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

impl SimSpeed {
    /// The speeds the player can select, in the order the control shows them.
    pub const ALL: [SimSpeed; 4] = [
        SimSpeed::Pause,
        SimSpeed::Slow,
        SimSpeed::Medium,
        SimSpeed::Fast,
    ];
}

/// Tick rate per speed, in whole Hz, from the balance config (ENG-030). `0`
/// means "no ticks". The rates divide 1000, so each period is whole
/// milliseconds.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
pub struct TickRates {
    pause: u32,
    slow: u32,
    medium: u32,
    fast: u32,
}

impl TickRates {
    fn hz(self, speed: SimSpeed) -> u32 {
        match speed {
            SimSpeed::Pause => self.pause,
            SimSpeed::Slow => self.slow,
            SimSpeed::Medium => self.medium,
            SimSpeed::Fast => self.fast,
        }
    }

    /// The time between two ticks at `speed`, in milliseconds, or `None` when
    /// no tick is emitted. Never zero: a rate above 1000 Hz ticks every
    /// millisecond.
    pub fn period_ms(self, speed: SimSpeed) -> Option<u32> {
        // Pause emits no ticks structurally — never dependent on the config
        // value (ENG-030). Any other speed configured to 0 Hz also parks.
        if matches!(speed, SimSpeed::Pause) {
            return None;
        }
        match self.hz(speed) {
            0 => None,
            hz => Some((1000 / hz).max(1)),
        }
    }

    /// `speed` with its tick period, as a speed command answers it (ENG-032).
    pub fn cadence(self, speed: SimSpeed) -> Cadence {
        Cadence {
            speed,
            tick_period_ms: self.period_ms(speed),
            speeds: SimSpeed::ALL.to_vec(),
        }
    }
}

/// The speed the world runs at and the time between two of its ticks, `None`
/// when it emits none (ENG-032). Wire-out only.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, specta::Type)]
pub struct Cadence {
    pub speed: SimSpeed,
    pub tick_period_ms: Option<u32>,
    /// Every speed the player can select, in display order (ENG-034).
    pub speeds: Vec<SimSpeed>,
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

    fn rates() -> TickRates {
        TickRates {
            pause: 0,
            slow: 1,
            medium: 2,
            fast: 4,
        }
    }

    // ENG-030: each speed's rate gives the time between two ticks; pause has none.
    #[test]
    fn test_period_ms_follows_the_rate_of_each_speed() {
        assert_eq!(rates().period_ms(SimSpeed::Pause), None);
        assert_eq!(rates().period_ms(SimSpeed::Slow), Some(1000));
        assert_eq!(rates().period_ms(SimSpeed::Medium), Some(500));
        assert_eq!(rates().period_ms(SimSpeed::Fast), Some(250));
    }

    // ENG-030: pause emits no tick whatever the config says, and so does a
    // speed configured at 0 Hz.
    #[test]
    fn test_period_ms_is_none_when_no_tick_is_emitted() {
        let odd = TickRates {
            pause: 4,
            slow: 0,
            ..rates()
        };
        assert_eq!(odd.period_ms(SimSpeed::Pause), None);
        assert_eq!(odd.period_ms(SimSpeed::Slow), None);
    }

    // The scheduler's interval cannot be zero: a rate above 1000 Hz is held
    // at one tick per millisecond.
    #[test]
    fn test_period_ms_is_never_zero() {
        let absurd = TickRates {
            fast: 5000,
            ..rates()
        };
        assert_eq!(absurd.period_ms(SimSpeed::Fast), Some(1));
    }

    // ENG-034: a speed answer lists every selectable speed, pause first.
    #[test]
    fn test_cadence_lists_the_selectable_speeds_in_order() {
        assert_eq!(
            rates().cadence(SimSpeed::Slow).speeds,
            vec![
                SimSpeed::Pause,
                SimSpeed::Slow,
                SimSpeed::Medium,
                SimSpeed::Fast
            ]
        );
    }

    // ENG-032: a speed answer carries the speed and its tick period.
    #[test]
    fn test_cadence_pairs_the_speed_with_its_tick_period() {
        assert_eq!(
            rates().cadence(SimSpeed::Fast),
            Cadence {
                speed: SimSpeed::Fast,
                tick_period_ms: Some(250),
                speeds: SimSpeed::ALL.to_vec(),
            }
        );
        assert_eq!(
            rates().cadence(SimSpeed::Pause),
            Cadence {
                speed: SimSpeed::Pause,
                tick_period_ms: None,
                speeds: SimSpeed::ALL.to_vec(),
            }
        );
    }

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
