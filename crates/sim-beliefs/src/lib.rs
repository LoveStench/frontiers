//! What a decision-maker in Frontiers can know (DESIGN.md §16 item 3):
//! observations and memories, the public rules (the price formula, the hegemony score), known
//! geography (routes and charts) and seeded RNG streams.
//!
//! No ground truth lives here. `sim-ai` decides from these types only;
//! `sim-core` holds the truth and builds them from what each agent has seen.

pub mod belief;
pub mod chart;
pub mod contract;
pub mod hash;
pub mod hegemony;
pub mod market;
pub mod observe;
pub mod rng;
pub mod routes;

#[cfg(test)]
mod tests;
