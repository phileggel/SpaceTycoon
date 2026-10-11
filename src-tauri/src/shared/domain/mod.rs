//! Shared Kernel — domain concepts deliberately shared across bounded
//! contexts (`docs/ddd-reference.md` § Shared Kernel): the capability tier,
//! which fleet gives a ship, cartography asks of a route and logistics
//! compares.

pub mod tier;

pub use tier::Tier;
