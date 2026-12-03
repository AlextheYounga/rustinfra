use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use console::measure_text_width;
use indicatif::{InMemoryTerm, ProgressDrawTarget};

use super::ComposeReporter;
use crate::connectors::{OutputLine, OutputStream};
use crate::operations::{
    DeployPhase, DeployPreview, DeployReporter, DeploySummary, HostOperationReport, HostOperationStatus, OperationId,
    OperationOutput, OperationPreview,
};

#[derive(Clone, Default)]
struct SharedWriter(Arc<Mutex<Vec<u8>>>);

impl SharedWriter {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

impl Write for SharedWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().map_err(|_| io::Error::other("output lock poisoned"))?.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn animated_reporter_rolls_host_results_into_operation_rows() {
    let terminal = InMemoryTerm::new(30, 140);
    let writer = SharedWriter::default();
    let reporter =
        ComposeReporter::animated_with_writer(ProgressDrawTarget::term_like(Box::new(terminal)), writer.clone());
    let operation_id = OperationId::new("files");
    let preview = DeployPreview {
        operations: vec![OperationPreview {
            id: operation_id.clone(),
            name: "files.file".to_owned(),
            change_hosts: vec!["web-01".to_owned()],
            no_change_hosts: vec!["web-02".to_owned()],
        }],
    };
    let success = HostOperationReport {
        operation_id: operation_id.clone(),
        operation: "files.file".to_owned(),
        host: "web-01".to_owned(),
        status: HostOperationStatus::Success,
        message: None,
    };
    let failure = HostOperationReport {
        operation_id: operation_id.clone(),
        operation: "files.file".to_owned(),
        host: "web-02".to_owned(),
        status: HostOperationStatus::Failed,
        message: Some("permission denied".to_owned()),
    };

    reporter.deploy_started(2);
    reporter.phase_started(DeployPhase::Plan, 2);
    reporter.phase_finished(DeployPhase::Plan);
    reporter.proposed_changes(&preview);
    reporter.phase_started(DeployPhase::Apply, 2);
    reporter.operation_started(&operation_id, "web-01", "files.file");
    let output_line = OutputLine { stream: OutputStream::Stdout, line: "created".to_owned() };
    reporter.operation_output(OperationOutput {
        operation_id: &operation_id,
        host: "web-01",
        operation: "files.file",
        line: &output_line,
    });
    reporter.operation_result(&success);
    reporter.operation_started(&operation_id, "web-02", "files.file");
    reporter.operation_result(&failure);
    reporter.phase_finished(DeployPhase::Apply);
    reporter.deploy_finished(&DeploySummary::from_reports(&preview, &[success, failure]));

    let output = writer.text();
    let plan = output.lines().find(|line| line.starts_with("Plan ")).unwrap();
    let failed_host = output.lines().find(|line| line.contains("permission denied")).unwrap();
    let operation = output.lines().find(|line| line.contains("files.file") && line.ends_with('✘')).unwrap();
    let apply = output.lines().find(|line| line.starts_with("Apply ")).unwrap();
    assert_eq!(measure_text_width(plan), 80);
    assert_eq!(measure_text_width(operation), 80);
    assert_eq!(measure_text_width(apply), 80);
    assert!(output.contains("Deploy 2 hosts"));
    assert!(output.contains("files.file"));
    assert!(output.contains("1 to run · 1 unchanged"));
    assert!(output.contains("web-01          │ created"));
    assert!(failed_host.contains("web-02          ! permission denied"));
    assert!(!output.contains("OPERATION"));
    assert!(!output.contains("web-01       files.file"));
}

#[test]
fn concurrent_operations_keep_live_output_under_the_owning_operation() {
    let terminal = InMemoryTerm::new(30, 100);
    let reporter = ComposeReporter::animated_with_writer(
        ProgressDrawTarget::term_like(Box::new(terminal.clone())),
        SharedWriter::default(),
    );
    let first_id = OperationId::new("packages");
    let second_id = OperationId::new("service");
    let preview = DeployPreview {
        operations: vec![
            OperationPreview {
                id: first_id.clone(),
                name: "Install packages".to_owned(),
                change_hosts: vec!["web-01".to_owned()],
                no_change_hosts: Vec::new(),
            },
            OperationPreview {
                id: second_id.clone(),
                name: "Restart service".to_owned(),
                change_hosts: vec!["web-02".to_owned()],
                no_change_hosts: Vec::new(),
            },
        ],
    };

    reporter.proposed_changes(&preview);
    reporter.phase_started(DeployPhase::Apply, 2);
    reporter.operation_started(&first_id, "web-01", "Install packages");
    let first_line = OutputLine { stream: OutputStream::Stdout, line: "package output".to_owned() };
    reporter.operation_output(OperationOutput {
        operation_id: &first_id,
        host: "web-01",
        operation: "Install packages",
        line: &first_line,
    });
    reporter.operation_started(&second_id, "web-02", "Restart service");
    let second_line = OutputLine { stream: OutputStream::Stdout, line: "service output".to_owned() };
    reporter.operation_output(OperationOutput {
        operation_id: &second_id,
        host: "web-02",
        operation: "Restart service",
        line: &second_line,
    });
    {
        let state = reporter.state.lock().unwrap();
        for operation in state.operations.values() {
            operation.progress.as_ref().unwrap().tick();
            operation.log_progress.as_ref().unwrap().tick();
        }
    }

    let screen = terminal.contents();
    let first_operation = screen.find("Install packages").unwrap();
    let first_output = screen.find("package output").unwrap();
    let second_operation = screen.find("Restart service").unwrap();
    let second_output = screen.find("service output").unwrap();
    assert!(first_operation < first_output);
    assert!(first_output < second_operation);
    assert!(second_operation < second_output);
}

#[test]
fn plan_numbers_duplicate_names_and_keeps_outcomes_aligned_in_narrow_terminals() {
    let terminal = InMemoryTerm::new(20, 60);
    let writer = SharedWriter::default();
    let reporter = ComposeReporter::animated_with_writer_at_width(
        ProgressDrawTarget::term_like(Box::new(terminal)),
        writer.clone(),
        60,
    );
    let name = "Apply a particularly long UFW firewall configuration";
    let preview = DeployPreview {
        operations: vec![
            OperationPreview {
                id: OperationId::new("ufw-1"),
                name: name.to_owned(),
                change_hosts: vec!["web-01".to_owned()],
                no_change_hosts: Vec::new(),
            },
            OperationPreview {
                id: OperationId::new("ufw-2"),
                name: name.to_owned(),
                change_hosts: Vec::new(),
                no_change_hosts: vec!["web-01".to_owned()],
            },
        ],
    };

    reporter.proposed_changes(&preview);

    let output = writer.text();
    let first = output.lines().find(|line| line.contains("(1/2)")).unwrap();
    let second = output.lines().find(|line| line.contains("(2/2)")).unwrap();
    assert!(first.contains('…'));
    assert!(first.ends_with("will run"));
    assert!(second.ends_with("unchanged"));
    assert_eq!(measure_text_width(first), measure_text_width(second));
}
