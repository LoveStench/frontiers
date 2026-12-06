//! Decisions in Frontiers as pure functions over beliefs (DESIGN.md §16
//! item 3). Depends only on `sim-beliefs` and `sim-data`: it cannot name a
//! world, market, trader or fleet, so it cannot read ground truth.

pub mod coalition;
pub mod contract;
pub mod faction;
pub mod favours;
pub mod navy;
pub mod pirate;
pub mod posting;
pub mod supply;
pub mod trader;
pub mod war;

#[cfg(test)]
mod tests;
