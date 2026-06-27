//! Fleet infrastructure — loads reference data (the balance config) from disk.
//! The only layer in this BC permitted `serde_json` / I/O.

mod balance_loader;

pub use balance_loader::load_balance;
