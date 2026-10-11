//! Shared Kernel — domain concepts deliberately shared across bounded
//! contexts (`docs/ddd-reference.md` § Shared Kernel): the capabilities, which
//! fleet gives a ship, cartography asks of a route and logistics compares.

pub mod capability;

pub use capability::{missing, Capabilities, Capability};
