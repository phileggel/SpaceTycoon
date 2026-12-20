//! Logistics bounded context — Line aggregate, ship assignment to lines,
//! and auto-shuttle progression. V0 scope: assign/unassign ship to a Line.

pub mod application;
pub mod domain;

pub use application::{EligibilityBlocker, LineEligibility, LogisticsError};
pub use domain::Line;
