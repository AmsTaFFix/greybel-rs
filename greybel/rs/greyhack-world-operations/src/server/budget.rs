use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use greyhack_world_programs::TreeId;
use tokio::sync::Notify;

type Tree = TreeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Owner {
    Tree(Tree),
    World,
}

#[derive(Default)]
pub(super) struct BudgetTable {
    tokens: RefCell<HashMap<Tree, u32>>,
    claims: RefCell<HashMap<Owner, usize>>,
    refill: Notify,
    throttled_trees: RefCell<HashSet<Tree>>,
}

impl BudgetTable {
    pub(super) fn claim(&self, claimant: Owner) -> Claim<'_> {
        *self.claims.borrow_mut().entry(claimant).or_default() += 1;

        Claim {
            table: self,
            claimant,
        }
    }

    fn has_contention(&self, claimant: Owner) -> bool {
        self.claims
            .borrow()
            .iter()
            .any(|(&other, &count)| other != claimant && count > 0)
    }

    pub(super) async fn draw(&self, tree: Tree, cap: u32) {
        loop {
            let refill = self.refill.notified();

            {
                let mut tokens = self.tokens.borrow_mut();
                let bucket = tokens.entry(tree).or_insert(cap);

                if *bucket > 0 {
                    *bucket -= 1;

                    return;
                }
            }

            if !self.has_contention(Owner::Tree(tree)) {
                return;
            }

            self.throttled_trees.borrow_mut().insert(tree);
            refill.await;
        }
    }

    pub(super) fn refill(&self, ticks: u64, tokens: u32, cap: u32) {
        let amount = u32::try_from(ticks.saturating_mul(u64::from(tokens))).unwrap_or(u32::MAX);

        for bucket in self.tokens.borrow_mut().values_mut() {
            *bucket = bucket.saturating_add(amount).min(cap);
        }

        self.refill.notify_waiters();
    }

    pub(super) fn take_throttle(&self, tree: Tree) -> bool {
        self.throttled_trees.borrow_mut().remove(&tree)
    }

    pub(super) fn remove(&self, trees: &[Tree]) {
        self.tokens
            .borrow_mut()
            .retain(|tree, _| !trees.contains(tree));
        self.throttled_trees
            .borrow_mut()
            .retain(|tree| !trees.contains(tree));
    }
}

pub(super) struct Claim<'t> {
    table: &'t BudgetTable,
    claimant: Owner,
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        let mut claims = self.table.claims.borrow_mut();

        if let Some(count) = claims.get_mut(&self.claimant) {
            *count -= 1;

            if *count == 0 {
                claims.remove(&self.claimant);
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/budget.rs"]
mod tests;
