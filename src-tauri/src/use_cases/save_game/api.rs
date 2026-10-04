use tauri::State;

use crate::use_cases::shared::{GamePersistence, SaveGameError, SaveSlot};
use crate::use_cases::tick_world::TickWorldState;

/// Save the game to its slot (SAV-010) and answer what the slot now holds.
#[tauri::command]
#[specta::specta]
pub async fn save_game(
    world: State<'_, TickWorldState>,
    saves: State<'_, GamePersistence>,
) -> Result<SaveSlot, SaveGameError> {
    saves.save(&world).await
}

/// What the save slot holds (SAV-030): the view shows it and offers a load on
/// its verdict. Async so the file is read off the main thread; it has no
/// failure of its own — a slot that cannot be read is an answer.
#[tauri::command]
#[specta::specta]
pub async fn get_save_slot(saves: State<'_, GamePersistence>) -> Result<SaveSlot, SaveGameError> {
    Ok(saves.slot())
}

#[cfg(test)]
mod tests {
    use tauri::Manager;

    use super::*;
    use crate::use_cases::shared::game_persistence::tests::game;
    use crate::use_cases::shared::SaveSlotState;

    // The commands, through the `State` Tauri hands them.
    #[tokio::test]
    async fn test_commands_save_and_report_the_slot() {
        let game = game();
        let app = tauri::test::mock_app();
        app.manage(game.world);
        app.manage(game.saves);

        let empty = get_save_slot(app.state()).await.expect("always answers");
        assert_eq!(empty.state, SaveSlotState::Empty);

        let slot = save_game(app.state(), app.state())
            .await
            .expect("the game saves");
        assert_eq!(slot.state, SaveSlotState::Saved { tick: 0 });
        assert_eq!(get_save_slot(app.state()).await, Ok(slot));
    }
}
