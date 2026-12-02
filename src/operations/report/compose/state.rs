use indexmap::{IndexMap, IndexSet};
use indicatif::ProgressBar;

use crate::operations::{DeployPhase, OperationId};

#[derive(Clone, Copy, Default)]
pub(super) struct OutcomeCounts {
    pub(super) changed: usize,
    pub(super) unchanged: usize,
    pub(super) failed: usize,
    pub(super) ignored: usize,
    pub(super) skipped: usize,
}

impl OutcomeCounts {
    pub(super) fn summary(self) -> String {
        let mut parts = Vec::new();
        for (count, label) in [
            (self.changed, "changed"),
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
        } else if self.changed > 0 {
            "✔"
        } else {
            "─"
        }
    }

    pub(super) fn add(&mut self, other: Self) {
        self.changed += other.changed;
        self.unchanged += other.unchanged;
        self.failed += other.failed;
        self.ignored += other.ignored;
        self.skipped += other.skipped;
    }
}

pub(super) struct OperationProgress {
    pub(super) name: String,
    pub(super) total: usize,
    pub(super) completed: usize,
    pub(super) active_hosts: IndexSet<String>,
    pub(super) outcome: OutcomeCounts,
    pub(super) progress: Option<ProgressBar>,
    pub(super) rendered: bool,
}

pub(super) struct ComposeState {
    pub(super) phase: Option<DeployPhase>,
    pub(super) phase_progress: Option<ProgressBar>,
    pub(super) operations: IndexMap<OperationId, OperationProgress>,
}
