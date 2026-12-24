//! Typed errors of the conformance runner, each with the rule it enforces and the file involved.

use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::case::RuleId;

/// A failure of the runner, carrying the rule of `spec/08-conformance-suite.md` it enforces and
/// the file or folder where it happened.
#[derive(Debug)]
pub struct RunnerError {
    /// What went wrong.
    pub kind: RunnerErrorKind,
    /// The file or folder involved.
    pub path: PathBuf,
}

/// The kinds of runner failure.
#[derive(Debug)]
pub enum RunnerErrorKind {
    /// A file or folder of the layout cannot be read (CS-1).
    Unreadable(io::Error),
    /// The requested area has no folder under `cases/` (CS-4.1).
    UnknownArea(String),
    /// A case or fixture file is not valid YAML or JSON of the expected shape (CS-1, CS-2).
    Malformed(String),
    /// The case file name differs from its `id` (CS-1).
    IdMismatch(String),
    /// The case lists no rule ID (CS-2.1).
    NoRules,
    /// An `outcome: plan` case has no `rows` (CS-2.2).
    PlanWithoutRows,
    /// The outcome requires a security context and the case names none (CS-2).
    MissingSecurityContext,
    /// An `error` or `runtime_error` case gives no expected code (CS-2).
    MissingErrorCode,
    /// The `DuckDB` database cannot be prepared (CS-4.2).
    #[cfg(feature = "duckdb")]
    Database(duckdb::Error),
    /// An entry of `ossie/expected-failures.yaml` names no vendored case (OSS-2.4).
    UnknownExpectedFailure(String),
    /// The `fixed_in` of an entry of `ossie/expected-failures.yaml` is not a `MAJOR.MINOR.PATCH`
    /// version, such as the range `1.x` (OSS-2.4).
    FixedInNotAVersion {
        /// The key of the entry.
        case: String,
        /// Its `fixed_in`.
        fixed_in: String,
    },
    /// The `fixed_in` of an entry of `ossie/expected-failures.yaml` has no row in roadmap
    /// section 7.1 or 7.2 (OSS-2.4).
    FixedInWithoutRoadmapRow {
        /// The key of the entry.
        case: String,
        /// Its `fixed_in`.
        fixed_in: String,
    },
    /// `ossie/runner-context.json` is not the security context of CS-4.5.
    InvalidRunnerContext(String),
    /// `ossie/portability-outcomes.yaml` is out of step with the manifest of the portability
    /// ladder, or expects an outcome it may not (OSS-2.7b).
    PortabilityOutcomes(String),
    /// The `asserts` member of a case breaks CS-2.6e, or is missing once it is required
    /// (CS-2.6h).
    Asserts(AssertsProblem),
    /// A case names an `oracle` without `outcome: plan`, so it has no rows to compare (CS-4.8).
    DifferentialWithoutPlan,
    /// The reviewed file of divergences classifies the same case twice (CS-4.8).
    RepeatedDivergence(String),
    /// An entry of the reviewed file of divergences names no differential case (CS-4.8).
    UnknownDivergence(String),
    /// An output expectation or `compile_options` is given with an outcome that does not allow
    /// it (CS-2.11 to CS-2.15, CS-2.17, CS-2.18).
    ExpectationNotAllowed {
        /// The member of the case, such as `lineage`.
        member: &'static str,
        /// The rule that restricts it.
        rule: &'static str,
    },
    /// A `describe` or `integrity_checks` case names no golden `document` (CS-2.15).
    MissingDocument,
    /// A case named for regeneration has no case file under `cases/` (CS-2.10a).
    UnknownCase(String),
    /// A golden file cannot be written while regenerating it (CS-2.10a).
    Unwritable(io::Error),
    /// The `ClickHouse` server cannot be reached or does not run as E6-7.10 requires.
    ClickhouseServer(String),
    /// A capture of `conformance/compat/` is not as the capture writes it (CS-6.1).
    MalformedCapture(String),
    /// `conformance/compat/changes.yaml` is not a list of intended changes (CS-6.4).
    MalformedChanges(String),
}

/// What is wrong with the `asserts` member of a case (CS-2.6e).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssertsProblem {
    /// The case has no `asserts` member, and the gate of CS-2.6h has passed.
    Missing,
    /// A key of `asserts` is not a rule ID of `rules`.
    KeyNotInRules(RuleId),
    /// A rule ID of `rules` has no key in `asserts`.
    RuleWithoutKey(RuleId),
    /// The entry of a rule has an empty `checks`.
    EmptyChecks(RuleId),
    /// The entry of a rule checks a member the case does not have.
    AbsentMember {
        /// The rule of the entry.
        rule: RuleId,
        /// The member, as a case writes it.
        member: &'static str,
    },
    /// The entry of a rule has an empty `note`.
    EmptyNote(RuleId),
    /// The `note` of a rule's entry has more than 200 characters.
    NoteTooLong(RuleId),
}

impl fmt::Display for AssertsProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => formatter.write_str("the case has no `asserts` member"),
            Self::KeyNotInRules(rule) => write!(formatter, "key `{rule}` is not in `rules`"),
            Self::RuleWithoutKey(rule) => {
                write!(formatter, "rule `{rule}` of `rules` has no entry")
            }
            Self::EmptyChecks(rule) => write!(formatter, "the `checks` of `{rule}` is empty"),
            Self::AbsentMember { rule, member } => write!(
                formatter,
                "the `checks` of `{rule}` lists `{member}`, which the case does not have"
            ),
            Self::EmptyNote(rule) => write!(formatter, "the `note` of `{rule}` is empty"),
            Self::NoteTooLong(rule) => {
                write!(
                    formatter,
                    "the `note` of `{rule}` has more than 200 characters"
                )
            }
        }
    }
}

impl RunnerErrorKind {
    /// The rule of `spec/08-conformance-suite.md` this failure enforces.
    #[must_use]
    pub fn rule(&self) -> &'static str {
        match self {
            Self::Unreadable(_) | Self::Malformed(_) | Self::IdMismatch(_) => "CS-1",
            Self::UnknownArea(_) => "CS-4.1",
            Self::NoRules => "CS-2.1",
            Self::PlanWithoutRows => "CS-2.2",
            Self::MissingSecurityContext | Self::MissingErrorCode => "CS-2",
            #[cfg(feature = "duckdb")]
            Self::Database(_) => "CS-4.2",
            Self::UnknownExpectedFailure(_)
            | Self::FixedInNotAVersion { .. }
            | Self::FixedInWithoutRoadmapRow { .. } => "OSS-2.4",
            Self::InvalidRunnerContext(_) => "CS-4.5",
            Self::PortabilityOutcomes(_) => "OSS-2.7b",
            Self::Asserts(_) => "CS-2.6e",
            Self::DifferentialWithoutPlan
            | Self::RepeatedDivergence(_)
            | Self::UnknownDivergence(_) => "CS-4.8",
            Self::ExpectationNotAllowed { rule, .. } => rule,
            Self::MissingDocument => "CS-2.15",
            Self::UnknownCase(_) | Self::Unwritable(_) => "CS-2.10a",
            Self::ClickhouseServer(_) => "E6-7.10",
            Self::MalformedCapture(_) => "CS-6.1",
            Self::MalformedChanges(_) => "CS-6.4",
        }
    }
}

impl RunnerError {
    /// Builds an error of the given kind for a path.
    #[must_use]
    pub fn new(kind: RunnerErrorKind, path: impl Into<PathBuf>) -> Self {
        Self {
            kind,
            path: path.into(),
        }
    }
}

impl fmt::Display for RunnerErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(error) => write!(formatter, "cannot be read: {error}"),
            Self::UnknownArea(area) => write!(formatter, "area `{area}` has no cases folder"),
            Self::Malformed(message) => write!(formatter, "malformed: {message}"),
            Self::IdMismatch(id) => write!(formatter, "file name differs from case id `{id}`"),
            Self::NoRules => formatter.write_str("`rules` lists no rule ID"),
            Self::PlanWithoutRows => formatter.write_str("`outcome: plan` requires `rows`"),
            Self::MissingSecurityContext => {
                formatter.write_str("this outcome requires `security_context`")
            }
            Self::MissingErrorCode => formatter.write_str("this outcome requires `error`"),
            #[cfg(feature = "duckdb")]
            Self::Database(error) => write!(formatter, "database preparation failed: {error}"),
            Self::UnknownExpectedFailure(_)
            | Self::FixedInNotAVersion { .. }
            | Self::FixedInWithoutRoadmapRow { .. }
            | Self::InvalidRunnerContext(_)
            | Self::PortabilityOutcomes(_) => self.fmt_ossie(formatter),
            Self::Asserts(problem) => write!(formatter, "`asserts`: {problem}"),
            Self::DifferentialWithoutPlan => {
                formatter.write_str("`oracle` requires `outcome: plan`")
            }
            Self::RepeatedDivergence(case) => {
                write!(formatter, "case `{case}` is classified twice")
            }
            Self::UnknownDivergence(case) => {
                write!(formatter, "entry `{case}` names no differential case")
            }
            Self::ExpectationNotAllowed { member, .. } => {
                write!(formatter, "this outcome does not allow `{member}`")
            }
            Self::MissingDocument => formatter.write_str("this outcome requires `document`"),
            Self::UnknownCase(case) => write!(formatter, "no case file for case `{case}`"),
            Self::Unwritable(error) => write!(formatter, "cannot be written: {error}"),
            Self::ClickhouseServer(message) => {
                write!(formatter, "the ClickHouse server: {message}")
            }
            Self::MalformedCapture(message) => write!(formatter, "malformed capture: {message}"),
            Self::MalformedChanges(message) => {
                write!(formatter, "malformed intended changes: {message}")
            }
        }
    }
}

impl RunnerErrorKind {
    /// The message of an error in the layout of the Apache Ossie suites (OSS-2.4, OSS-2.7b,
    /// CS-4.5).
    fn fmt_ossie(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownExpectedFailure(case) => {
                write!(formatter, "entry `{case}` names no vendored case")
            }
            Self::FixedInNotAVersion { case, fixed_in } => write!(
                formatter,
                "entry `{case}` has `fixed_in` `{fixed_in}`, which is not a MAJOR.MINOR.PATCH version"
            ),
            Self::FixedInWithoutRoadmapRow { case, fixed_in } => write!(
                formatter,
                "entry `{case}` has `fixed_in` `{fixed_in}`, which has no row in spec/07-roadmap.md"
            ),
            Self::InvalidRunnerContext(message) => {
                write!(formatter, "invalid runner security context: {message}")
            }
            Self::PortabilityOutcomes(message) => {
                write!(formatter, "portability outcomes: {message}")
            }
            // `fmt` routes only the kinds above here.
            _ => Ok(()),
        }
    }
}

impl fmt::Display for RunnerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}: {}: {}",
            self.kind.rule(),
            self.path.display(),
            self.kind
        )
    }
}

impl std::error::Error for RunnerError {}
