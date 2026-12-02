pub mod plan;

/// Pure aggregate transition contract: `decide(command, state) -> events` and
/// `evolve(state, event) -> state`.
pub trait Decider {
    type State;
    type Command;
    type Event;
    type Error;

    /// Returns the absent/initial aggregate state before any event is applied.
    fn initial_state() -> Self::State;

    /// Validates `command` against `state` and returns the ordered domain events to record.
    ///
    /// # Errors
    /// Returns `Self::Error` if `command` is rejected in `state`.
    fn decide(
        command: &Self::Command,
        state: &Self::State,
    ) -> Result<Vec<Self::Event>, Self::Error>;

    /// Evolves `state` by applying a single recorded `event`.
    fn evolve(state: Self::State, event: &Self::Event) -> Self::State;
}

/// Folds `events` over `state` in order using [`Decider::evolve`].
#[must_use]
pub fn fold<D: Decider>(state: D::State, events: &[D::Event]) -> D::State {
    let mut current = state;
    for event in events {
        current = D::evolve(current, event);
    }
    current
}
