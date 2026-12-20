//! The running game as a shell holds it: started, played, stopped.

use std::path::PathBuf;
use std::time::Duration;

use spacetycoon_engine::use_cases::tick_world::{load_initial_world, SimSpeed};
use spacetycoon_runtime::{Engine, TickWorldError, TickWorldTask};
use tokio::runtime::Handle;
use tokio::time::sleep;

/// A game nobody saves: its folder is never created.
fn start() -> Engine {
    let world = load_initial_world().expect("the starting world loads");
    Engine::start(&Handle::current(), world, PathBuf::from("unused")).expect("the engine starts")
}

async fn tick(engine: &Engine) -> u64 {
    engine.world.snapshot().await.expect("the game runs").tick
}

// ENG-014, ENG-030: the game starts paused, ticks at the speed selected and publishes
// each world.
#[tokio::test(start_paused = true)]
async fn test_a_started_game_ticks_at_the_selected_speed() {
    let engine = start();
    sleep(Duration::from_secs(10)).await;
    assert_eq!(tick(&engine).await, 0, "a game starts paused");

    engine.world.select_speed(SimSpeed::Slow).expect("it runs");
    sleep(Duration::from_millis(3_500)).await;

    // One tick at once, then one a second.
    assert_eq!(tick(&engine).await, 4);
    assert_eq!(engine.published().borrow().tick, 4);
}

// A new game leaves nothing of the one before it: stopped, that one ticks no more, its
// stream ends and it refuses every request, while the new one runs.
#[tokio::test(start_paused = true)]
async fn test_a_stopped_game_leaves_nothing_ticking() {
    let first = start();
    let mut published = first.published();
    first.world.select_speed(SimSpeed::Fast).expect("it runs");
    sleep(Duration::from_secs(2)).await;

    first.stop();
    let second = start();
    second.world.select_speed(SimSpeed::Slow).expect("it runs");
    sleep(Duration::from_secs(2)).await;

    // The stream's end is what says the game is over.
    published.borrow_and_update();
    assert!(published.changed().await.is_err(), "its stream has ended");
    let refused = first.world.snapshot().await;
    assert!(matches!(
        refused,
        Err(TickWorldError::Task(TickWorldTask::UnknownError))
    ));
    assert!(first.world.select_speed(SimSpeed::Slow).is_err());
    assert!(tick(&second).await > 0);
}

// Letting go of a game stops it as well, even while it ticks.
#[tokio::test(start_paused = true)]
async fn test_a_dropped_game_stops() {
    let engine = start();
    engine.world.select_speed(SimSpeed::Fast).expect("it runs");
    let mut published = engine.published();
    drop(engine);
    sleep(Duration::from_secs(2)).await;
    published.borrow_and_update();
    assert!(published.changed().await.is_err(), "its stream has ended");
}
