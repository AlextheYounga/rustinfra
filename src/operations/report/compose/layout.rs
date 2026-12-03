use console::{measure_text_width, truncate_str};

const MAX_OPERATION_NAME_WIDTH: usize = 48;
const MIN_OPERATION_NAME_WIDTH: usize = 12;
const OPERATION_INDENT_WIDTH: usize = 2;
const OUTCOME_GAP_WIDTH: usize = 2;
const INDICATOR_WIDTH: usize = 2;

pub(super) fn operation_prefix(column: usize, name: &str) -> String {
    let width = preferred_name_width(column);
    format!("  {:<width$}", fit_name(name, width))
}

pub(super) fn operation_row(column: usize, name: &str, outcome: &str) -> String {
    let outcome_width = measure_text_width(outcome);
    let available = column.saturating_sub(INDICATOR_WIDTH);
    let name_width = preferred_name_width(column)
        .min(available.saturating_sub(OPERATION_INDENT_WIDTH + OUTCOME_GAP_WIDTH + outcome_width));
    let name = fit_name(name, name_width);
    let used = OPERATION_INDENT_WIDTH + name_width + outcome_width;
    let gap = available.saturating_sub(used).max(1);
    format!("  {name:<name_width$}{}{outcome}", " ".repeat(gap))
}

pub(super) fn plan_outcome(to_run: usize, unchanged: usize) -> String {
    match (to_run, unchanged) {
        (0, 1) => "unchanged".to_owned(),
        (0, count) => format!("{count} unchanged"),
        (1, 0) => "will run".to_owned(),
        (count, 0) => format!("{count} to run"),
        (runs, unchanged) => format!("{runs} to run · {unchanged} unchanged"),
    }
}

pub(super) fn plural(count: usize, singular: &'static str, plural: &'static str) -> &'static str {
    if count == 1 { singular } else { plural }
}

pub(super) fn plural_u64(count: u64, singular: &'static str, plural: &'static str) -> &'static str {
    if count == 1 { singular } else { plural }
}

fn preferred_name_width(column: usize) -> usize {
    column.saturating_sub(32).clamp(MIN_OPERATION_NAME_WIDTH, MAX_OPERATION_NAME_WIDTH)
}

fn fit_name(name: &str, width: usize) -> String {
    if measure_text_width(name) <= width {
        return name.to_owned();
    }
    let Some((base, ending)) = name.rsplit_once(" (") else {
        return truncate_str(name, width, "…").into_owned();
    };
    if !ending.ends_with(')') {
        return truncate_str(name, width, "…").into_owned();
    }
    let suffix = format!(" ({ending}");
    let base_width = width.saturating_sub(measure_text_width(&suffix));
    format!("{}{suffix}", truncate_str(base, base_width, "…"))
}

#[cfg(test)]
mod tests {
    use console::measure_text_width;

    use super::{operation_prefix, operation_row};

    #[test]
    fn narrow_rows_preserve_duplicate_suffix_and_outcome_alignment() {
        let first = operation_row(60, "A very long repeated firewall configuration operation (1/6)", "will run");
        let second = operation_row(60, "Short operation", "unchanged");

        assert!(first.contains("… (1/6)"));
        let first_start = first.find("will run").unwrap();
        let second_start = second.find("unchanged").unwrap();
        let first_outcome_end = measure_text_width(&first[..first_start]) + measure_text_width("will run");
        let second_outcome_end = measure_text_width(&second[..second_start]) + measure_text_width("unchanged");
        assert_eq!(first_outcome_end, second_outcome_end);
        assert!(
            operation_prefix(60, "A very long repeated firewall configuration operation (2/6)").contains("… (2/6)")
        );
    }
}
