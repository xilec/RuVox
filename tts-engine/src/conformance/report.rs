//! Failure reports: one per guarantee, one block per failed scenario.

use std::fmt::Write;

/// The width a wrapped observation line aims for.
const WRAP: usize = 78;

/// One scenario that broke the rule it was checking.
#[derive(Debug, Clone)]
pub struct ScenarioFailure {
    /// Scenario name as it appears in the report.
    pub name: &'static str,
    /// What the engine did.
    pub observed: String,
    /// What the contract requires.
    pub expected: &'static str,
    /// The usual cause of this failure.
    pub hint: &'static str,
}

/// Why one scenario failed.
#[derive(Debug, Clone)]
pub(crate) struct Failure {
    pub observed: String,
    pub expected: &'static str,
    pub hint: &'static str,
}

impl Failure {
    pub(crate) fn new(
        observed: impl Into<String>,
        expected: &'static str,
        hint: &'static str,
    ) -> Self {
        Self {
            observed: observed.into(),
            expected,
            hint,
        }
    }
}

/// The failed scenarios of one guarantee.
#[derive(Debug)]
pub struct Report {
    guarantee: &'static str,
    title: &'static str,
    scenarios: usize,
    failures: Vec<ScenarioFailure>,
}

impl Report {
    /// Starts a report for one guarantee.
    pub(crate) fn new(guarantee: &'static str, title: &'static str) -> Self {
        Self {
            guarantee,
            title,
            scenarios: 0,
            failures: Vec::new(),
        }
    }

    /// Records the result of one scenario.
    pub(crate) fn scenario(&mut self, name: &'static str, check: Result<(), Failure>) {
        self.scenarios += 1;
        if let Err(failure) = check {
            self.failures.push(ScenarioFailure {
                name,
                observed: failure.observed,
                expected: failure.expected,
                hint: failure.hint,
            });
        }
    }

    /// Ends the report; `Err` when any scenario failed.
    pub(crate) fn finish(self) -> Result<(), Report> {
        if self.failures.is_empty() {
            Ok(())
        } else {
            Err(self)
        }
    }

    /// The guarantee id, for example `G5`.
    pub fn guarantee(&self) -> &'static str {
        self.guarantee
    }

    /// Number of scenarios the rule ran.
    pub fn scenario_count(&self) -> usize {
        self.scenarios
    }

    /// Number of scenarios that failed.
    pub fn failure_count(&self) -> usize {
        self.failures.len()
    }

    /// Renders the report for the test panic that follows.
    ///
    /// ```text
    /// [G5] cancellation — 1 of 3 scenarios failed
    ///
    ///   scenario "mid-stream"
    ///      observed: 4 sink calls arrived after the token was cancelled
    ///      expected: no call after the cancel
    ///      hint: poll CancelToken between chunks
    /// ```
    pub fn render(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "[{}] {} — {} of {} scenarios failed",
            self.guarantee,
            self.title,
            self.failures.len(),
            self.scenarios
        );
        for failure in &self.failures {
            let _ = writeln!(out);
            let _ = writeln!(out, "  scenario {:?}", failure.name);
            push_field(&mut out, "observed", &failure.observed);
            push_field(&mut out, "expected", failure.expected);
            push_field(&mut out, "hint", failure.hint);
        }
        out.trim_end().to_string()
    }
}

/// Writes one labelled, wrapped report field.
fn push_field(out: &mut String, label: &str, value: &str) {
    let wrapped = wrap(value, WRAP);
    let mut lines = wrapped.lines();
    if let Some(first) = lines.next() {
        let _ = writeln!(out, "     {label}: {first}");
    }
    let indent = " ".repeat(5 + label.len() + 2);
    for line in lines {
        let _ = writeln!(out, "{indent}{line}");
    }
}

/// Greeds words into lines no longer than `width` characters.
fn wrap(text: &str, width: usize) -> String {
    let mut out = String::new();
    let mut line = 0usize;
    for word in text.split_whitespace() {
        let length = word.chars().count();
        if line == 0 {
            out.push_str(word);
            line = length;
        } else if line + 1 + length <= width {
            out.push(' ');
            out.push_str(word);
            line += 1 + length;
        } else {
            out.push('\n');
            out.push_str(word);
            line = length;
        }
    }
    out
}
