//! Tick scheduler — the "ticker". An independent task that enqueues a `Tick`
//! into the world actor at the player-chosen cadence (ENG-021/030). It is the
//! world's clock made real-time: it never touches `World` directly, it only
//! sends `WorldCommand::AdvanceTick`, so the looper stays the single owner.
//!
//! Speed changes arrive on a `watch` channel; `Pause` (0 Hz) parks the task
//! until a non-zero speed is selected. Cadences load from `balance.json`
//! (ENG-030).

use std::time::Duration;

use serde::Deserialize;
use tokio::sync::{mpsc, watch};
use tokio::time::{interval, MissedTickBehavior};

use crate::use_cases::tick_world::{SpeedControl, TickRates, WorldCommand};

/// Bundled balance config, baked at compile time. Only the `simulation` block
/// is read here; serde ignores the rest (fleet owns the other sections).
const BALANCE_JSON: &str = include_str!("../../../../assets/data/balance.json");

#[derive(Deserialize)]
struct BalanceFile {
    simulation: SimulationConfig,
}

#[derive(Deserialize)]
struct SimulationConfig {
    tick_rates_hz: TickRates,
}

/// Spawn the scheduler. It watches `speed_rx` for the current speed and enqueues
/// `AdvanceTick` on `actor_tx` at the cadence `rates` gives it. The task ends
/// when the actor queue or the speed channel closes (app shutdown).
pub fn spawn(
    actor_tx: mpsc::Sender<WorldCommand>,
    speed_rx: watch::Receiver<SpeedControl>,
    rates: TickRates,
) {
    tauri::async_runtime::spawn(run(actor_tx, speed_rx, rates));
}

async fn run(
    actor_tx: mpsc::Sender<WorldCommand>,
    mut speed_rx: watch::Receiver<SpeedControl>,
    rates: TickRates,
) {
    loop {
        let speed = speed_rx.borrow_and_update().effective();
        match rates.period_ms(speed) {
            // Paused: park until the speed changes (or the channel closes).
            None => {
                if speed_rx.changed().await.is_err() {
                    return;
                }
            }
            // Ticking: fire at `period` until the speed changes, then re-evaluate.
            // `interval` fires its first tick immediately, so un-pausing (or any
            // speed change) advances once at once — intended: instant feedback.
            Some(period_ms) => {
                let mut ticker = interval(Duration::from_millis(u64::from(period_ms)));
                // If the looper falls behind, delay the next tick rather than
                // firing a catch-up burst — backpressure, not compression (ENG-031).
                ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
                loop {
                    tokio::select! {
                        _ = ticker.tick() => {
                            // The speed changed while this tick was due: issue
                            // nothing at the old cadence. A pause — or a load,
                            // which pauses first (SAV-026) — then gets no tick
                            // from here.
                            if speed_rx.has_changed().unwrap_or(true) {
                                break;
                            }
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

/// The tick-rate table of the bundled balance config. A malformed table is an
/// error the game's start reports, not a panic (DEBT-015).
pub fn load_tick_rates() -> anyhow::Result<TickRates> {
    parse_tick_rates(BALANCE_JSON)
}

fn parse_tick_rates(json: &str) -> anyhow::Result<TickRates> {
    let parsed: BalanceFile = serde_json::from_str(json)
        .map_err(|error| anyhow::anyhow!("balance.json has no valid simulation block: {error}"))?;
    Ok(parsed.simulation.tick_rates_hz)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::use_cases::tick_world::SimSpeed;

    // ENG-030: the bundled rates are 1 / 2 / 4 Hz, which divide 1000, so each
    // period is whole milliseconds.
    #[test]
    fn test_bundled_rates_give_whole_millisecond_periods() {
        let rates = load_tick_rates().expect("the bundled balance parses");
        assert_eq!(rates.period_ms(SimSpeed::Pause), None);
        assert_eq!(rates.period_ms(SimSpeed::Slow), Some(1000));
        assert_eq!(rates.period_ms(SimSpeed::Medium), Some(500));
        assert_eq!(rates.period_ms(SimSpeed::Fast), Some(250));
    }

    // DEBT-015: a table that does not parse is an error, not a panic.
    #[test]
    fn test_a_malformed_simulation_block_is_an_error() {
        assert!(parse_tick_rates("{}").is_err());
        assert!(parse_tick_rates(r#"{"simulation": {"tick_rates_hz": "fast"}}"#).is_err());
    }
}
