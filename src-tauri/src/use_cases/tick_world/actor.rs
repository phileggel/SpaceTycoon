//! World-owning actor (the "looper"): a single task owns `World` and serves
//! every command from an mpsc queue, draining it strictly FIFO. There is no
//! lock, no poisoning, and a tick can never interleave with a user command —
//! they are ordered by arrival on the queue (ENG-010/012).
//!
//! The looper is the single source of truth. After each *applied mutation* it
//! publishes the full resulting world on a `watch` channel (ENG-014); a bridge
//! task (in `lib.rs`) forwards that to the `world-updated` Tauri event. Reads
//! (`Snapshot`, `Preview`) reply on a `oneshot` and publish nothing (ENG-040).
//! `AdvanceTick` carries no reply — it is driven by the scheduler, and its only
//! output is the published world.

use tokio::sync::{mpsc, oneshot, watch};

use super::speed::{SimSpeed, SpeedControl};
use spacetycoon_engine::context::fleet::{BuildPreview, FleetError};
use spacetycoon_engine::context::logistics::LogisticsError;
use spacetycoon_engine::use_cases::tick_world::{orchestrator, SavedGame, World, WorldSnapshot};

/// Depth of the command queue. Commands are tiny and drained promptly; this
/// only bounds a burst of concurrently in-flight invokes plus scheduler ticks.
const QUEUE_DEPTH: usize = 32;

/// A unit of work for the world actor. Mutating variants reply `Result<(), E>`
/// — success is acknowledged, but the resulting world flows out via the publish
/// channel, not the reply (ENG-014). Read variants reply with their value.
pub enum WorldCommand {
    Snapshot {
        reply: oneshot::Sender<WorldSnapshot>,
    },
    /// Advance the world one fixed step. Scheduler-driven, so no reply: the new
    /// world is observed through the publish channel (ENG-021).
    AdvanceTick,
    Assign {
        ship_id: String,
        line_id: String,
        reply: oneshot::Sender<Result<(), LogisticsError>>,
    },
    Unassign {
        ship_id: String,
        reply: oneshot::Sender<Result<(), LogisticsError>>,
    },
    Build {
        engine_id: String,
        payload_id: String,
        reply: oneshot::Sender<Result<(), FleetError>>,
    },
    Preview {
        engine_id: String,
        payload_id: String,
        reply: oneshot::Sender<Result<BuildPreview, FleetError>>,
    },
    Scrap {
        ship_id: String,
        reply: oneshot::Sender<Result<(), FleetError>>,
    },
    /// The game as it would be saved now (SAV-010). A read: publishes nothing.
    Export { reply: oneshot::Sender<SavedGame> },
    /// Replace the world with a loaded one and publish it (SAV-020).
    Restore {
        world: Box<World>,
        reply: oneshot::Sender<()>,
    },
}

/// Spawn the actor. Returns the command sender and a `watch` receiver carrying
/// the latest published world (seeded with the initial snapshot). The task owns
/// `world` for the lifetime of the app.
pub fn spawn(
    world: World,
    speed_rx: watch::Receiver<SpeedControl>,
) -> (mpsc::Sender<WorldCommand>, watch::Receiver<WorldSnapshot>) {
    let (cmd_tx, cmd_rx) = mpsc::channel(QUEUE_DEPTH);
    let (world_tx, world_rx) = watch::channel(orchestrator::snapshot(&world));
    tauri::async_runtime::spawn(run(world, cmd_rx, world_tx, speed_rx));
    (cmd_tx, world_rx)
}

/// The actor loop: own `world`, drain the queue one command at a time. A failed
/// `reply.send` is ignored — it only means the caller stopped awaiting (e.g. the
/// invoking window was dropped). A failed publish means no one is subscribed,
/// which is equally benign.
async fn run(
    mut world: World,
    mut cmd_rx: mpsc::Receiver<WorldCommand>,
    world_tx: watch::Sender<WorldSnapshot>,
    speed_rx: watch::Receiver<SpeedControl>,
) {
    // A loaded world waits for the player: a tick that was already on its way
    // when the load paused the world is not applied to it (SAV-026).
    let mut loaded_and_waiting = false;
    while let Some(command) = cmd_rx.recv().await {
        match command {
            WorldCommand::Snapshot { reply } => {
                let _ = reply.send(orchestrator::snapshot(&world));
            }
            WorldCommand::AdvanceTick => {
                let paused = speed_rx.borrow().effective() == SimSpeed::Pause;
                if loaded_and_waiting && paused {
                    continue;
                }
                loaded_and_waiting = false;
                let _ = world_tx.send(orchestrator::advance_tick(&mut world));
            }
            WorldCommand::Assign {
                ship_id,
                line_id,
                reply,
            } => {
                settle(
                    orchestrator::assign_ship_to_line(&mut world, &ship_id, &line_id),
                    &world_tx,
                    reply,
                );
            }
            WorldCommand::Unassign { ship_id, reply } => {
                settle(
                    orchestrator::unassign_ship(&mut world, &ship_id),
                    &world_tx,
                    reply,
                );
            }
            WorldCommand::Build {
                engine_id,
                payload_id,
                reply,
            } => {
                settle(
                    orchestrator::build_ship(&mut world, &engine_id, &payload_id),
                    &world_tx,
                    reply,
                );
            }
            WorldCommand::Preview {
                engine_id,
                payload_id,
                reply,
            } => {
                let _ = reply.send(orchestrator::preview_build(&world, &engine_id, &payload_id));
            }
            WorldCommand::Scrap { ship_id, reply } => {
                settle(
                    orchestrator::scrap_ship(&mut world, &ship_id),
                    &world_tx,
                    reply,
                );
            }
            WorldCommand::Export { reply } => {
                let _ = reply.send(world.to_save());
            }
            WorldCommand::Restore {
                world: loaded,
                reply,
            } => {
                world = *loaded;
                loaded_and_waiting = true;
                let _ = world_tx.send(orchestrator::snapshot(&world));
                let _ = reply.send(());
            }
        }
    }
}

/// Settle a mutating command: on success publish the resulting world and ack;
/// on rejection publish nothing and return the typed error (ENG-014/015).
fn settle<E>(
    outcome: Result<WorldSnapshot, E>,
    world_tx: &watch::Sender<WorldSnapshot>,
    reply: oneshot::Sender<Result<(), E>>,
) {
    let _ = reply.send(match outcome {
        Ok(snapshot) => {
            let _ = world_tx.send(snapshot);
            Ok(())
        }
        Err(error) => Err(error),
    });
}

/// Spawn the actor on the test runtime (not the Tauri one), on the world the
/// game starts from. Returns the command sender and the world-publish receiver.
#[cfg(test)]
pub(crate) fn spawn_on_test_runtime(
    speed_rx: watch::Receiver<SpeedControl>,
) -> (mpsc::Sender<WorldCommand>, watch::Receiver<WorldSnapshot>) {
    let world = orchestrator::load_initial_world().expect("V0 seed loads");
    let (cmd_tx, cmd_rx) = mpsc::channel(8);
    let (world_tx, world_rx) = watch::channel(orchestrator::snapshot(&world));
    tokio::spawn(run(world, cmd_rx, world_tx, speed_rx));
    (cmd_tx, world_rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spawn_test_actor() -> (mpsc::Sender<WorldCommand>, watch::Receiver<WorldSnapshot>) {
        // No load happens in these tests, so the speed is never consulted.
        super::spawn_on_test_runtime(watch::channel(SpeedControl::default()).1)
    }

    async fn snapshot(tx: &mpsc::Sender<WorldCommand>) -> WorldSnapshot {
        let (reply, rx) = oneshot::channel();
        tx.send(WorldCommand::Snapshot { reply }).await.unwrap();
        rx.await.unwrap()
    }

    #[tokio::test]
    async fn test_snapshot_reflects_seeded_world() {
        let (tx, _world_rx) = spawn_test_actor();
        let snap = snapshot(&tx).await;
        assert_eq!(snap.tick, 0);
        assert_eq!(snap.ships.len(), 1, "the seed ships one ferry");
    }

    #[tokio::test]
    async fn test_advance_tick_publishes_in_fifo_order() {
        let (tx, mut world_rx) = spawn_test_actor();
        // Enqueue three ticks up front; the single owner applies them in order,
        // so the published world lands on tick 3, and a read agrees.
        for _ in 0..3 {
            tx.send(WorldCommand::AdvanceTick).await.unwrap();
        }
        world_rx.changed().await.unwrap();
        assert_eq!(
            snapshot(&tx).await.tick,
            3,
            "three queued ticks advance the world to tick 3"
        );
        assert_eq!(world_rx.borrow().tick, 3, "the published world matches");
    }

    #[tokio::test]
    async fn test_build_surfaces_typed_fleet_error() {
        let (tx, _world_rx) = spawn_test_actor();
        // The starting credits pay for the cheapest engine, not for the Tide:
        // the refusal proves the `Result<(), FleetError>` reply path
        // round-trips through the queue.
        let (reply, rx) = oneshot::channel();
        tx.send(WorldCommand::Build {
            engine_id: "tide-mk1".into(),
            payload_id: "passenger-1".into(),
            reply,
        })
        .await
        .unwrap();
        let err = rx
            .await
            .unwrap()
            .expect_err("a new game cannot afford the Tide");
        assert!(matches!(err, FleetError::InsufficientCredits { .. }));
    }
}
