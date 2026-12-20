use spacetycoon_engine::context::fleet::BuildPreview;
use spacetycoon_engine::use_cases::tick_world::{Cadence, SimSpeed, WorldSnapshot};
use spacetycoon_runtime::{Engine, TickWorldError};
use tauri::State;

#[tauri::command]
#[specta::specta]
pub async fn get_world_snapshot(
    engine: State<'_, Engine>,
) -> Result<WorldSnapshot, TickWorldError> {
    engine.world.snapshot().await
}

#[tauri::command]
#[specta::specta]
pub async fn assign_ship_to_line(
    engine: State<'_, Engine>,
    ship_id: String,
    line_id: String,
) -> Result<(), TickWorldError> {
    engine.world.assign_ship_to_line(ship_id, line_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn unassign_ship(
    engine: State<'_, Engine>,
    ship_id: String,
) -> Result<(), TickWorldError> {
    engine.world.unassign_ship(ship_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn build_ship(
    engine: State<'_, Engine>,
    engine_id: String,
    payload_id: String,
) -> Result<(), TickWorldError> {
    engine.world.build_ship(engine_id, payload_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn preview_build(
    engine: State<'_, Engine>,
    engine_id: String,
    payload_id: String,
) -> Result<BuildPreview, TickWorldError> {
    engine.world.preview_build(engine_id, payload_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn scrap_ship(engine: State<'_, Engine>, ship_id: String) -> Result<(), TickWorldError> {
    engine.world.scrap_ship(ship_id).await
}

/// Select the simulation speed (ENG-030) and return the cadence the world now
/// runs at. The scheduler watches it and retunes its cadence; `Pause` stops
/// ticks. Fails only if the scheduler task is gone, which is unrecoverable.
#[tauri::command]
#[specta::specta]
pub fn set_sim_speed(
    engine: State<'_, Engine>,
    speed: SimSpeed,
) -> Result<Cadence, TickWorldError> {
    engine.world.select_speed(speed)
}

/// The player starts composing a ship: the world pauses (SHB-064). Returns the
/// cadence the world now runs at.
#[tauri::command]
#[specta::specta]
pub fn begin_build(engine: State<'_, Engine>) -> Result<Cadence, TickWorldError> {
    engine.world.begin_composing()
}

/// The player leaves the build, built or cancelled: the speed selected before
/// is back (SHB-065). Returns the cadence the world now runs at. Safe to call
/// when no build is open: a view that has just started says so this way, so a
/// reload during a build cannot leave the world paused for nobody.
#[tauri::command]
#[specta::specta]
pub fn end_build(engine: State<'_, Engine>) -> Result<Cadence, TickWorldError> {
    engine.world.end_composing()
}

#[cfg(test)]
mod tests {
    use spacetycoon_runtime::TickWorldTask;
    use tauri::Manager;

    use super::*;
    use crate::use_cases::app_playing;

    fn is_unknown_error(error: &TickWorldError) -> bool {
        matches!(error, TickWorldError::Task(TickWorldTask::UnknownError))
    }

    // The commands themselves, through the `State` Tauri hands them: an engine
    // that has stopped reaches the wire as the typed internal error.
    #[tokio::test]
    async fn test_commands_report_a_stopped_engine_as_unknown_error() {
        let (app, _home) = app_playing();
        let engine: State<'_, Engine> = app.state();
        let mut published = engine.published();
        published.borrow_and_update();
        engine.stop();
        assert!(published.changed().await.is_err(), "the looper has ended");

        let snapshot = get_world_snapshot(app.state()).await;
        assert!(is_unknown_error(&snapshot.expect_err("the looper is gone")));
        let selected = set_sim_speed(app.state(), SimSpeed::Fast);
        assert!(is_unknown_error(
            &selected.expect_err("the scheduler is gone")
        ));
        let begun = begin_build(app.state());
        assert!(is_unknown_error(&begun.expect_err("the scheduler is gone")));
        let ended = end_build(app.state());
        assert!(is_unknown_error(&ended.expect_err("the scheduler is gone")));
    }

    // The speed commands answer the cadence through the same `State`.
    #[tokio::test]
    async fn test_speed_commands_answer_the_cadence() {
        let (app, _home) = app_playing();

        let selected = set_sim_speed(app.state(), SimSpeed::Slow).expect("scheduler alive");
        assert_eq!(selected.tick_period_ms, Some(1000));
        let begun = begin_build(app.state()).expect("scheduler alive");
        assert_eq!(begun.speed, SimSpeed::Pause);
        let ended = end_build(app.state()).expect("scheduler alive");
        assert_eq!(ended.speed, SimSpeed::Slow);
    }
}
