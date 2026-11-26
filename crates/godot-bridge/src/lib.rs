//! GDExtension bridge between the sim and Godot.
//!
//! Stage 0 spike: one node that hands Godot a value computed in `sim-core`.

use godot::prelude::*;

/// The single unsafe item in the workspace: godot-rust's required entry point.
/// Kept in its own module so the `allow` covers only this.
#[allow(unsafe_code)]
mod entry {
    use godot::prelude::*;

    struct FrontiersExtension;

    #[gdextension]
    unsafe impl ExtensionLibrary for FrontiersExtension {}
}

/// Input the spike passes to `sim_core::spike_value`.
pub const SPIKE_INPUT: u32 = 100;

/// Exposes sim values to GDScript. Holds no game rules.
#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct SimBridge {
    base: Base<Node>,
}

#[godot_api]
impl SimBridge {
    /// The spike value from the sim, for display.
    #[func]
    fn spike_value(&self) -> i64 {
        spike_value_for_godot()
    }
}

/// Converts the sim value into Godot's integer type, saturating at `i64::MAX`.
#[must_use]
pub fn spike_value_for_godot() -> i64 {
    i64::try_from(sim_core::spike_value(SPIKE_INPUT)).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::spike_value_for_godot;

    #[test]
    fn spike_value_for_godot_matches_sim() {
        assert_eq!(spike_value_for_godot(), 5050);
    }
}
