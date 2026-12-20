//! Cartography bounded context — celestial bodies, routes, spatial
//! topology. V0 scope: Earth + Moon, one route between them.

pub mod domain;

pub use domain::{Body, Route};
