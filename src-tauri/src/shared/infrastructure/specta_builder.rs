use crate::context::cartography::{Body, Route};
use crate::context::economy::Credits;
use crate::use_cases::tick_world::{
    self, EligibilityBlocker, RouteEligibility, Ship, ShipState, World, WorldSnapshot,
};

/// Create the Specta builder shared by the live Tauri runtime and the
/// `generate_bindings` dev binary. Single source of truth for the
/// typed BE↔FE bridge.
pub fn create_specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .typ::<Body>()
        .typ::<Credits>()
        .typ::<Route>()
        .typ::<Ship>()
        .typ::<ShipState>()
        .typ::<World>()
        .typ::<EligibilityBlocker>()
        .typ::<RouteEligibility>()
        .typ::<WorldSnapshot>()
        .commands(tauri_specta::collect_commands![
            tick_world::api::get_world_snapshot,
            tick_world::api::assign_ship_to_route,
            tick_world::api::advance_tick,
        ])
}
