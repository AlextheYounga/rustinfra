use indicatif::{ProgressBar, ProgressDrawTarget};

use super::ComposeReporter;
use super::layout::operation_row;
use super::progress::message_style;
use crate::operations::{OperationId, OperationOutput};

impl ComposeReporter {
    pub(super) fn render_operation_groups(&self) {
        let groups = {
            let Ok(mut state) = self.state.lock() else {
                return;
            };
            state
                .operations
                .values_mut()
                .map(|operation| {
                    (
                        operation.progress.take(),
                        operation.log_progress.take(),
                        operation.name.clone(),
                        operation.outcome,
                        operation.total,
                        operation.logs.rendered_lines(),
                    )
                })
                .collect::<Vec<_>>()
        };
        for (progress, log_progress, name, outcome, total, logs) in groups {
            if let Some(progress) = progress {
                self.finish_progress(&progress);
            }
            if let Some(progress) = log_progress {
                self.finish_progress(&progress);
            }
            self.print_status(
                &operation_row(self.indicator_column, &name, &outcome.operation_summary(total)),
                outcome.symbol(),
            );
            for line in logs {
                self.print_line(&line);
            }
        }
    }

    pub(super) fn finish_operation(&self, operation_id: &OperationId) {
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
            (operation.progress.clone(), operation.name.clone(), operation.outcome, operation.total)
        };
        if let Some(progress) = finished.0 {
            progress.disable_steady_tick();
            progress.set_style(message_style());
            let outcome = finished.2.operation_summary(finished.3);
            progress.set_message(
                self.status_line(&operation_row(self.indicator_column, &finished.1, &outcome), finished.2.symbol()),
            );
        }
    }

    pub(super) fn push_operation_log(&self, output: OperationOutput<'_>) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        let Some(operation) = state.operations.get_mut(output.operation_id) else {
            return;
        };
        operation.logs.push(self.indicator_column, output);
        let rendered = operation.logs.rendered();
        if let Some(progress) = &operation.log_progress {
            progress.set_message(rendered);
        } else if let Some(operation_progress) = &operation.progress {
            let progress =
                ProgressBar::with_draw_target(None, ProgressDrawTarget::hidden()).with_style(message_style());
            progress.set_message(rendered);
            operation.log_progress = Some(self.progress.insert_after(operation_progress, progress));
        }
    }
}
