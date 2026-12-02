use crate::error::StorageError;
use runlark_domain::kernel::Decider;
use runlark_domain::{Revision, Timestamp};
use rusqlite::Connection;

/// Aggregate state loaded from `SQLite` paired with its optimistic-concurrency revision.
/// `Revision(0)` indicates the aggregate row is absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded<S> {
    pub state: S,
    pub revision: Revision,
}

/// Persistence contract for loading and saving a [`Decider`]'s state with expected-revision CAS.
pub trait Repository<D: Decider> {
    type Id: ?Sized;

    /// Loads the current state and revision for `id`, returning `Revision(0)` when absent.
    ///
    /// # Errors
    /// Returns [`StorageError`] if querying or decoding the row fails.
    fn load(conn: &Connection, id: &Self::Id) -> Result<Loaded<D::State>, StorageError>;

    /// Saves `state` for `id` when its stored revision equals `expected`, returning the new revision.
    ///
    /// # Errors
    /// Returns [`StorageError::RevisionMismatch`] on optimistic-concurrency conflict, or another
    /// [`StorageError`] if persistence fails.
    fn save(
        conn: &Connection,
        id: &Self::Id,
        expected: Revision,
        state: &D::State,
        now: Timestamp,
    ) -> Result<Revision, StorageError>;
}
