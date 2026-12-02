use runlark_local::StoredEvent;
use std::sync::Arc;
use tokio::sync::{Notify, broadcast};

/// Notification emitted whenever new domain or wire events are persisted to `SQLite`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamEventNotification {
    pub session_id: String,
    pub run_id: String,
    pub seq: u64,
}

/// Post-commit fan-out notifier shared by daemon application services.
#[derive(Clone)]
pub struct AfterCommit {
    event_tx: broadcast::Sender<StreamEventNotification>,
    outbox_notify: Arc<Notify>,
    dsh_notify: Arc<Notify>,
    scheduler_notify: Arc<Notify>,
}

impl AfterCommit {
    /// Constructs a new [`AfterCommit`] handle sharing the daemon's notification channels.
    #[must_use]
    pub fn new(
        event_tx: broadcast::Sender<StreamEventNotification>,
        outbox_notify: Arc<Notify>,
        dsh_notify: Arc<Notify>,
        scheduler_notify: Arc<Notify>,
    ) -> Self {
        Self {
            event_tx,
            outbox_notify,
            dsh_notify,
            scheduler_notify,
        }
    }

    /// Broadcasts newly committed journal events and wakes background workers once.
    pub fn committed(&self, events: &[StoredEvent]) {
        for event in events {
            let _ = self.event_tx.send(StreamEventNotification {
                session_id: String::new(),
                run_id: event.run_id.0.clone(),
                seq: event.seq.0,
            });
        }
        self.outbox_notify.notify_one();
        self.dsh_notify.notify_one();
        self.scheduler_notify.notify_one();
    }
}
