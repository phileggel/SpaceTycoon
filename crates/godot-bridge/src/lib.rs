//! The bridge between Godot and the running game. [`session`] plays the game and
//! speaks JSON values, and is tested here; [`node`] hands it to GDScript as one node,
//! `Game`, and is tested inside Godot (`godot/tests/`). What crosses is written in
//! `docs/contracts/engine-contract.md`.

mod node;
mod session;
