//! The Frontiers simulation: galaxy, factions, economy, crews, ship and boarding.
//!
//! Headless and deterministic (DESIGN.md §16). Nothing in this crate knows
//! about Godot, threads or system time.

pub mod boarding;
pub mod bubble;
pub mod build_id;
pub mod combat;
pub mod config;
pub mod contracts;
pub mod crews;
pub mod economy;
pub mod event;
pub mod factions;
pub mod factions_view;
pub mod famine;
pub mod fates;
pub mod fleets;
pub mod galaxy;
pub mod hegemony;
pub mod history;
pub mod host;
pub mod lever;
pub mod pirates;
pub mod reputation;
pub mod save;
pub mod seed;
pub mod ship;
pub mod sim;
pub mod time;
pub mod war;

pub use sim_beliefs::{hash, rng};

pub use build_id::BuildId;
pub use config::GenConfig;
pub use host::{CombatView, Command, Host, HostError, Snapshot, Speed};
pub use sim::Sim;
