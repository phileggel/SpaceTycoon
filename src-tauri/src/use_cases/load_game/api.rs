use spacetycoon_engine::use_cases::tick_world::Cadence;
use spacetycoon_runtime::{Engine, SaveGameError};
use tauri::State;

/// Load the saved game (SAV-020): the running world is replaced by the saved
/// one, paused. Answers the cadence the world now runs at.
#[tauri::command]
#[specta::specta]
pub async fn load_game(engine: State<'_, Engine>) -> Result<Cadence, SaveGameError> {
    engine.load().await
}

#[cfg(test)]
mod tests {
    use spacetycoon_runtime::SaveError;
    use tauri::Manager;

    use super::*;
    use crate::use_cases::app_playing;

    // The command, through the `State` Tauri hands it.
    #[tokio::test]
    async fn test_command_loads_what_was_saved_and_refuses_an_empty_slot() {
        let (app, _home) = app_playing();
        let engine: State<'_, Engine> = app.state();

        assert_eq!(
            load_game(app.state()).await,
            Err(SaveError::NoSavedGame.into())
        );

        engine.save().await.expect("the game saves");
        let cadence = load_game(app.state()).await.expect("the save loads");
        assert_eq!(cadence.tick_period_ms, None);
    }
}
