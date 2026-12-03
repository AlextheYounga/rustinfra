use std::collections::VecDeque;

use console::{style, truncate_str};

use crate::connectors::OutputStream;
use crate::operations::OperationOutput;

const VISIBLE_LINES: usize = 10;

#[derive(Default)]
pub(super) struct OperationLogs {
    hidden: usize,
    lines: VecDeque<String>,
}

impl OperationLogs {
    pub(super) fn push(&mut self, width: usize, output: OperationOutput<'_>) {
        if self.lines.len() == VISIBLE_LINES {
            self.lines.pop_front();
            self.hidden += 1;
        }
        let marker = match output.line.stream {
            OutputStream::Stdout => "│",
            OutputStream::Stderr => "!",
        };
        let line = format!("    {:<15} {marker} {}", output.host, output.line.line);
        self.lines.push_back(truncate_str(&line, width, "…").into_owned());
    }

    pub(super) fn rendered(&self) -> String {
        self.rendered_lines().join("\n")
    }

    pub(super) fn rendered_lines(&self) -> Vec<String> {
        let mut lines = Vec::with_capacity(self.lines.len() + usize::from(self.hidden > 0));
        if self.hidden > 0 {
            lines.push(dim(format!("    +{} earlier lines hidden", self.hidden)));
        }
        lines.extend(self.lines.iter().cloned().map(dim));
        lines
    }
}

fn dim(line: String) -> String {
    style(line).dim().to_string()
}

#[cfg(test)]
mod tests {
    use super::OperationLogs;
    use crate::connectors::{OutputLine, OutputStream};
    use crate::operations::{OperationId, OperationOutput};

    #[test]
    fn retains_the_latest_ten_lines_and_counts_hidden_lines() {
        let mut logs = OperationLogs::default();
        let operation_id = OperationId::new("packages");
        for number in 1..=12 {
            let line = OutputLine { stream: OutputStream::Stdout, line: format!("line {number}") };
            logs.push(
                80,
                OperationOutput {
                    operation_id: &operation_id,
                    host: "web-01",
                    operation: "Install packages",
                    line: &line,
                },
            );
        }

        let rendered = logs.rendered();
        assert_eq!(rendered.lines().count(), 11);
        assert!(rendered.starts_with("    +2 earlier lines hidden"));
        assert!(!rendered.contains("line 1\n"));
        assert!(!rendered.contains("line 2\n"));
        assert!(rendered.contains("line 3"));
        assert!(rendered.ends_with("line 12"));
    }
}
