use super::Decider;

/// Aggregate slice representing whether a task exists and its current plan version/text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanState {
    Absent,
    Present { version: u32, text: Option<String> },
}

/// Command to update a task's plan text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanCommand {
    Update { text: String },
}

/// Event emitted when a task's plan is updated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanEvent {
    Updated { version: u32, text: String },
}

/// Invariant violation returned by [`PlanDecider::decide`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanError {
    TaskNotFound,
    BlankText,
    VersionExhausted,
}

/// Pure decider owning task plan invariants (`Task` aggregate pilot).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanDecider;

impl Decider for PlanDecider {
    type State = PlanState;
    type Command = PlanCommand;
    type Event = PlanEvent;
    type Error = PlanError;

    fn initial_state() -> Self::State {
        PlanState::Absent
    }

    fn decide(
        command: &Self::Command,
        state: &Self::State,
    ) -> Result<Vec<Self::Event>, Self::Error> {
        let PlanState::Present { version, .. } = state else {
            return Err(PlanError::TaskNotFound);
        };
        let PlanCommand::Update { text } = command;
        if text.trim().is_empty() {
            return Err(PlanError::BlankText);
        }
        let Some(next_version) = version.checked_add(1) else {
            return Err(PlanError::VersionExhausted);
        };
        Ok(vec![PlanEvent::Updated {
            version: next_version,
            text: text.clone(),
        }])
    }

    fn evolve(_state: Self::State, event: &Self::Event) -> Self::State {
        match event {
            PlanEvent::Updated { version, text } => PlanState::Present {
                version: *version,
                text: Some(text.clone()),
            },
        }
    }
}
