//! A game session as the interface drives it: each request waits for the engine and
//! is answered with one shape, a value or a refusal.

use std::future::Future;
use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::watch;
use tokio::time::timeout;

use spacetycoon_engine::use_cases::tick_world::{load_initial_world, SimSpeed, WorldSnapshot};
use spacetycoon_runtime::{Engine, SaveGameError, TickWorldError, TickWorldTask};

/// The longest a request may keep the interface waiting. The looper answers in well
/// under a frame; past this, it is stuck, and the interface is told rather than frozen.
const PATIENCE: Duration = Duration::from_secs(5);

/// Every refusal that crosses the bridge, as `{ "code": ..., ... }`.
#[derive(Debug, thiserror::Error, Serialize)]
#[serde(untagged)]
pub enum Refusal {
    #[error(transparent)]
    World(#[from] TickWorldError),
    #[error(transparent)]
    Save(#[from] SaveGameError),
}

impl Refusal {
    /// A value the bridge cannot read or write: a fault of the game's, not the player's.
    fn internal(error: serde_json::Error) -> Self {
        tracing::error!(%error, "a value does not cross the bridge");
        Self::World(TickWorldTask::UnknownError.into())
    }
}

/// The running game and the runtime its two tasks live on. The fields are dropped in
/// order: the engine first, whose senders are what its tasks wait on, so they end; the
/// runtime last.
pub struct Session {
    engine: Engine,
    published: watch::Receiver<WorldSnapshot>,
    ended: bool,
    /// [`PATIENCE`], shorter in tests.
    patience: Duration,
    runtime: Runtime,
}

impl Session {
    /// Start a new game, paused, that saves in `save_dir`.
    pub fn start(save_dir: PathBuf) -> anyhow::Result<Self> {
        // One thread for the game, whatever the interface is busy with.
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("game")
            .enable_time()
            .build()?;
        let engine = Engine::start(runtime.handle(), load_initial_world()?, save_dir)?;
        let published = engine.published();
        Ok(Self {
            engine,
            published,
            ended: false,
            patience: PATIENCE,
            runtime,
        })
    }

    /// The latest world published since the last call, if there is one (ENG-014).
    /// Worlds that came in between are skipped: the latest holds what they did.
    pub fn news(&mut self) -> Option<Value> {
        match self.published.has_changed() {
            Ok(true) => {}
            Ok(false) => return None,
            Err(_) => {
                // Said once: the stream stays ended.
                if !self.ended {
                    self.ended = true;
                    tracing::error!("the game has stopped: no world will come");
                }
                return None;
            }
        }
        let world = self.published.borrow_and_update().clone();
        serde_json::to_value(world)
            .map_err(|error| tracing::error!(%error, "a world does not cross the bridge"))
            .ok()
    }

    pub fn world(&self) -> Value {
        self.ask(self.engine.world.snapshot())
    }

    pub fn assign_ship_to_line(&self, ship_id: String, line_id: String) -> Value {
        self.ask(self.engine.world.assign_ship_to_line(ship_id, line_id))
    }

    pub fn unassign_ship(&self, ship_id: String) -> Value {
        self.ask(self.engine.world.unassign_ship(ship_id))
    }

    pub fn build_ship(&self, engine_id: String, payload_id: String) -> Value {
        self.ask(self.engine.world.build_ship(engine_id, payload_id))
    }

    pub fn preview_build(&self, engine_id: String, payload_id: String) -> Value {
        self.ask(self.engine.world.preview_build(engine_id, payload_id))
    }

    pub fn scrap_ship(&self, ship_id: String) -> Value {
        self.ask(self.engine.world.scrap_ship(ship_id))
    }

    /// `speed` is one of those a speed answer lists (ENG-034).
    pub fn set_speed(&self, speed: &str) -> Value {
        let speed: Result<SimSpeed, _> = serde_json::from_value(speed.into());
        answer(
            speed
                .map_err(Refusal::internal)
                .and_then(|speed| Ok(self.engine.world.select_speed(speed)?)),
        )
    }

    pub fn begin_build(&self) -> Value {
        answer(self.engine.world.begin_composing())
    }

    pub fn end_build(&self) -> Value {
        answer(self.engine.world.end_composing())
    }

    pub fn save(&self) -> Value {
        self.ask(self.engine.save())
    }

    pub fn save_slot(&self) -> Value {
        answer(Ok::<_, Refusal>(self.engine.save_slot()))
    }

    pub fn load(&self) -> Value {
        self.ask(self.engine.load())
    }

    /// Wait for the game's answer, at most [`PATIENCE`].
    fn ask<T: Serialize, E: Into<Refusal>>(
        &self,
        asked: impl Future<Output = Result<T, E>>,
    ) -> Value {
        match self
            .runtime
            .block_on(async { timeout(self.patience, asked).await })
        {
            Ok(outcome) => answer(outcome),
            Err(_) => {
                tracing::error!("the game did not answer in time");
                answer(Err::<(), _>(TickWorldError::from(
                    TickWorldTask::UnknownError,
                )))
            }
        }
    }
}

/// The one shape of an answer: `value` when accepted, `refusal` when not, the other
/// null.
fn answer<T: Serialize, E: Into<Refusal>>(outcome: Result<T, E>) -> Value {
    let value = outcome
        .map_err(Into::into)
        .and_then(|value| serde_json::to_value(value).map_err(Refusal::internal));
    match value {
        Ok(value) => json!({ "value": value, "refusal": null }),
        Err(refusal) => json!({ "value": null, "refusal": refusal }),
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    /// A game in a save folder of its own, removed with it.
    struct Played {
        session: Session,
        save_dir: PathBuf,
    }

    impl Drop for Played {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.save_dir);
        }
    }

    fn play(name: &str) -> Played {
        let folder = format!("spacetycoon-bridge-{name}-{}", std::process::id());
        let save_dir = std::env::temp_dir().join(folder);
        let _ = std::fs::remove_dir_all(&save_dir);
        Played {
            session: Session::start(save_dir.clone()).expect("the game starts"),
            save_dir,
        }
    }

    fn accepted(answer: Value) -> Value {
        assert_eq!(answer["refusal"], Value::Null, "refused");
        answer["value"].clone()
    }

    fn refused(answer: Value) -> Value {
        assert_eq!(answer["value"], Value::Null, "accepted");
        answer["refusal"].clone()
    }

    /// The next world published, waited for at most five seconds.
    fn next_world(session: &mut Session) -> Value {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(world) = session.news() {
                return world;
            }
            assert!(Instant::now() < deadline, "no world was published");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn test_a_new_game_is_read_whole_and_publishes_nothing_until_it_changes() {
        let mut game = play("new");
        let world = accepted(game.session.world());
        assert_eq!(world["tick"], 0);
        assert_eq!(world["ships"].as_array().map(Vec::len), Some(1));
        assert_eq!(game.session.news(), None);
    }

    // An accepted intent answers nothing but its acceptance: the world comes on the
    // published stream, once (ENG-014).
    #[test]
    fn test_an_accepted_intent_publishes_its_world_once() {
        let mut game = play("intents");
        let line = "earth-station-shuttle";
        let assigned = game
            .session
            .assign_ship_to_line("ship1".into(), line.into());
        assert_eq!(accepted(assigned), Value::Null);
        assert_eq!(
            next_world(&mut game.session)["ships"][0]["line_id"],
            line,
            "the published world holds what was asked"
        );
        assert_eq!(game.session.news(), None);

        accepted(game.session.unassign_ship("ship1".into()));
        accepted(game.session.scrap_ship("ship1".into()));
        assert_eq!(next_world(&mut game.session)["ships"], json!([]));
    }

    #[test]
    fn test_a_ship_is_previewed_then_built() {
        let game = play("build");
        let blocks = || ("chemical-mk1".to_string(), "passenger-1".to_string());
        let (engine, payload) = blocks();
        let preview = accepted(game.session.preview_build(engine, payload));
        assert_eq!(preview["blocker"], Value::Null);
        let (engine, payload) = blocks();
        accepted(game.session.build_ship(engine, payload));
        let world = accepted(game.session.world());
        assert_eq!(world["ships"].as_array().map(Vec::len), Some(2));
    }

    // A ship that is not there has one code, whichever rule found it missing (#84), and
    // refusals of the world and of the saves have one shape (#71).
    #[test]
    fn test_every_refusal_has_one_shape() {
        let game = play("refusals");
        let missing = json!({ "code": "ShipNotFound", "ship_id": "ghost" });
        let line = "earth-station-shuttle".to_string();
        let ghost = || "ghost".to_string();
        assert_eq!(
            refused(game.session.assign_ship_to_line(ghost(), line)),
            missing
        );
        assert_eq!(refused(game.session.unassign_ship(ghost())), missing);
        assert_eq!(refused(game.session.scrap_ship(ghost())), missing);
        assert_eq!(
            refused(game.session.load()),
            json!({ "code": "NoSavedGame" })
        );
        assert_eq!(
            refused(game.session.set_speed("warp")),
            json!({ "code": "UnknownError" })
        );
    }

    // ENG-030, ENG-032, SHB-064, SHB-065: the world ticks at the speed selected, and
    // each change answers the cadence in effect.
    #[test]
    fn test_the_game_ticks_at_the_speed_asked() {
        let mut game = play("speed");
        let fast = accepted(game.session.set_speed("fast"));
        assert_eq!(fast["tick_period_ms"], 250);
        assert!(next_world(&mut game.session)["tick"].as_u64() > Some(0));
        assert_eq!(accepted(game.session.begin_build())["speed"], "pause");
        assert_eq!(accepted(game.session.end_build())["speed"], "fast");
    }

    // A stopped game answers every request with the internal error, at once, and its
    // stream brings nothing more.
    #[test]
    fn test_a_stopped_game_refuses_and_publishes_nothing() {
        let mut game = play("stopped");
        game.session.engine.stop();
        assert_eq!(
            refused(game.session.world()),
            json!({ "code": "UnknownError" })
        );
        assert_eq!(game.session.news(), None);
        assert_eq!(game.session.news(), None);
    }

    // A game that does not answer in time is told as the internal error, not waited for.
    #[test]
    fn test_a_game_too_slow_to_answer_is_not_waited_for() {
        let mut game = play("slow");
        game.session.patience = Duration::from_millis(10);
        let never = std::future::pending::<Result<(), Refusal>>();
        assert_eq!(
            refused(game.session.ask(never)),
            json!({ "code": "UnknownError" })
        );
    }

    #[test]
    fn test_a_game_is_saved_and_loaded() {
        let game = play("save");
        assert_eq!(accepted(game.session.save_slot())["can_load"], false);
        let saved = accepted(game.session.save());
        assert_eq!(saved["state"], json!({ "kind": "saved", "tick": 0 }));
        accepted(game.session.scrap_ship("ship1".into()));
        assert_eq!(accepted(game.session.load())["speed"], "pause");
        let world = accepted(game.session.world());
        assert_eq!(world["ships"].as_array().map(Vec::len), Some(1));
    }
}
