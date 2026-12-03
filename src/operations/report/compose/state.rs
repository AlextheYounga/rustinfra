use indexmap::{IndexMap, IndexSet};
use indicatif::ProgressBar;

use crate::operations::{DeployPhase, OperationId};

use super::logs::OperationLogs;

#[derive(Clone, Copy, Default)]
pub(super) struct OutcomeCounts {
    pub(super) ran: usize,
    pub(super) unchanged: usize,
    pub(super) failed: usize,
    pub(super) ignored: usize,
    pub(super) skipped: usize,
}

impl OutcomeCounts {
    pub(super) fn summary(self) -> String {
        let mut parts = Vec::new();
        for (count, label) in [
            (self.ran, "ran"),
            (self.unchanged, "unchanged"),
            (self.failed, "failed"),
            (self.ignored, "ignored"),
            (self.skipped, "skipped"),
        ] {
            if count > 0 {
                parts.push(format!("{count} {label}"));
            }
        }
        if parts.is_empty() { "no host operations".to_owned() } else { parts.join(" · ") }
    }

    pub(super) fn symbol(self) -> &'static str {
        if self.failed > 0 {
            "✘"
        } else if self.ignored > 0 {
            "!"
        } else if self.ran > 0 {
            "✔"
        } else {
            "─"
        }
    }

    pub(super) fn add(&mut self, other: Self) {
        self.ran += other.ran;
        self.unchanged += other.unchanged;
        self.failed += other.failed;
        self.ignored += other.ignored;
        self.skipped += other.skipped;
    }

    pub(super) fn operation_summary(self, total: usize) -> String {
        let accounted = self.ran + self.unchanged + self.failed + self.ignored + self.skipped;
        let summary = if total == 1 {
            if self.ran == 1 {
                "ran".to_owned()
            } else if self.unchanged == 1 {
                "unchanged".to_owned()
            } else if self.failed == 1 {
                "failed".to_owned()
            } else if self.ignored == 1 {
                "ignored".to_owned()
            } else if self.skipped == 1 {
                "skipped".to_owned()
            } else {
                self.summary()
            }
        } else {
            self.summary()
        };
        format!("{accounted}/{total} · {summary}")
    }
}

pub(super) struct OperationProgress {
    pub(super) name: String,
    pub(super) total: usize,
    pub(super) completed: usize,
    pub(super) active_hosts: IndexSet<String>,
    pub(super) outcome: OutcomeCounts,
    pub(super) progress: Option<ProgressBar>,
    pub(super) log_progress: Option<ProgressBar>,
    pub(super) logs: OperationLogs,
    pub(super) rendered: bool,
}

pub(super) struct ComposeState {
    pub(super) phase: Option<DeployPhase>,
    pub(super) phase_progress: Option<ProgressBar>,
    pub(super) operations: IndexMap<OperationId, OperationProgress>,
}
