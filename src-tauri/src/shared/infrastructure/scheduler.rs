//! Tick scheduler — the "ticker". An independent task that enqueues a `Tick`
//! into the world actor at the player-chosen cadence (ENG-021/030). It is the
//! world's clock made real-time: it never touches `World` directly, it only
//! sends `WorldCommand::AdvanceTick`, so the looper stays the single owner.
//!
//! Speed changes arrive on a `watch` channel; `Pause` (0 Hz) parks the task
//! until a non-zero speed is selected. Cadences load from `balance.json`
//! (ENG-030) and are whole Hz that divide 1000, so each period is integer ms.

use std::time::Duration;

use serde::Deserialize;
use tokio::sync::{mpsc, watch};
use tokio::time::{interval, MissedTickBehavior};

use crate::use_cases::tick_world::{SimSpeed, SpeedControl, WorldCommand};

/// Bundled balance config, baked at compile time. Only the `simulation` block
/// is read here; serde ignores the rest (fleet owns the other sections).
const BALANCE_JSON: &str = include_str!("../../../../assets/data/balance.json");

#[derive(Deserialize)]
struct BalanceFile {
    simulation: SimulationConfig,
}

#[derive(Deserialize)]
struct SimulationConfig {
    tick_rates_hz: TickRatesHz,
}

/// Tick rate per speed, in whole Hz. `0` means "no ticks" (pause).
#[derive(Deserialize, Clone, Copy)]
struct TickRatesHz {
    pause: u32,
    slow: u32,
    medium: u32,
    fast: u32,
}

impl TickRatesHz {
    fn hz(self, speed: SimSpeed) -> u32 {
        match speed {
            SimSpeed::Pause => self.pause,
            SimSpeed::Slow => self.slow,
            SimSpeed::Medium => self.medium,
            SimSpeed::Fast => self.fast,
        }
    }

    /// Tick period for a speed, or `None` when the speed is paused / 0 Hz.
    fn period(self, speed: SimSpeed) -> Option<Duration> {
        // Pause emits no ticks structurally — never dependent on the config
        // value (ENG-030). Any other speed configured to 0 Hz also parks.
        if matches!(speed, SimSpeed::Pause) {
            return None;
        }
        match self.hz(speed) {
            0 => None,
            hz => Some(Duration::from_millis(1000 / u64::from(hz))),
        }
    }
}

/// Spawn the scheduler. It watches `speed_rx` for the current speed and enqueues
/// `AdvanceTick` on `actor_tx` at the matching cadence. The task ends when the
/// actor queue or the speed channel closes (app shutdown).
pub fn spawn(actor_tx: mpsc::Sender<WorldCommand>, speed_rx: watch::Receiver<SpeedControl>) {
    let rates = load_tick_rates();
    tauri::async_runtime::spawn(run(actor_tx, speed_rx, rates));
}

async fn run(
    actor_tx: mpsc::Sender<WorldCommand>,
    mut speed_rx: watch::Receiver<SpeedControl>,
    rates: TickRatesHz,
) {
    loop {
        let speed = speed_rx.borrow_and_update().effective();
        match rates.period(speed) {
            // Paused: park until the speed changes (or the channel closes).
            None => {
                if speed_rx.changed().await.is_err() {
                    return;
                }
            }
            // Ticking: fire at `period` until the speed changes, then re-evaluate.
            // `interval` fires its first tick immediately, so un-pausing (or any
            // speed change) advances once at once — intended: instant feedback.
            Some(period) => {
                let mut ticker = interval(period);
                // If the looper falls behind, delay the next tick rather than
                // firing a catch-up burst — backpressure, not compression (ENG-031).
                ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
                loop {
                    tokio::select! {
                        _ = ticker.tick() => {
                            if actor_tx.send(WorldCommand::AdvanceTick).await.is_err() {
                                return;
                            }
                        }
                        changed = speed_rx.changed() => {
                            if changed.is_err() {
                                return;
                            }
                            break;
                        }
                    }
                }
            }
        }
    }
}

/// Parse the tick-rate table from the bundled balance config. A malformed table
/// is a build-time data error, so panicking here is correct (it cannot happen at
/// runtime with a valid bundle).
fn load_tick_rates() -> TickRatesHz {
    let parsed: BalanceFile =
        serde_json::from_str(BALANCE_JSON).expect("balance.json has a valid simulation block");
    parsed.simulation.tick_rates_hz
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rates() -> TickRatesHz {
        load_tick_rates()
    }

    #[test]
    fn test_pause_has_no_period() {
        assert_eq!(rates().period(SimSpeed::Pause), None);
    }

    #[test]
    fn test_speeds_map_to_integer_millisecond_periods() {
        // 1/2/4 Hz divide 1000, so each period is whole milliseconds (ENG-030).
        assert_eq!(
            rates().period(SimSpeed::Slow),
            Some(Duration::from_millis(1000))
        );
        assert_eq!(
            rates().period(SimSpeed::Medium),
            Some(Duration::from_millis(500))
        );
        assert_eq!(
            rates().period(SimSpeed::Fast),
            Some(Duration::from_millis(250))
        );
    }
}
