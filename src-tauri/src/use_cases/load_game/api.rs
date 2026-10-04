use tauri::State;

use crate::use_cases::shared::{GamePersistence, SaveGameError};
use crate::use_cases::tick_world::{Cadence, TickWorldState};

/// Load the saved game (SAV-020): the running world is replaced by the saved
/// one, paused. Answers the cadence the world now runs at.
#[tauri::command]
#[specta::specta]
pub async fn load_game(
    world: State<'_, TickWorldState>,
    saves: State<'_, GamePersistence>,
) -> Result<Cadence, SaveGameError> {
    saves.load(&world).await
}

#[cfg(test)]
mod tests {
    use tauri::Manager;

    use super::*;
    use crate::use_cases::shared::game_persistence::tests::game;
    use crate::use_cases::shared::SaveError;

    // The command, through the `State` Tauri hands it.
    #[tokio::test]
    async fn test_command_loads_what_was_saved_and_refuses_an_empty_slot() {
        let game = game();
        let app = tauri::test::mock_app();
        app.manage(game.world);
        app.manage(game.saves);
        let world: State<'_, TickWorldState> = app.state();
        let saves: State<'_, GamePersistence> = app.state();

        assert_eq!(
            load_game(app.state(), app.state()).await,
            Err(SaveError::NoSavedGame.into())
        );

        saves.save(&world).await.expect("the game saves");
        let cadence = load_game(app.state(), app.state())
            .await
            .expect("the save loads");
        assert_eq!(cadence.tick_period_ms, None);
    }
}
