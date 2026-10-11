//! One whole game session against the real backend (FLOW-017): the commands a
//! player's clicks send, in the order a player sends them, with the real
//! scheduler ticking in between and the real save file. Everything is read as
//! the interface reads it — the snapshot's wire JSON.
//!
//! The clock is tokio's, paused: the scheduler's ticks fire in order at their
//! real cadence while the test waits no real time.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use spacetycoon_lib::use_cases::load_game::api::load_game;
use spacetycoon_lib::use_cases::save_game::api::{get_save_slot, save_game};
use spacetycoon_lib::use_cases::tick_world::api::{
    assign_ship_to_line, begin_build, build_ship, end_build, get_world_snapshot, preview_build,
    scrap_ship, set_sim_speed, unassign_ship,
};
use spacetycoon_lib::use_cases::tick_world::{self, SimSpeed};
use tauri::test::MockRuntime;
use tauri::{App, Listener, Manager};

const LINE: &str = "earth-station-shuttle";
const MOON_RUN: &str = "station-moon-run";
/// How long, on the game's clock, a step may take before the session fails.
const PATIENCE: Duration = Duration::from_secs(3 * 60 * 60);

/// The folder the game keeps its data in for this run, removed when the
/// session ends, passed or failed.
struct DataHome(PathBuf);

impl DataHome {
    /// A folder of its own, named to the system as the place for app data, so
    /// the session never reads or writes a player's saved game.
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("spacetycoon-session-{}", std::process::id()));
        std::env::set_var("XDG_DATA_HOME", &dir);
        Self(dir)
    }
}

impl Drop for DataHome {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The backend as the game starts it (`start_engine`), on the test's runtime.
///
/// `async_runtime::set` may be called once in a process, and the runtime it
/// names ends with its test: this file holds one test. Another session goes in
/// a file of its own, which cargo runs as its own process.
fn boot(data_home: &DataHome) -> App<MockRuntime> {
    tauri::async_runtime::set(tokio::runtime::Handle::current());
    let world = tick_world::load_initial_world().expect("the starting world loads");
    let app = tauri::test::mock_app();
    let save_dir = app.path().app_data_dir().expect("the app data folder");
    assert!(
        save_dir.starts_with(&data_home.0),
        "the session would save in {save_dir:?}, outside its own folder"
    );
    spacetycoon_lib::start_engine(app.handle(), world).expect("the engine starts");
    app
}

/// The world as the interface receives it.
async fn world(app: &App<MockRuntime>) -> Value {
    let snapshot = get_world_snapshot(app.state())
        .await
        .expect("the backend answers");
    serde_json::to_value(snapshot).expect("the snapshot serializes")
}

fn ship<'a>(world: &'a Value, id: &str) -> &'a Value {
    world["ships"]
        .as_array()
        .expect("ships")
        .iter()
        .find(|ship| ship["id"] == id)
        .unwrap_or_else(|| panic!("no ship {id} in {}", world["ships"]))
}

fn credits(world: &Value) -> i64 {
    world["credits"].as_i64().expect("credits")
}

fn tick(world: &Value) -> u64 {
    world["tick"].as_u64().expect("tick")
}

/// Let the game run until `reached` holds, and answer the world it held in.
async fn until(app: &App<MockRuntime>, what: &str, reached: impl Fn(&Value) -> bool) -> Value {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let now = world(app).await;
        if reached(&now) {
            return now;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the game never reached: {what} (tick {}, credits {})",
            tick(&now),
            credits(&now)
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test(start_paused = true)]
async fn test_a_whole_game_session_plays_through() {
    let data_home = DataHome::new();
    let app = boot(&data_home);
    // Every world the looper publishes reaches the interface as an event.
    let published = Arc::new(AtomicU64::new(0));
    let counter = Arc::clone(&published);
    app.listen("world-updated", move |_| {
        counter.fetch_add(1, Ordering::Relaxed);
    });

    // The game opens paused on the starting world: one idle ship, nothing saved.
    let start = world(&app).await;
    assert_eq!(tick(&start), 0);
    assert_eq!(start["ships"].as_array().expect("ships").len(), 1);
    assert_eq!(ship(&start, "ship1")["activity"]["kind"], "idle");
    // It says what it can do, its line what it needs, and the two agree.
    assert_eq!(
        ship(&start, "ship1")["capabilities"],
        serde_json::json!(["atmospheric"])
    );
    assert_eq!(
        start["lines"][0]["requires"],
        serde_json::json!(["atmospheric"])
    );
    assert_eq!(
        start["engine_catalog"][0]["capabilities"],
        serde_json::json!(["atmospheric"])
    );
    let opened = end_build(app.state()).expect("the view learns the speed");
    assert_eq!(opened.tick_period_ms, None);
    let slot = get_save_slot(app.state()).await.expect("the slot answers");
    assert!(!slot.can_load);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(tick(&world(&app).await), 0, "a paused world does not tick");

    // The first ship takes the line it is offered, and the clock is started.
    let offered = &ship(&start, "ship1")["line_options"][0];
    assert_eq!(offered["line_id"], LINE);
    assert_eq!(offered["eligible"], true);
    assign_ship_to_line(app.state(), "ship1".into(), LINE.into())
        .await
        .expect("the ship takes the line");
    let assigned = world(&app).await;
    assert_eq!(ship(&assigned, "ship1")["activity"]["kind"], "loading");
    assert_eq!(assigned["lines"][0]["ship_names"][0], "Ship 1");
    let fast = set_sim_speed(app.state(), SimSpeed::Fast).expect("a speed is picked");
    assert_eq!(fast.tick_period_ms, Some(250));

    // It leaves, moves between the two bodies, and its arrival pays.
    let under_way = until(&app, "ship1 in transit, past its first tick", |world| {
        let ship = ship(world, "ship1");
        ship["activity"]["kind"] == "in-transit"
            && ship["activity"]["progress_ticks"].as_u64() > Some(0)
    })
    .await;
    let x = ship(&under_way, "ship1")["position"][0]
        .as_f64()
        .expect("x");
    assert!(
        x > 0.0 && x < 40.0,
        "between Earth and the station, got {x}"
    );
    let before_arrival = credits(&under_way);
    let arrived = until(&app, "ship1 loading at the station", |world| {
        ship(world, "ship1")["activity"]["body_name"] == "Earth Space Station"
    })
    .await;
    assert!(
        credits(&arrived) > before_arrival,
        "an arrival pays: {} then {}",
        before_arrival,
        credits(&arrived)
    );

    // The player saves up for a freighter, composes it with the world paused,
    // and builds it.
    let afforded = until(&app, "a freighter can be afforded", |world| {
        credits(world) >= 570_000
    })
    .await;
    let composing = begin_build(app.state()).expect("the build view opens");
    assert_eq!(composing.speed, SimSpeed::Pause);
    let preview = preview_build(app.state(), "chemical-mk1".into(), "freight-1".into())
        .await
        .expect("the pair previews");
    assert!(preview.blocker.is_none(), "got {:?}", preview.blocker);
    // The world is paused while a ship is composed, so the credits hold still.
    let paid = credits(&world(&app).await);
    build_ship(app.state(), "chemical-mk1".into(), "freight-1".into())
        .await
        .expect("the freighter is built");
    let built = world(&app).await;
    assert_eq!(credits(&built), paid - preview.build_cost);
    assert_eq!(built["ships"].as_array().expect("ships").len(), 2);
    assert_eq!(ship(&built, "ship2")["payload"]["payload_type"], "freight");
    let resumed = end_build(app.state()).expect("the build view closes");
    assert_eq!(resumed.speed, SimSpeed::Fast);
    assert!(tick(&built) >= tick(&afforded));

    // The freighter runs the line and its first delivery earns the price gap.
    assign_ship_to_line(app.state(), "ship2".into(), LINE.into())
        .await
        .expect("the freighter takes the line");
    let delivered = until(&app, "the freighter's first delivery", |world| {
        world["market"]["last_delivery"]["ship_name"] == "Ship 2"
    })
    .await;
    let delivery = &delivered["market"]["last_delivery"];
    assert!(delivery["units"].as_u64() > Some(0));
    assert!(
        delivery["earned"].as_i64() > Some(0),
        "sold where it is dearer: {delivery}"
    );

    // With the freighter earning, the player saves up for a deep-space
    // freighter. It is delivered in orbit, cannot take the Earth shuttle, takes
    // the Moon run and reaches the Moon. Whether that trip pays depends on the
    // station holding more ice than the Moon (MKT-030), which one small
    // freighter does not achieve (DEBT-052): the price rule on the Moon run is
    // proven in the world's own tests, on a stocked station.
    let lunar_cost = preview_build(app.state(), "tide-mk1".into(), "freight-1".into())
        .await
        .expect("the pair previews")
        .build_cost;
    let moon_afforded = until(&app, "a deep-space freighter can be afforded", |world| {
        credits(world) >= lunar_cost
    })
    .await;
    assert!(tick(&moon_afforded) > tick(&afforded));
    begin_build(app.state()).expect("the build view opens");
    build_ship(app.state(), "tide-mk1".into(), "freight-1".into())
        .await
        .expect("the deep-space freighter is built");
    end_build(app.state()).expect("the build view closes");
    let orbit = world(&app).await;
    assert_eq!(
        ship(&orbit, "ship3")["capabilities"],
        serde_json::json!(["deep-space"])
    );
    assert_eq!(
        ship(&orbit, "ship3")["activity"]["body_name"],
        "Earth Space Station"
    );
    let offered = ship(&orbit, "ship3")["line_options"]
        .as_array()
        .expect("options")
        .clone();
    let option = |line: &str| {
        offered
            .iter()
            .find(|option| option["line_id"] == line)
            .unwrap_or_else(|| panic!("no option for {line}"))
            .clone()
    };
    assert_eq!(option(LINE)["blocker"]["kind"], "missing-capabilities");
    assert_eq!(
        option(LINE)["blocker"]["missing"],
        serde_json::json!(["atmospheric"])
    );
    assert_eq!(option(MOON_RUN)["eligible"], true);
    assert!(
        assign_ship_to_line(app.state(), "ship3".into(), LINE.into())
            .await
            .is_err(),
        "a deep-space ship is refused the Earth shuttle"
    );
    assign_ship_to_line(app.state(), "ship3".into(), MOON_RUN.into())
        .await
        .expect("the deep-space freighter takes the Moon run");
    let on_the_moon = until(&app, "the deep-space freighter at the Moon", |world| {
        ship(world, "ship3")["activity"]["body_name"] == "Moon"
    })
    .await;
    assert_eq!(
        ship(&on_the_moon, "ship3")["line_name"],
        "Station <-> Moon Run"
    );
    assert!(
        on_the_moon["market"]["rows"]
            .as_array()
            .expect("market rows")
            .iter()
            .any(|row| row["body_name"] == "Moon"),
        "the Moon trades"
    );

    // The game is saved, goes on, and a load brings the saved moment back, paused.
    let saved_slot = save_game(app.state(), app.state())
        .await
        .expect("the game saves");
    assert!(saved_slot.can_load);
    let saved_at = serde_json::to_value(saved_slot).expect("the slot serializes")["state"]["tick"]
        .as_u64()
        .expect("the slot says the tick it was saved at");
    let later = until(&app, "twenty ticks after the save", |world| {
        tick(world) >= saved_at + 20
    })
    .await;
    let loaded = load_game(app.state(), app.state())
        .await
        .expect("the save loads");
    assert_eq!(loaded.speed, SimSpeed::Pause);
    let restored = world(&app).await;
    assert_eq!(
        tick(&restored),
        saved_at,
        "the saved moment, not a later one"
    );
    assert!(tick(&restored) < tick(&later));
    assert_eq!(restored["ships"].as_array().expect("ships").len(), 3);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(
        tick(&world(&app).await),
        tick(&restored),
        "a loaded world waits"
    );
    set_sim_speed(app.state(), SimSpeed::Fast).expect("the clock is restarted");
    until(&app, "the loaded world ticking again", |world| {
        tick(world) > tick(&restored)
    })
    .await;

    // The first ship is taken off its line in transit: it says it will park,
    // finishes its leg, parks, and can then be scrapped.
    // The clock is stopped for the click, so the ship is still under way when
    // the unassign lands.
    until(&app, "ship1 in transit again", |world| {
        ship(world, "ship1")["activity"]["kind"] == "in-transit"
    })
    .await;
    set_sim_speed(app.state(), SimSpeed::Pause).expect("the clock is stopped");
    let stopped = until(&app, "ship1 in transit, the world at rest", |world| {
        ship(world, "ship1")["activity"]["kind"] == "in-transit"
    })
    .await;
    unassign_ship(app.state(), "ship1".into())
        .await
        .expect("the unassign is taken");
    let parking = world(&app).await;
    assert_eq!(tick(&parking), tick(&stopped));
    assert_eq!(ship(&parking, "ship1")["parks_on_arrival"], true);
    assert_eq!(ship(&parking, "ship1")["can_unassign"], false);
    set_sim_speed(app.state(), SimSpeed::Fast).expect("the clock is restarted");
    let parked = until(&app, "ship1 parked", |world| {
        ship(world, "ship1")["activity"]["kind"] == "idle"
    })
    .await;
    assert_eq!(ship(&parked, "ship1")["can_scrap"], true);
    scrap_ship(app.state(), "ship1".into())
        .await
        .expect("an idle ship is scrapped");
    let end = world(&app).await;
    assert_eq!(end["ships"].as_array().expect("ships").len(), 2);
    assert_eq!(
        ship(&end, "ship2")["line_name"],
        "Earth <-> Station Shuttle"
    );

    // The bridge forwards the latest world, and may skip one a newer replaced.
    assert!(
        published.load(Ordering::Relaxed) > 0,
        "the worlds the looper publishes reach the interface as `world-updated`"
    );
}
