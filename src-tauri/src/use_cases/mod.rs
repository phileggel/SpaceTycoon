//! Use cases — one Tauri `api.rs` each (B16), whose commands call the running
//! [`Engine`](spacetycoon_runtime::Engine).

pub mod load_game;
pub mod save_game;
pub mod tick_world;

/// An app playing the starting world, as the commands find it, and the folder it
/// saves in, removed with the second value.
#[cfg(test)]
fn app_playing() -> (tauri::App<tauri::test::MockRuntime>, SaveDir) {
    use spacetycoon_engine::use_cases::tick_world::load_initial_world;
    use std::sync::atomic::{AtomicU32, Ordering};
    use tauri::Manager;

    static NEXT: AtomicU32 = AtomicU32::new(0);
    let name = format!(
        "spacetycoon-commands-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let dir = std::env::temp_dir().join(name);
    let engine = spacetycoon_runtime::Engine::start(
        &tokio::runtime::Handle::current(),
        load_initial_world().expect("the starting world loads"),
        dir.clone(),
    )
    .expect("the engine starts");
    let app = tauri::test::mock_app();
    app.manage(engine);
    (app, SaveDir(dir))
}

#[cfg(test)]
struct SaveDir(std::path::PathBuf);

#[cfg(test)]
impl Drop for SaveDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
