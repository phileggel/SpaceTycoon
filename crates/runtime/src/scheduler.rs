//! Tick scheduler — the "ticker". An independent task that enqueues a `Tick`
//! into the world actor at the player-chosen cadence (ENG-021/030). It is the
//! world's clock made real-time: it never touches `World` directly, it only
//! sends `WorldCommand::AdvanceTick`, so the looper stays the single owner.
//!
//! Speed changes arrive on a `watch` channel; `Pause` (0 Hz) parks the task
//! until a non-zero speed is selected.

use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::{mpsc, watch};
use tokio::task::AbortHandle;
use tokio::time::{interval, MissedTickBehavior};

use spacetycoon_engine::use_cases::tick_world::{SpeedControl, TickRates};

use crate::actor::WorldCommand;

/// Spawn the scheduler. It watches `speed_rx` for the current speed and enqueues
/// `AdvanceTick` on `actor_tx` at the cadence `rates` gives it. The task ends
/// when the actor queue or the speed channel closes (app shutdown).
pub fn spawn(
    runtime: &Handle,
    actor_tx: mpsc::Sender<WorldCommand>,
    speed_rx: watch::Receiver<SpeedControl>,
    rates: TickRates,
) -> AbortHandle {
    runtime.spawn(run(actor_tx, speed_rx, rates)).abort_handle()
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
