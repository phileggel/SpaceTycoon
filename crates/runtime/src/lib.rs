//! The running game: the actor that owns the world, the clock that ticks it and the
//! saves, behind one interface, [`Engine`], that any shell calls. It needs a tokio
//! runtime and knows nothing of Tauri (`tests/dependencies.rs`).

mod actor;
mod error;
mod handle;
mod save_error;
mod save_file;
mod saves;
mod scheduler;

use std::path::PathBuf;

use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::AbortHandle;

use spacetycoon_engine::use_cases::tick_world::{
    load_tick_rates, Cadence, SpeedControl, World, WorldSnapshot,
};

pub use error::{TickWorldError, TickWorldTask};
pub use handle::WorldHandle;
pub use save_error::{SaveError, SaveGameError};
pub use saves::{SaveSlot, SaveSlotState};

use saves::GamePersistence;

/// A game being played: the looper that owns the world, the scheduler that ticks it
/// and the save slot. Both tasks end with [`Engine::stop`], or once it is dropped, as its
/// senders are what they wait on.
pub struct Engine {
    /// What the player asks of the world.
    pub world: WorldHandle,
    saves: GamePersistence,
    published: watch::Receiver<WorldSnapshot>,
    tasks: [AbortHandle; 2],
}

impl Engine {
    /// Start the game on `world`, paused, its two tasks on `runtime`. It is saved in
    /// `save_dir`, where nothing is created until the first save.
    pub fn start(runtime: &Handle, world: World, save_dir: PathBuf) -> anyhow::Result<Self> {
        let tick_rates = load_tick_rates()?;
        let (speed_tx, speed_rx) = watch::channel(SpeedControl::default());
        let (cmd_tx, published, looper) = actor::spawn(runtime, world, speed_rx.clone());
        let clock = scheduler::spawn(runtime, cmd_tx.clone(), speed_rx, tick_rates);
        Ok(Self {
            world: WorldHandle::new(cmd_tx, speed_tx, tick_rates),
            saves: GamePersistence::new(save_dir),
            published,
            tasks: [looper, clock],
        })
    }

    /// Every world the looper publishes, the latest first (ENG-014). The stream ends
    /// with the game.
    pub fn published(&self) -> watch::Receiver<WorldSnapshot> {
        self.published.clone()
    }

    /// Save the game (SAV-010). Answers what the slot now holds.
    pub async fn save(&self) -> Result<SaveSlot, SaveGameError> {
        self.saves.save(&self.world).await
    }

    /// Load the saved game in place of the running one, paused (SAV-020). Answers the
    /// cadence the world now runs at.
    pub async fn load(&self) -> Result<Cadence, SaveGameError> {
        self.saves.load(&self.world).await
    }

    /// What the save slot holds (SAV-030).
    pub fn save_slot(&self) -> SaveSlot {
        self.saves.slot()
    }

    /// End the game. Its tasks end soon after, not before this returns: once
    /// [`Engine::published`] has ended, nothing ticks any more and every request is
    /// answered with the typed internal error.
    pub fn stop(&self) {
        self.tasks.iter().for_each(AbortHandle::abort);
    }
}
