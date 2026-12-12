//! Sync engine: everything hides behind the `SyncEngine` trait so the
//! UI and save path never know which implementation is live.
//!
//! v1 ships `StubSync`. The real `GitSync` (system git against the
//! notes repo: debounced auto-commit, pull on start/timer, push after
//! commit, conflicts preserved as duplicate pages) lands in the next
//! tranche without changing any call site. See docs/DESIGN.md.

/// Coarse status shown in the header bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncStatus {
    /// No real engine configured (v1 skeleton).
    Stub,
    /// Working tree clean and in step with the remote.
    Clean,
    /// Local changes not yet pushed.
    Dirty,
    /// No network; work is queued locally. A normal state.
    Offline,
    /// A pull produced a content conflict; both versions were kept.
    Conflict(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncOutcome {
    NothingToDo,
    Synced,
    QueuedOffline,
}

#[derive(Debug)]
pub struct SyncError(pub String);

impl std::fmt::Display for SyncError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "sync error: {}", self.0)
    }
}
impl std::error::Error for SyncError {}

pub trait SyncEngine {
    fn status(&self) -> SyncStatus;
    fn pull(&self) -> Result<SyncOutcome, SyncError>;
    fn push(&self) -> Result<SyncOutcome, SyncError>;
}

/// v1 placeholder: reports `Stub` and does nothing. Never errors,
/// never touches the network or the working tree.
pub struct StubSync;

impl SyncEngine for StubSync {
    fn status(&self) -> SyncStatus {
        SyncStatus::Stub
    }
    fn pull(&self) -> Result<SyncOutcome, SyncError> {
        Ok(SyncOutcome::NothingToDo)
    }
    fn push(&self) -> Result<SyncOutcome, SyncError> {
        Ok(SyncOutcome::NothingToDo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stub_is_inert() {
        let s = StubSync;
        assert_eq!(s.status(), SyncStatus::Stub);
        assert_eq!(s.pull().unwrap(), SyncOutcome::NothingToDo);
        assert_eq!(s.push().unwrap(), SyncOutcome::NothingToDo);
    }
}
