use spacetycoon_engine::use_cases::tick_world::{FleetShip, LineCard, SimSpeed, WorldSnapshot};
use spacetycoon_runtime::{SaveGameError, SaveSlot, TickWorldError};

use crate::use_cases::{load_game, save_game, tick_world};
use spacetycoon_engine::context::cartography::{Body, Route};
use spacetycoon_engine::context::economy::Credits;
use spacetycoon_engine::context::fleet::{
    BuildBlocker, BuildPreview, EngineSpec, FleetError, PayloadSpec, PayloadType, ShipEngine,
    ShipPayload, ShipState, ShipView,
};
use spacetycoon_engine::context::logistics::{
    EligibilityBlocker, Line, LineEligibility, LogisticsError,
};
use spacetycoon_engine::shared::domain::Capability;

/// Create the Specta builder shared by the live Tauri runtime and the
/// `generate_bindings` dev binary. Single source of truth for the
/// typed BE↔FE bridge.
pub fn create_specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .typ::<Body>()
        .typ::<Credits>()
        .typ::<Route>()
        .typ::<ShipState>()
        .typ::<ShipView>()
        .typ::<ShipEngine>()
        .typ::<ShipPayload>()
        .typ::<PayloadType>()
        .typ::<Capability>()
        .typ::<EngineSpec>()
        .typ::<PayloadSpec>()
        .typ::<BuildBlocker>()
        .typ::<BuildPreview>()
        .typ::<Line>()
        .typ::<EligibilityBlocker>()
        .typ::<LineEligibility>()
        .typ::<LogisticsError>()
        .typ::<FleetError>()
        .typ::<TickWorldError>()
        .typ::<FleetShip>()
        .typ::<LineCard>()
        .typ::<WorldSnapshot>()
        .typ::<SimSpeed>()
        .typ::<SaveSlot>()
        .typ::<SaveGameError>()
        .commands(tauri_specta::collect_commands![
            tick_world::api::get_world_snapshot,
            tick_world::api::assign_ship_to_line,
            tick_world::api::unassign_ship,
            tick_world::api::build_ship,
            tick_world::api::preview_build,
            tick_world::api::scrap_ship,
            tick_world::api::set_sim_speed,
            tick_world::api::begin_build,
            tick_world::api::end_build,
            save_game::api::save_game,
            save_game::api::get_save_slot,
            load_game::api::load_game,
        ])
}
