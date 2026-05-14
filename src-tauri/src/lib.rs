mod context;
mod shared;
mod use_cases;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt::init();

    let world = use_cases::tick_world::load_initial_world()
        .expect("V0 world seed should load before app startup");

    tauri::Builder::default()
        .manage(use_cases::tick_world::TickWorldState::new(world))
        .invoke_handler(tauri::generate_handler![
            use_cases::tick_world::api::get_world_snapshot,
            use_cases::tick_world::api::assign_ship_to_route,
            use_cases::tick_world::api::advance_tick,
        ])
        .setup(|_app| Ok(()))
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
