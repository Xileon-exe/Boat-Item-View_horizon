//! Boat Item View for Horizon: the item held in hand stays visible while you
//! row a boat.
//!
//! A WebAssembly Horizon mod: one crate whose root implements
//! `mod_api::Hooks`, marked with `#[mod_api::horizon_mod]`
//! (`docs/modding/src/start/writing-hooks.md`).
//!
//! The original's behaviour lives in [`logic`] (ported one for one from
//! `me.soapsuds.boatiview.client.ClientHandler`) and its settings in
//! [`config`] (from `me.soapsuds.boatiview.fabric.config.BConfig`); both are
//! plain Rust with the original's constants, order and defaults, tested
//! without running the game (`cargo test`).

pub mod config;
pub mod logic;

mod glue;

pub use glue::Mod;
