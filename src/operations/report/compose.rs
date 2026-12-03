use std::env;
use std::io::{self, IsTerminal, Write};
use std::sync::Mutex;
use std::time::Duration;

use console::{Term, measure_text_width, style};
use indexmap::IndexMap;
use indicatif::{MultiProgress, ProgressBar, ProgressDrawTarget, ProgressStyle};

use super::{
    DeployPhase, DeployPreview, DeployReporter, DeploySummary, HostOperationReport, HostOperationStatus, OperationId,
    OperationOutput, TextReporter,
};
use crate::connectors::OutputStream;

mod layout;
mod state;

use layout::{operation_prefix, operation_row, plan_outcome, plural, plural_u64};
use state::{ComposeState, OperationProgress, OutcomeCounts};

/// Operation-oriented animated output for interactive terminals.
pub struct ComposeReporter {
    progress: MultiProgress,
    state: Mutex<ComposeState>,
    fallback: Option<TextReporter>,
    writer: Mutex<Box<dyn Write + Send>>,
    indicator_column: usize,
}

impl ComposeReporter {
    #[must_use]
    pub fn auto() -> Self {
        let supports_animation =
            io::stderr().is_terminal() && env::var_os(concat!("TER", "M")).is_none_or(|terminal| terminal != "dumb");
        if supports_animation {
            Self::animated_with_writer_at_width(
                ProgressDrawTarget::stderr(),
                io::stderr(),
                usize::from(Term::stderr().size().1),
            )
        } else {
            Self {
                progress: MultiProgress::with_draw_target(ProgressDrawTarget::hidden()),
                state: Mutex::new(ComposeState { phase: None, phase_progress: None, operations: IndexMap::new() }),
                fallback: Some(TextReporter::new(io::stderr())),
                writer: Mutex::new(Box::new(io::sink())),
                indicator_column: 80,
            }
        }
    }

    #[must_use]
    pub fn animated(draw_target: ProgressDrawTarget) -> Self {
        Self::animated_with_writer(draw_target, io::stderr())
    }

    #[must_use]
    pub fn animated_with_writer(draw_target: ProgressDrawTarget, writer: impl Write + Send + 'static) -> Self {
        Self::animated_with_writer_at_width(draw_target, writer, 80)
    }

    fn animated_with_writer_at_width(
        draw_target: ProgressDrawTarget,
        writer: impl Write + Send + 'static,
        indicator_column: usize,
    ) -> Self {
        Self {
            progress: MultiProgress::with_draw_target(draw_target),
            state: Mutex::new(ComposeState { phase: None, phase_progress: None, operations: IndexMap::new() }),
            fallback: None,
            writer: Mutex::new(Box::new(writer)),
            indicator_column,
        }
    }

    fn print_line(&self, line: &str) {
        self.progress.suspend(|| {
            let Ok(mut writer) = self.writer.lock() else {
                return;
            };
            let _ = writeln!(writer, "{line}");
            let _ = writer.flush();
        });
    }

    fn print_status(&self, text: &str, symbol: &str) {
        let text_column = self.indicator_column.saturating_sub(measure_text_width(symbol).saturating_add(1));
        let padding = text_column.saturating_sub(measure_text_width(text));
        self.print_line(&format!("{text}{} {symbol}", " ".repeat(padding)));
    }

    fn finish_progress(&self, progress: &ProgressBar) {
        progress.finish_and_clear();
        self.progress.remove(progress);
    }

    fn finish_operation(&self, operation_id: &OperationId) {
        let finished = {
            let Ok(mut state) = self.state.lock() else {
                return;
            };
            let Some(operation) = state.operations.get_mut(operation_id) else {
                return;
            };
            if operation.rendered || operation.completed < operation.total {
                return;
            }
            operation.rendered = true;
            (operation.progress.take(), operation.name.clone(), operation.outcome, operation.total)
        };
        if let Some(progress) = finished.0 {
            self.finish_progress(&progress);
        }
        let outcome = finished.2.operation_summary(finished.3);
        self.print_status(&operation_row(self.indicator_column, &finished.1, &outcome), finished.2.symbol());
    }
}

fn phase_progress(total: usize) -> ProgressBar {
    ProgressBar::with_draw_target(Some(total as u64), ProgressDrawTarget::hidden())
        .with_style(spinner_style("{prefix:.bold} {pos}/{len} {wide_msg} {spinner:.cyan}"))
}

fn plan_progress() -> ProgressBar {
    ProgressBar::with_draw_target(None, ProgressDrawTarget::hidden())
        .with_style(spinner_style("{prefix:.bold} {wide_msg} {spinner:.cyan}"))
}

fn operation_progress() -> ProgressBar {
    ProgressBar::with_draw_target(None, ProgressDrawTarget::hidden())
        .with_style(spinner_style("{prefix:.bold} {wide_msg:>} {spinner:.cyan}"))
}

fn spinner_style(template: &str) -> ProgressStyle {
    ProgressStyle::with_template(template)
        .unwrap_or_else(|_| ProgressStyle::default_spinner())
        .tick_strings(&["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"])
}

impl DeployReporter for ComposeReporter {
    fn deploy_started(&self, hosts: usize) {
        if self.fallback.is_none() {
            self.print_line(&format!("Deploy {hosts} {}", plural(hosts, "host", "hosts")));
            self.print_line("");
        }
    }

    fn phase_started(&self, phase: DeployPhase, total: usize) {
        if self.fallback.is_some() {
            return;
        }
        if phase == DeployPhase::Apply {
            self.print_line("Apply");
            let Ok(mut state) = self.state.lock() else {
                return;
            };
            state.phase = Some(phase);
            return;
        }
        let progress = if phase == DeployPhase::Plan { plan_progress() } else { phase_progress(total) };
        progress.set_prefix(phase.label());
        if phase == DeployPhase::Plan {
            progress.set_message("inspecting host state");
        }
        progress.enable_steady_tick(Duration::from_millis(80));
        let progress = self.progress.add(progress);
        let Ok(mut state) = self.state.lock() else {
            progress.finish_and_clear();
            return;
        };
        state.phase = Some(phase);
        state.phase_progress = Some(progress);
    }

    fn phase_progress(&self, phase: DeployPhase, completed: usize, message: &str) {
        if self.fallback.is_some() {
            return;
        }
        if phase == DeployPhase::Plan {
            return;
        }
        let Ok(state) = self.state.lock() else {
            return;
        };
        if state.phase == Some(phase) {
            if let Some(progress) = &state.phase_progress {
                progress.set_position(completed as u64);
                progress.set_message(message.to_owned());
            }
        }
    }

    fn phase_finished(&self, phase: DeployPhase) {
        if self.fallback.is_some() {
            return;
        }
        if phase == DeployPhase::Apply {
            let (unfinished, total) = {
                let Ok(mut state) = self.state.lock() else {
                    return;
                };
                state.phase = None;
                let mut unfinished = Vec::new();
                let mut total = OutcomeCounts::default();
                for (id, operation) in &mut state.operations {
                    operation.outcome.skipped += operation.total.saturating_sub(operation.completed);
                    total.add(operation.outcome);
                    if !operation.rendered {
                        operation.completed = operation.total;
                        unfinished.push(id.clone());
                    }
                }
                (unfinished, total)
            };
            for operation in unfinished {
                self.finish_operation(&operation);
            }
            self.print_status(&format!("Apply       {}", total.summary()), total.symbol());
            self.print_line("");
            return;
        }
        let progress = {
            let Ok(mut state) = self.state.lock() else {
                return;
            };
            if state.phase != Some(phase) {
                return;
            }
            state.phase = None;
            state.phase_progress.take()
        };
        let Some(progress) = progress else {
            return;
        };
        let total = progress.length().unwrap_or(progress.position());
        self.finish_progress(&progress);
        if phase != DeployPhase::Plan {
            self.print_status(
                &format!("{} {total}/{total} {}", phase.completed_label(), plural_u64(total, "host", "hosts")),
                "✓",
            );
        }
    }

    fn proposed_changes(&self, preview: &DeployPreview) {
        if let Some(fallback) = &self.fallback {
            fallback.proposed_changes(preview);
            return;
        }
        let changes = preview.operations.iter().map(|operation| operation.change_hosts.len()).sum::<usize>();
        let unchanged = preview.operations.iter().map(|operation| operation.no_change_hosts.len()).sum::<usize>();
        let operation_count = preview.operations.len();
        self.print_status(
            &format!(
                "Plan    {operation_count} {} · {changes} to run · {unchanged} unchanged",
                plural(operation_count, "operation", "operations"),
            ),
            "✓",
        );
        let mut name_counts = IndexMap::<&str, usize>::new();
        for operation in &preview.operations {
            *name_counts.entry(&operation.name).or_default() += 1;
        }
        let mut name_occurrences = IndexMap::<&str, usize>::new();
        let mut operations = IndexMap::new();
        for operation in &preview.operations {
            let changed = operation.change_hosts.len();
            let unchanged = operation.no_change_hosts.len();
            let occurrence = name_occurrences.entry(&operation.name).or_default();
            *occurrence += 1;
            let duplicates = name_counts.get(operation.name.as_str()).copied().unwrap_or(1);
            let display_name = if duplicates > 1 {
                format!("{} ({occurrence}/{duplicates})", operation.name)
            } else {
                operation.name.clone()
            };
            self.print_line(&operation_row(self.indicator_column, &display_name, &plan_outcome(changed, unchanged)));
            operations.insert(
                operation.id.clone(),
                OperationProgress {
                    name: display_name,
                    total: changed + unchanged,
                    completed: 0,
                    active_hosts: Default::default(),
                    outcome: OutcomeCounts::default(),
                    progress: None,
                    rendered: false,
                },
            );
        }
        if let Ok(mut state) = self.state.lock() {
            state.operations = operations;
        }
        self.print_line("");
    }

    fn operation_started(&self, operation_id: &OperationId, host: &str, _operation: &str) {
        if self.fallback.is_some() {
            return;
        }
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        let Some(operation) = state.operations.get_mut(operation_id) else {
            return;
        };
        operation.active_hosts.insert(host.to_owned());
        let message = format!(
            "{}/{} {} · {host} running",
            operation.completed,
            operation.total,
            plural(operation.total, "host", "hosts")
        );
        if operation.progress.is_none() {
            let progress = operation_progress();
            progress.set_prefix(operation_prefix(self.indicator_column, &operation.name));
            progress.set_message(message.clone());
            progress.enable_steady_tick(Duration::from_millis(80));
            operation.progress = Some(self.progress.add(progress));
        }
        if let Some(progress) = &operation.progress {
            progress.set_message(message);
        }
    }

    fn operation_output(&self, output: OperationOutput<'_>) {
        if let Some(fallback) = &self.fallback {
            fallback.operation_output(output);
            return;
        }
        let marker = match output.line.stream {
            OutputStream::Stdout => "│",
            OutputStream::Stderr => "!",
        };
        self.print_line(&style(format!("    {:<15} {marker} {}", output.host, output.line.line)).dim().to_string());
    }

    fn operation_result(&self, result: &HostOperationReport) {
        if let Some(fallback) = &self.fallback {
            fallback.operation_result(result);
            return;
        }
        let mut failure = None;
        {
            let Ok(mut state) = self.state.lock() else {
                return;
            };
            let Some(operation) = state.operations.get_mut(&result.operation_id) else {
                return;
            };
            operation.active_hosts.shift_remove(&result.host);
            operation.completed += 1;
            match result.status {
                HostOperationStatus::Success => operation.outcome.ran += 1,
                HostOperationStatus::NoChange => operation.outcome.unchanged += 1,
                HostOperationStatus::Failed => operation.outcome.failed += 1,
                HostOperationStatus::IgnoredFailure => operation.outcome.ignored += 1,
            }
            if matches!(result.status, HostOperationStatus::Failed | HostOperationStatus::IgnoredFailure) {
                let symbol = if result.status == HostOperationStatus::Failed { "✘" } else { "!" };
                failure = result.message.as_ref().map(|message| (message.clone(), symbol));
            }
            if let Some(progress) = &operation.progress {
                let message = operation.active_hosts.last().map_or_else(
                    || {
                        format!(
                            "{}/{} {}",
                            operation.completed,
                            operation.total,
                            plural(operation.total, "host", "hosts")
                        )
                    },
                    |host| {
                        format!(
                            "{}/{} {} · {host} running",
                            operation.completed,
                            operation.total,
                            plural(operation.total, "host", "hosts")
                        )
                    },
                );
                progress.set_message(message);
            }
        }
        if let Some((message, symbol)) = failure {
            self.print_status(&format!("    {:<12} {message}", result.host), symbol);
        }
        self.finish_operation(&result.operation_id);
    }

    fn deploy_finished(&self, summary: &DeploySummary) {
        if let Some(fallback) = &self.fallback {
            fallback.deploy_finished(summary);
        }
    }
}

#[cfg(test)]
mod tests;
