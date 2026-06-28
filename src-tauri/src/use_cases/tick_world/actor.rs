//! World-owning actor: a single task owns `World` and serves every command
//! from an mpsc queue, draining it strictly FIFO. This replaces the coarse
//! `RwLock<World>` — there is no lock, no poisoning, and a tick can never
//! interleave with a user command (they are ordered by arrival on the queue).
//!
//! PR1 keeps the request/response command surface: each command carries a
//! `oneshot` reply the actor answers once the command is applied. PR2 will add
//! a backend-driven tick and a `world-updated` event stream.

use tokio::sync::{mpsc, oneshot};

use super::orchestrator;
use super::world::{World, WorldSnapshot};
use crate::context::fleet::{BuildPreview, FleetError};
use crate::context::logistics::LogisticsError;

/// Depth of the command queue. Commands are tiny and drained promptly; this
/// only bounds a burst of concurrently in-flight invokes.
const QUEUE_DEPTH: usize = 32;

/// A unit of work for the world actor. Each variant carries a `oneshot` channel
/// the actor replies on once the command is applied — so callers still get a
/// typed result, while ordering is owned entirely by the single consumer.
pub enum WorldCommand {
    Snapshot {
        reply: oneshot::Sender<WorldSnapshot>,
    },
    AdvanceTick {
        reply: oneshot::Sender<WorldSnapshot>,
    },
    Assign {
        ship_id: String,
        line_id: String,
        reply: oneshot::Sender<Result<WorldSnapshot, LogisticsError>>,
    },
    Unassign {
        ship_id: String,
        reply: oneshot::Sender<Result<WorldSnapshot, LogisticsError>>,
    },
    Build {
        engine_id: String,
        payload_id: String,
        reply: oneshot::Sender<Result<WorldSnapshot, FleetError>>,
    },
    Preview {
        engine_id: String,
        payload_id: String,
        reply: oneshot::Sender<Result<BuildPreview, FleetError>>,
    },
    Scrap {
        ship_id: String,
        reply: oneshot::Sender<Result<WorldSnapshot, FleetError>>,
    },
}

/// Spawn the actor, returning the sender used to enqueue commands. The task
/// owns `world` for the lifetime of the app.
pub fn spawn(world: World) -> mpsc::Sender<WorldCommand> {
    let (tx, rx) = mpsc::channel(QUEUE_DEPTH);
    tauri::async_runtime::spawn(run(world, rx));
    tx
}

/// The actor loop: own `world`, drain the queue one command at a time. A failed
/// `reply.send` is ignored — it only means the caller stopped awaiting (e.g. the
/// invoking window was dropped), which is not the actor's concern.
async fn run(mut world: World, mut rx: mpsc::Receiver<WorldCommand>) {
    while let Some(command) = rx.recv().await {
        match command {
            WorldCommand::Snapshot { reply } => {
                let _ = reply.send(orchestrator::snapshot(&world));
            }
            WorldCommand::AdvanceTick { reply } => {
                let _ = reply.send(orchestrator::advance_tick(&mut world));
            }
            WorldCommand::Assign {
                ship_id,
                line_id,
                reply,
            } => {
                let _ = reply.send(orchestrator::assign_ship_to_line(
                    &mut world, &ship_id, &line_id,
                ));
            }
            WorldCommand::Unassign { ship_id, reply } => {
                let _ = reply.send(orchestrator::unassign_ship(&mut world, &ship_id));
            }
            WorldCommand::Build {
                engine_id,
                payload_id,
                reply,
            } => {
                let _ = reply.send(orchestrator::build_ship(
                    &mut world,
                    &engine_id,
                    &payload_id,
                ));
            }
            WorldCommand::Preview {
                engine_id,
                payload_id,
                reply,
            } => {
                let _ = reply.send(orchestrator::preview_build(&world, &engine_id, &payload_id));
            }
            WorldCommand::Scrap { ship_id, reply } => {
                let _ = reply.send(orchestrator::scrap_ship(&mut world, &ship_id));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spawn the actor on the test runtime (not the Tauri one) so the loop is
    /// exercised directly.
    fn spawn_test_actor() -> mpsc::Sender<WorldCommand> {
        let (tx, rx) = mpsc::channel(8);
        tokio::spawn(run(
            orchestrator::load_initial_world().expect("V0 seed loads"),
            rx,
        ));
        tx
    }

    async fn snapshot(tx: &mpsc::Sender<WorldCommand>) -> WorldSnapshot {
        let (reply, rx) = oneshot::channel();
        tx.send(WorldCommand::Snapshot { reply }).await.unwrap();
        rx.await.unwrap()
    }

    #[tokio::test]
    async fn test_snapshot_reflects_seeded_world() {
        let tx = spawn_test_actor();
        let snap = snapshot(&tx).await;
        assert_eq!(snap.tick, 0);
        assert_eq!(snap.ships.len(), 1, "the seed ships one ferry");
    }

    #[tokio::test]
    async fn test_advance_tick_processed_in_fifo_order() {
        let tx = spawn_test_actor();
        // Enqueue three ticks up front; the single owner must apply them in
        // order, so the replies carry 1, 2, 3 regardless of scheduling.
        let mut pending = Vec::new();
        for _ in 0..3 {
            let (reply, rx) = oneshot::channel();
            tx.send(WorldCommand::AdvanceTick { reply }).await.unwrap();
            pending.push(rx);
        }
        let mut ticks = Vec::new();
        for rx in pending {
            ticks.push(rx.await.unwrap().tick);
        }
        assert_eq!(ticks, vec![1, 2, 3]);
    }

    #[tokio::test]
    async fn test_build_surfaces_typed_fleet_error() {
        let tx = spawn_test_actor();
        // The seed starts at 0 credits, so any build is rejected — proves the
        // `Result<_, FleetError>` reply path round-trips through the queue.
        let (reply, rx) = oneshot::channel();
        tx.send(WorldCommand::Build {
            engine_id: "chemical-mk1".into(),
            payload_id: "passenger-1".into(),
            reply,
        })
        .await
        .unwrap();
        let err = rx
            .await
            .unwrap()
            .expect_err("0 credits cannot afford a build");
        assert!(matches!(err, FleetError::InsufficientCredits { .. }));
    }
}
