use indicatif::{ProgressBar, ProgressDrawTarget, ProgressStyle};

pub(super) fn phase_progress(total: usize) -> ProgressBar {
    ProgressBar::with_draw_target(Some(total as u64), ProgressDrawTarget::hidden())
        .with_style(spinner_style("{prefix:.bold} {pos}/{len} {wide_msg} {spinner:.cyan}"))
}

pub(super) fn plan_progress() -> ProgressBar {
    ProgressBar::with_draw_target(None, ProgressDrawTarget::hidden())
        .with_style(spinner_style("{prefix:.bold} {wide_msg} {spinner:.cyan}"))
}

pub(super) fn operation_progress() -> ProgressBar {
    ProgressBar::with_draw_target(None, ProgressDrawTarget::hidden())
        .with_style(spinner_style("{prefix:.bold} {wide_msg:>} {spinner:.cyan}"))
}

pub(super) fn message_style() -> ProgressStyle {
    ProgressStyle::with_template("{msg}").unwrap_or_else(|_| ProgressStyle::default_spinner())
}

fn spinner_style(template: &str) -> ProgressStyle {
    ProgressStyle::with_template(template)
        .unwrap_or_else(|_| ProgressStyle::default_spinner())
        .tick_strings(&["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"])
}
