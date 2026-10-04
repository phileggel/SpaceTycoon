//! Economy bounded context — markets, prices, resource flows. V0
//! scope: one resource, two prices, naive equilibrium.

pub mod domain;

pub use domain::{Cargo, Credits, Market, PriceRule, Trend};
