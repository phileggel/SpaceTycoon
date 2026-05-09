//! Bounded contexts. Each context exposes its own domain, application,
//! infrastructure, and Tauri api.rs surface. Contexts must not import
//! from each other (kit B13).

pub mod cartography;
pub mod economy;
pub mod fleet;
pub mod logistics;
