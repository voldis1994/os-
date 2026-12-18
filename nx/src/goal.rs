//! NX-GOAL — typed objectives with budgets (§14).

#![cfg(feature = "std")]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalState {
    New,
    Understand,
    Plan,
    Research,
    Execute,
    Verify,
    Learn,
    Done,
    Blocked,
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct Goal {
    pub id: u64,
    pub objective: String,
    pub state: GoalState,
    pub blocker: Option<String>,
}

#[derive(Debug, Default)]
pub struct GoalEngine {
    next_id: u64,
    goals: Vec<Goal>,
}

impl GoalEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, objective: &str) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.goals.push(Goal {
            id,
            objective: objective.to_string(),
            state: GoalState::New,
            blocker: None,
        });
        id
    }

    pub fn cancel(&mut self, id: u64) -> bool {
        if let Some(g) = self.goals.iter_mut().find(|g| g.id == id) {
            g.state = GoalState::Cancelled;
            true
        } else {
            false
        }
    }

    pub fn list(&self) -> &[Goal] {
        &self.goals
    }

    pub fn mark_blocked(&mut self, id: u64, reason: &str) {
        if let Some(g) = self.goals.iter_mut().find(|g| g.id == id) {
            g.state = GoalState::Blocked;
            g.blocker = Some(reason.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_cancel() {
        let mut e = GoalEngine::new();
        let id = e.add("learn oak");
        assert!(e.cancel(id));
        assert_eq!(e.list()[0].state, GoalState::Cancelled);
    }
}
