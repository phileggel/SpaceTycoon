//! The save slot: one JSON file in the app data folder. `GamePersistence` is
//! the orchestrator behind the `save_game` and `load_game` use cases: it
//! coordinates the looper (which exports and replaces the world) with the file
//! primitives in `shared/infrastructure/persistence`.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use super::save_error::{SaveError, SaveGameError};
use crate::shared::infrastructure::persistence::{read_text_capped, write_atomic, FileText};
use crate::use_cases::tick_world::{Cadence, SavedGame, TickWorldState, World, SAVE_VERSION};

const SAVE_FILE: &str = "save.json";

/// A saved game is a few kilobytes; anything near this size is not one.
const MAX_SAVE_BYTES: u64 = 16 * 1024 * 1024;

/// App-managed owner of the single save slot.
pub struct GamePersistence {
    file: PathBuf,
    /// One save or load touches the file at a time.
    slot: Mutex<()>,
}

/// What the slot holds. Tagged by `kind` in kebab-case.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SaveSlotState {
    /// Nothing was saved yet.
    Empty,
    /// A saved game, at the tick it was saved.
    Saved { tick: u64 },
    /// A file that is not a saved game.
    Unreadable,
}

/// The save slot as the view shows it (SAV-030, SAV-031). Wire-out only.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, specta::Type)]
pub struct SaveSlot {
    pub state: SaveSlotState,
    /// Whether a load may be asked for: there is a file to try.
    pub can_load: bool,
}

impl SaveSlot {
    fn holding(state: SaveSlotState) -> Self {
        Self {
            state,
            can_load: state != SaveSlotState::Empty,
        }
    }
}

/// The version, read before anything else about the file (SAV-021).
#[derive(Deserialize)]
struct Versioned {
    version: u32,
}

/// What the slot's line shows of a saved game, read without trusting the rest.
#[derive(Deserialize)]
struct Header {
    world: HeaderWorld,
}

#[derive(Deserialize)]
struct HeaderWorld {
    tick: u64,
}

impl GamePersistence {
    /// The slot kept in `dir`, the app data folder. Nothing is created until
    /// the first save.
    pub fn new(dir: PathBuf) -> Self {
        Self {
            file: dir.join(SAVE_FILE),
            slot: Mutex::new(()),
        }
    }

    /// Save the game (SAV-010): the looper exports it between two messages,
    /// and the slot is replaced whole (SAV-012). The world is not changed and
    /// keeps its speed (SAV-013). Answers what the slot now holds.
    pub async fn save(&self, world: &TickWorldState) -> Result<SaveSlot, SaveGameError> {
        let saved = world.export().await?;
        let json = serde_json::to_vec_pretty(&saved).map_err(|error| {
            tracing::error!(%error, "the game does not serialize");
            SaveError::SaveFailed
        })?;
        let _one_at_a_time = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        write_atomic(&self.file, &json).map_err(|error| {
            tracing::error!(%error, "saving the game failed");
            SaveError::SaveFailed
        })?;
        Ok(SaveSlot::holding(SaveSlotState::Saved {
            tick: saved.world.tick,
        }))
    }

    /// Load the saved game (SAV-020): read it, check it, and only then pause
    /// the world and replace it. A rejected load has touched nothing
    /// (SAV-025). Answers the cadence the world now runs at.
    pub async fn load(&self, world: &TickWorldState) -> Result<Cadence, SaveGameError> {
        let saved = self.read()?;
        // The balance comes from this build: if it fails to load here the
        // fault is the bundle's, but the player is told about the save.
        let loaded = World::from_save(saved).map_err(|error| {
            tracing::error!(error = %format!("{error:#}"), "saved game rejected");
            SaveError::SaveUnreadable
        })?;
        Ok(world.restore(loaded).await?)
    }

    /// The saved game, or why it cannot be loaded. An unknown version is
    /// reported before anything else about the file (SAV-021).
    fn read(&self) -> Result<SavedGame, SaveError> {
        let json = {
            let _one_at_a_time = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
            read_text_capped(&self.file, MAX_SAVE_BYTES)
        };
        let json = match json {
            FileText::Missing => return Err(SaveError::NoSavedGame),
            FileText::Unreadable => return Err(SaveError::SaveUnreadable),
            FileText::Text(json) => json,
        };
        let Versioned { version } = serde_json::from_str(&json).map_err(|error| {
            tracing::error!(%error, "the saved game has no readable version");
            SaveError::SaveUnreadable
        })?;
        if version != SAVE_VERSION {
            return Err(SaveError::SaveVersionUnknown { version });
        }
        serde_json::from_str(&json).map_err(|error| {
            tracing::error!(%error, "the saved game does not parse");
            SaveError::SaveUnreadable
        })
    }

    /// What the slot holds (SAV-030). A file whose tick can be read is a saved
    /// game, whatever its version: the load itself says whether it is accepted.
    pub fn slot(&self) -> SaveSlot {
        let json = {
            let _one_at_a_time = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
            read_text_capped(&self.file, MAX_SAVE_BYTES)
        };
        SaveSlot::holding(match json {
            FileText::Missing => SaveSlotState::Empty,
            FileText::Unreadable => SaveSlotState::Unreadable,
            FileText::Text(json) => match serde_json::from_str::<Header>(&json) {
                Ok(header) => SaveSlotState::Saved {
                    tick: header.world.tick,
                },
                Err(_) => SaveSlotState::Unreadable,
            },
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs;

    use tokio::sync::{mpsc, oneshot, watch};

    use super::*;
    use crate::shared::infrastructure::persistence::tests::fresh_dir;
    use crate::use_cases::tick_world::{
        spawn_on_test_runtime, SimSpeed, SpeedControl, TickRates, WorldCommand, WorldSnapshot,
    };

    /// The running game as the use case sees it: a looper on the starting
    /// world, a speed control, and an empty save slot.
    pub(crate) struct Game {
        pub(crate) world: TickWorldState,
        pub(crate) saves: GamePersistence,
        cmd_tx: mpsc::Sender<WorldCommand>,
        world_rx: watch::Receiver<WorldSnapshot>,
        speed_rx: watch::Receiver<SpeedControl>,
    }

    pub(crate) fn game() -> Game {
        let (speed_tx, speed_rx) = watch::channel(SpeedControl::default());
        let (cmd_tx, world_rx) = spawn_on_test_runtime(speed_rx.clone());
        let rates: TickRates =
            serde_json::from_str(r#"{ "pause": 0, "slow": 1, "medium": 2, "fast": 4 }"#)
                .expect("valid rates");
        Game {
            world: TickWorldState::new(cmd_tx.clone(), speed_tx, rates),
            saves: GamePersistence::new(fresh_dir()),
            cmd_tx,
            world_rx,
            speed_rx,
        }
    }

    impl Game {
        async fn advance(&self, ticks: u32) {
            for _ in 0..ticks {
                self.cmd_tx
                    .send(WorldCommand::AdvanceTick)
                    .await
                    .expect("looper alive");
            }
        }

        async fn tick(&self) -> u64 {
            let (reply, rx) = oneshot::channel();
            self.cmd_tx
                .send(WorldCommand::Snapshot { reply })
                .await
                .expect("looper alive");
            rx.await.expect("looper alive").tick
        }

        fn select(&self, speed: SimSpeed) {
            self.world.select_speed(speed).expect("scheduler alive");
        }

        fn speed(&self) -> SimSpeed {
            self.speed_rx.borrow().effective()
        }

        /// Put `text` in the slot in place of a saved game.
        fn plant(&self, text: &str) {
            fs::create_dir_all(self.saves.file.parent().expect("folder")).expect("folder");
            fs::write(&self.saves.file, text).expect("write");
        }

        /// The slot's file with one edit applied to its JSON.
        async fn tamper(&self, edit: impl FnOnce(&mut serde_json::Value)) {
            self.saves.save(&self.world).await.expect("the game saves");
            let text = fs::read_to_string(&self.saves.file).expect("read");
            let mut json: serde_json::Value = serde_json::from_str(&text).expect("json");
            edit(&mut json);
            self.plant(&json.to_string());
        }
    }

    // SAV-010 / SAV-020 / SAV-026: the game saved at tick 2 is the one a load
    // brings back, published and paused, whatever happened since.
    #[tokio::test]
    async fn test_load_brings_back_the_saved_game_paused() {
        let game = game();
        game.advance(2).await;
        let slot = game.saves.save(&game.world).await.expect("the game saves");
        assert_eq!(slot.state, SaveSlotState::Saved { tick: 2 });
        assert!(slot.can_load);
        assert_eq!(game.saves.slot(), slot);

        game.select(SimSpeed::Fast);
        game.advance(3).await;
        assert_eq!(game.tick().await, 5);

        let cadence = game.saves.load(&game.world).await.expect("the save loads");

        assert_eq!(cadence.speed, SimSpeed::Pause);
        assert_eq!(cadence.tick_period_ms, None);
        assert_eq!(game.speed(), SimSpeed::Pause);
        assert_eq!(game.tick().await, 2);
        assert_eq!(
            game.world_rx.borrow().tick,
            2,
            "the loaded world is published"
        );
    }

    // SAV-026: a load ends any ship composing, so leaving the build view
    // afterwards does not bring back the speed selected before the load.
    #[tokio::test]
    async fn test_load_ends_composing_and_selects_pause() {
        let game = game();
        game.saves.save(&game.world).await.expect("the game saves");
        game.select(SimSpeed::Fast);
        game.world.begin_composing().expect("scheduler alive");

        game.saves.load(&game.world).await.expect("the save loads");

        // Composing is over: a speed the player selects applies at once.
        game.select(SimSpeed::Medium);
        assert_eq!(game.speed(), SimSpeed::Medium);
    }

    // SAV-026: ending a composing that the load already ended brings nothing back.
    #[tokio::test]
    async fn test_ending_composing_after_a_load_restores_nothing() {
        let game = game();
        game.saves.save(&game.world).await.expect("the game saves");
        game.select(SimSpeed::Fast);
        game.world.begin_composing().expect("scheduler alive");

        game.saves.load(&game.world).await.expect("the save loads");
        game.world.end_composing().expect("scheduler alive");

        assert_eq!(game.speed(), SimSpeed::Pause);
    }

    // SAV-026: a tick that was already on its way when the load paused the
    // world is not applied to the loaded world; ticks count again once the
    // player selects a speed.
    #[tokio::test]
    async fn test_no_tick_is_applied_to_a_loaded_world_until_a_speed_is_selected() {
        let game = game();
        game.advance(2).await;
        game.saves.save(&game.world).await.expect("the game saves");
        game.select(SimSpeed::Fast);
        game.saves.load(&game.world).await.expect("the save loads");

        game.advance(3).await;
        assert_eq!(game.tick().await, 2, "late ticks are dropped");

        game.select(SimSpeed::Slow);
        game.advance(3).await;
        assert_eq!(game.tick().await, 5);
    }

    // SAV-010: a second save replaces the first.
    #[tokio::test]
    async fn test_a_second_save_replaces_the_first() {
        let game = game();
        game.saves.save(&game.world).await.expect("first save");
        game.advance(4).await;
        let slot = game.saves.save(&game.world).await.expect("second save");
        assert_eq!(slot.state, SaveSlotState::Saved { tick: 4 });
        assert_eq!(game.saves.slot(), slot);
    }

    // SAV-013: saving neither changes the world, nor publishes it, nor touches its speed.
    #[tokio::test]
    async fn test_save_leaves_the_world_and_its_speed_alone() {
        let mut game = game();
        game.select(SimSpeed::Medium);
        game.advance(4).await;
        assert_eq!(game.tick().await, 4);
        game.world_rx.borrow_and_update();

        game.saves.save(&game.world).await.expect("the game saves");

        assert_eq!(game.tick().await, 4);
        assert_eq!(game.speed(), SimSpeed::Medium);
        assert!(!game.world_rx.has_changed().expect("looper alive"));
    }

    // SAV-014: playing leaves the slot as it was — only a save writes it.
    #[tokio::test]
    async fn test_nothing_is_saved_unless_the_player_asks() {
        let game = game();
        game.select(SimSpeed::Fast);
        game.advance(5).await;
        game.world.begin_composing().expect("scheduler alive");
        game.world.end_composing().expect("scheduler alive");
        assert_eq!(game.tick().await, 5);

        assert_eq!(game.saves.slot().state, SaveSlotState::Empty);
    }

    // SAV-012: a save that cannot be written is refused and the slot keeps what it held.
    #[tokio::test]
    async fn test_a_failed_save_keeps_the_previous_one() {
        let game = game();
        game.advance(2).await;
        game.saves.save(&game.world).await.expect("first save");
        fs::create_dir(game.saves.file.with_extension("tmp")).expect("block the temporary file");
        game.advance(3).await;

        let refused = game.saves.save(&game.world).await;

        assert_eq!(refused, Err(SaveError::SaveFailed.into()));
        assert_eq!(game.saves.slot().state, SaveSlotState::Saved { tick: 2 });
    }

    // SAV-024: with nothing saved, a load is refused.
    #[tokio::test]
    async fn test_load_with_nothing_saved_is_refused() {
        let game = game();
        let refused = game.saves.load(&game.world).await;
        assert_eq!(refused, Err(SaveError::NoSavedGame.into()));
    }

    // SAV-022: a file that is not a saved game is refused — not JSON, the
    // right header on a world that does not parse, or a file too large to be one.
    #[tokio::test]
    async fn test_load_of_a_file_that_is_not_a_saved_game_is_refused() {
        let game = game();
        for text in [
            "{ not json".to_string(),
            format!(r#"{{ "version": {SAVE_VERSION}, "world": {{ "tick": 3 }} }}"#),
            " ".repeat(MAX_SAVE_BYTES as usize + 1),
        ] {
            game.plant(&text);
            let refused = game.saves.load(&game.world).await;
            assert_eq!(refused, Err(SaveError::SaveUnreadable.into()));
        }
    }

    // SAV-021: a save from another version is refused, and says which — even
    // when the rest of the file would not load either.
    #[tokio::test]
    async fn test_load_of_another_version_is_refused() {
        let game = game();
        game.tamper(|json| json["version"] = 99.into()).await;
        let refused = game.saves.load(&game.world).await;
        assert_eq!(
            refused,
            Err(SaveError::SaveVersionUnknown { version: 99 }.into())
        );

        // Nothing else in the file needs to be readable for the version to be the reason.
        game.plant(r#"{ "version": 99 }"#);
        let refused = game.saves.load(&game.world).await;
        assert_eq!(
            refused,
            Err(SaveError::SaveVersionUnknown { version: 99 }.into())
        );
        assert_eq!(game.saves.slot().state, SaveSlotState::Unreadable);
    }

    // SAV-021 / TODO-007: a game saved before capabilities replaced tiers is of
    // an earlier format, and is refused as such rather than converted.
    #[tokio::test]
    async fn test_load_of_a_game_saved_with_tiers_is_refused_as_another_version() {
        let game = game();
        game.tamper(|json| json["version"] = 1.into()).await;
        let refused = game.saves.load(&game.world).await;
        assert_eq!(
            refused,
            Err(SaveError::SaveVersionUnknown { version: 1 }.into())
        );
    }

    // SAV-023: a save that parses but does not hold a valid world is refused.
    #[tokio::test]
    async fn test_load_of_an_invalid_world_is_refused() {
        let game = game();
        game.tamper(|json| json["world"]["next_ordinal"] = 1.into())
            .await;
        let refused = game.saves.load(&game.world).await;
        assert_eq!(refused, Err(SaveError::SaveUnreadable.into()));
    }

    // SAV-023: a saved route that needs a capability outside the set is refused.
    #[tokio::test]
    async fn test_load_of_a_route_needing_an_unknown_capability_is_refused() {
        let game = game();
        game.tamper(|json| json["world"]["routes"][0]["requires"] = serde_json::json!(["warp"]))
            .await;
        let refused = game.saves.load(&game.world).await;
        assert_eq!(refused, Err(SaveError::SaveUnreadable.into()));
    }

    // SAV-025: a refused load leaves the running world, its tick and its speed untouched.
    #[tokio::test]
    async fn test_a_refused_load_leaves_the_running_game_untouched() {
        let mut game = game();
        game.select(SimSpeed::Fast);
        game.advance(3).await;
        assert_eq!(game.tick().await, 3);
        game.world_rx.borrow_and_update();

        for text in ["{ not json", r#"{ "version": 99, "world": { "tick": 3 } }"#] {
            game.plant(text);
            assert!(game.saves.load(&game.world).await.is_err());
        }

        assert_eq!(game.tick().await, 3);
        assert_eq!(game.speed(), SimSpeed::Fast);
        assert!(!game.world_rx.has_changed().expect("looper alive"));
    }

    // SAV-030 / SAV-031: the slot says what it holds and whether a load may be asked for.
    #[tokio::test]
    async fn test_slot_reports_empty_saved_and_unreadable() {
        let game = game();
        assert_eq!(
            game.saves.slot(),
            SaveSlot {
                state: SaveSlotState::Empty,
                can_load: false
            }
        );

        // A saved game shows its tick whatever its version.
        game.tamper(|json| {
            json["version"] = 99.into();
            json["world"]["tick"] = 42.into();
        })
        .await;
        assert_eq!(
            game.saves.slot(),
            SaveSlot {
                state: SaveSlotState::Saved { tick: 42 },
                can_load: true
            }
        );

        game.plant("{ not json");
        assert_eq!(
            game.saves.slot(),
            SaveSlot {
                state: SaveSlotState::Unreadable,
                can_load: true
            }
        );
    }
}
