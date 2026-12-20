use spacetycoon_runtime::{Engine, SaveGameError, SaveSlot};
use tauri::State;

/// Save the game to its slot (SAV-010) and answer what the slot now holds.
#[tauri::command]
#[specta::specta]
pub async fn save_game(engine: State<'_, Engine>) -> Result<SaveSlot, SaveGameError> {
    engine.save().await
}

/// What the save slot holds (SAV-030): the view shows it and offers a load on
/// its verdict. Async so the file is read off the main thread; it has no
/// failure of its own — a slot that cannot be read is an answer.
#[tauri::command]
#[specta::specta]
pub async fn get_save_slot(engine: State<'_, Engine>) -> Result<SaveSlot, SaveGameError> {
    Ok(engine.save_slot())
}

#[cfg(test)]
mod tests {
    use spacetycoon_runtime::SaveSlotState;
    use tauri::Manager;

    use super::*;
    use crate::use_cases::app_playing;

    // The commands, through the `State` Tauri hands them.
    #[tokio::test]
    async fn test_commands_save_and_report_the_slot() {
        let (app, _home) = app_playing();

        let empty = get_save_slot(app.state()).await.expect("always answers");
        assert_eq!(empty.state, SaveSlotState::Empty);

        let slot = save_game(app.state()).await.expect("the game saves");
        assert_eq!(slot.state, SaveSlotState::Saved { tick: 0 });
        assert_eq!(get_save_slot(app.state()).await, Ok(slot));
    }
}
