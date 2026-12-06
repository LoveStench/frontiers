//! The day's contracts (DESIGN.md §6b): boards are reviewed, then posted
//! to from real state. Factions pay from what their treasuries hold above
//! the reserve; rewards of contracts no one did come back to them.

use super::Sim;

impl Sim {
    /// Reviews every board, then posts the day's contracts.
    pub(super) fn contracts_day(&mut self) {
        self.economy.contracts_daily();
        let mut budgets = self.contract_budgets();
        let before = budgets.clone();
        self.economy.post_deliveries(&mut budgets);
        for (f, (was, left)) in before.iter().zip(&budgets).enumerate() {
            if let Some(faction) = self.factions.get_mut(f) {
                faction.treasury = faction.treasury.saturating_sub(was - left);
            }
        }
        self.return_refunds();
    }

    /// What each faction may set aside for contracts today: its treasury
    /// above its reserve (x `reserve_pct` %).
    fn contract_budgets(&self) -> Vec<u64> {
        let pct = u64::from(self.economy.contracts.tuning.board.reserve_pct);
        self.factions
            .iter()
            .map(|f| f.treasury.saturating_sub(f.reserve * pct / 100))
            .collect()
    }

    /// Rewards and bonds of contracts that lapsed or failed go back to the
    /// factions that posted them.
    pub(super) fn return_refunds(&mut self) {
        for (f, credits) in std::mem::take(&mut self.economy.refunds) {
            if let Some(faction) = self.factions.get_mut(usize::from(f)) {
                faction.treasury += credits;
            }
        }
    }
}
