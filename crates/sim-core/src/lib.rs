//! The Frontiers simulation: galaxy, factions, economy, crews, ship and boarding.
//!
//! Headless and deterministic (DESIGN.md §16). Nothing in this crate knows
//! about Godot, threads or system time. Stage 1 holds the determinism core
//! and a toy world that exercises it.

pub mod boarding;
pub mod bubble;
pub mod build_id;
pub mod combat;
pub mod config;
pub mod event;
pub mod hash;
pub mod host;
pub mod rng;
pub mod save;
pub mod seed;
pub mod ship;
pub mod sim;
pub mod time;
pub mod toy;

pub use build_id::BuildId;
pub use config::GenConfig;
pub use host::{CombatView, Command, Host, HostError, Snapshot, Speed};
pub use sim::Sim;
