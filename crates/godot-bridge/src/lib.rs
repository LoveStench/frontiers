//! GDExtension bridge between the sim and Godot (DESIGN.md §16).
//!
//! The UI sends commands in and receives snapshots and events out. The sim
//! runs on its own thread (`sim_thread`); `SimBridge` is the node GDScript uses.

pub mod boarding_dict;
pub mod combat_dict;
mod economy_dict;
mod factions_dict;
mod galaxy_dict;
mod player_dict;
pub mod ship_dict;
pub mod sim_bridge;
pub mod sim_thread;

/// The single unsafe item in the workspace: godot-rust's required entry point.
/// Kept in its own module so the `allow` covers only this.
#[allow(unsafe_code)]
mod entry {
    use godot::prelude::*;

    struct FrontiersExtension;

    #[gdextension]
    unsafe impl ExtensionLibrary for FrontiersExtension {}
}
