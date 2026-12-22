//! Notices when another program (usually the MCP server) rewrites the open file.

use std::time::{Duration, Instant, SystemTime};

/// Wait until a writer has finished before reading the file.
const SETTLE: Duration = Duration::from_millis(400);

#[derive(Debug, PartialEq, Eq)]
pub enum DiskChange {
    None,
    /// Changed on disk while there are unsaved edits; reported once.
    Conflict,
    Reload,
}

#[derive(Default)]
pub struct DiskWatcher {
    loaded: Option<SystemTime>,
    seen: Option<SystemTime>,
    settling_since: Option<Instant>,
    conflict: bool,
}

impl DiskWatcher {
    /// Record that memory and disk now agree.
    pub fn synced(&mut self, modified: Option<SystemTime>) {
        *self = Self {
            loaded: modified,
            seen: modified,
            settling_since: None,
            conflict: false,
        };
    }

    pub fn poll(&mut self, modified: SystemTime, dirty: bool, now: Instant) -> DiskChange {
        if self.loaded.is_some_and(|loaded| modified <= loaded) {
            self.settling_since = None;
            self.seen = Some(modified);
            return DiskChange::None;
        }
        if dirty {
            return self.report_conflict();
        }
        if self.seen != Some(modified) {
            self.seen = Some(modified);
            self.settling_since = Some(now);
            return DiskChange::None;
        }
        let settled = self
            .settling_since
            .is_some_and(|since| now.duration_since(since) >= SETTLE);
        if settled {
            return DiskChange::Reload;
        }
        DiskChange::None
    }

    fn report_conflict(&mut self) -> DiskChange {
        if std::mem::replace(&mut self.conflict, true) {
            return DiskChange::None;
        }
        DiskChange::Conflict
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
    }

    fn watching() -> DiskWatcher {
        let mut watcher = DiskWatcher::default();
        watcher.synced(Some(at(1)));
        watcher
    }

    #[test]
    fn an_unchanged_file_is_ignored() {
        assert_eq!(
            watching().poll(at(1), false, Instant::now()),
            DiskChange::None
        );
    }

    #[test]
    fn a_newer_file_is_reloaded_once_it_settles() {
        let (mut watcher, start) = (watching(), Instant::now());

        assert_eq!(watcher.poll(at(2), false, start), DiskChange::None);
        assert_eq!(
            watcher.poll(at(2), false, start + SETTLE / 2),
            DiskChange::None
        );
        assert_eq!(
            watcher.poll(at(2), false, start + SETTLE),
            DiskChange::Reload
        );
    }

    #[test]
    fn unsaved_edits_turn_a_change_into_a_single_conflict() {
        let (mut watcher, now) = (watching(), Instant::now());

        assert_eq!(watcher.poll(at(2), true, now), DiskChange::Conflict);
        assert_eq!(watcher.poll(at(2), true, now), DiskChange::None);
    }
}
