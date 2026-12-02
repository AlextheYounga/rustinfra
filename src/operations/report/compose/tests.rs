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
    assert_eq!(measure_text_width(failed_host), 80);
    assert_eq!(measure_text_width(operation), 80);
    assert_eq!(measure_text_width(apply), 80);
    assert!(output.contains("Deploy 2 hosts"));
    assert!(output.contains("files.file           1 change · 1 unchanged"));
    assert!(output.contains("web-01       | created"));
    assert!(!output.contains("OPERATION"));
    assert!(!output.contains("web-01       files.file"));
}
