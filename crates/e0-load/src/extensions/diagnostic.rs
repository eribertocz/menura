//! The diagnostics of the common extension rules (E0C-3), as data types only.

use std::fmt;

use crate::pointer::JsonPointer;
use crate::read::Location;

/// The code of an extension diagnostic: the common rules (E0C-3) and the codes each extension
/// chapter defines (E0C-2.5).
///
/// `E0C-03`, a wrong value type of an extension key, is raised by the validation of each
/// extension, not by the common rules. The order of the variants is the order of the codes, so
/// diagnostics of one node sort by code (E0-4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ExtensionCode {
    /// `E0C-01`: `data.version` is missing or not supported.
    Version,
    /// `E0C-02`: a key of `data` that no extension defines.
    UnknownKey,
    /// `E0C-03`: a wrong value type, or a value outside its set, of an extension key of ours.
    WrongValue,
    /// `E0C-04`: more than one entry of ours on the same object.
    SeveralEntries,
    /// `E0C-05`: an extension key on an object type it is not valid on.
    WrongObject,
    /// `E0C-06`: a member name repeated in an object inside `data` of an entry of ours.
    RepeatedMember,
    /// `E0C-10`: a `non_additive` declaration has another key (ADD-5.1.1).
    NonAdditiveKey,
    /// `E0C-11`: an additivity declaration lacks `type`, or a `semi_additive` one lacks a
    /// required key (ADD-5.1.1).
    MissingAdditivityKey,
    /// `E0C-12`: an additivity option that does not match the kind of `over` (ADD-5.1.5).
    AdditivityTimeKind,
    /// `E0C-13`: `max_carry_forward` or `on_stale` without `missing: carry_forward`, or the
    /// other way round, or a `max_carry_forward` not greater than 0 (ADD-5.1.2, ADD-5.1.4).
    CarryForwardKeys,
    /// `E0C-14`: `selection` without `aggregation` `first` or `last`, or the other way round
    /// (ADD-5.1.4).
    SelectionPair,
    /// `E0C-15`: `over` is part of `entity` (ADD-5.1.3).
    OverInEntity,
    /// `E0C-16`: a field of `over` or `entity` that does not exist or is not reachable from
    /// the metric's home dataset (ADD-5.1.6).
    UnreachableAdditivityField,
    /// `E0C-17`: the population of an additivity declaration does not exist or does not match
    /// it (ADD-5.1.7).
    AdditivityPopulation,
    /// `E0C-20`: a population name repeated in the model (POP-4.3).
    DuplicatePopulation,
    /// `E0C-21`: a population lacks a key of its `mode`, or has a key of the other mode
    /// (POP-4.1).
    PopulationModeKeys,
    /// `E0C-22`: a population names a field its dataset does not have (POP-4.3).
    MissingPopulationField,
    /// `E0C-23`: a population `required_when` that is not a valid boolean expression over its
    /// dataset (POP-4.4).
    InvalidPopulationCondition,
    /// `E0C-24`: a population `valid_from`, `valid_to` or `period` field that is not of kind
    /// `date` or `timestamp` (POP-4.5).
    PopulationTimeKind,
    /// `E0C-30`: an aggregate function in a derived formula (DER-5.1.3).
    AggregateInFormula,
    /// `E0C-31`: a field reference in a derived formula (DER-5.1.3).
    FieldInFormula,
    /// `E0C-32`: `AGG(…)` names a metric that does not exist (DER-5.1.2).
    UnknownInput,
    /// `E0C-33`: a derived formula that refers to no metric (DER-5.1.2).
    NoInput,
    /// `E0C-34`: a dependency cycle between metrics (DER-5.1.4).
    DependencyCycle,
    /// `E0C-35`: a derived formula that divides without `on_division_by_zero` (DER-5.1.3).
    MissingDivisionRule,
    /// `E0C-36`: a derived, context or window metric with an `additivity` extension
    /// (DER-5.1.1, CTX-5.1.1, WIN-8.1.1).
    DerivedAdditivity,
    /// `E0C-37`: `AGG(…)` in a metric marked neither `derived`, `context` nor `window`
    /// (DER-5.1.2). The
    /// metric is unusable, reported as `W0G-01` (E0-4 table).
    AggregateOutsideDerived,
    /// `E0C-41`: `access` without `mode`, or with a `mode` outside SCY-3 (SCY-5.1.3).
    AccessMode,
    /// `E0C-42`: `mode: roles` with a missing or empty role list (SCY-5.1.3).
    AccessRoles,
    /// `E0C-43`: `roles` with a mode other than `roles`, or `fields` with `mode: internal`
    /// (SCY-5.1.3).
    AccessKeys,
    /// `E0C-44`: `mode: internal` on a dataset that is not a summary (SCY-5).
    InternalAccess,
    /// `E0C-45`: a row-policy name repeated in the model (SCY-5.1.5).
    DuplicatePolicy,
    /// `E0C-46`: a row-policy condition that is not a valid boolean expression over its
    /// dataset, or that reads an undeclared attribute (SCY-5.1.6).
    InvalidPolicyCondition,
    /// `E0C-47`: an undeclared role in `roles`, `exempt_roles` or `fields` (SCY-5.1.3,
    /// SCY-5.1.5).
    UndeclaredRole,
    /// `E0C-48`: a list attribute used outside `IN` / `NOT IN` (SCY-4.1, SCY-5.1.6).
    MisplacedListAttribute,
    /// `E0C-49`: `access.fields` names a missing field, or a role without access to the
    /// dataset (SCY-5.1.4).
    AccessFieldReference,
    /// `E0C-50`: a summary without `of`, or whose `of` names no dataset or a summary
    /// (SUM-6.1.1, SUM-6.1.2).
    SummaryBase,
    /// `E0C-51`: a summary `field` or `base` that does not exist, a summary field named by no
    /// dimension and no measure or by more than one, or a missing field reference in a
    /// `base_aggregate` (SUM-6.1.2).
    SummaryField,
    /// `E0C-52`: an invalid `base_aggregate` (SUM-2.1, SUM-6.1.3).
    InvalidBaseAggregate,
    /// `E0C-53`: a time dimension without `grain`, or a `grain` on a field that is not a time
    /// field (SUM-6.1.4).
    SummaryGrain,
    /// `E0C-54`: a `coverage_field` that is not a time dimension of the summary (SUM-6.1.2).
    CoverageField,
    /// `E0C-55`: a summary that declares `row_access`, or dataset metrics in the development
    /// format (SUM-6.1.6).
    SummaryPolicies,
    /// `E0C-56`: a summary without `access`, or with a valid mode other than `internal`
    /// (SUM-6.1.6).
    SummaryAccess,
    /// `E0C-57`: a summary field whose logical kind differs from its base (SUM-6.1.5).
    SummaryKind,
    /// `E0C-60`: a context `base` that names no model metric, an expression that is not
    /// `AGG(<base>)`, or a metric with both `context` and `derived` (CTX-5.1.3).
    ContextBase,
    /// `E0C-61`: a `time_dimension` that is not a time field reachable from the base
    /// (CTX-5.1.4).
    ContextTimeDimension,
    /// `E0C-62`: an `offset` that is not a positive integer (CTX-5.1.1).
    ContextOffset,
    /// `E0C-63`: a `remove` field that does not exist (CTX-5.1.3).
    RemovedFieldMissing,
    /// `E0C-64`: a context `base` that is itself a context metric, or reads one through
    /// derived metrics (CTX-5.1.3).
    NestedContext,
    /// `E0C-65`: a `period_to_date` `base` that is semi-additive, or reads a semi-additive
    /// metric through derived metrics (CTX-5.1.3).
    SemiAdditiveRunningTotal,
    /// `E0C-66`: a population `open_end` that is not a value of the type of its `valid_to` in
    /// its CON-4 form (VAL-1.5).
    InvalidOpenEnd,
    /// `E0C-67`: a `temporal.from_time` that names no field of the relationship's `from`
    /// dataset (VAL-2.2).
    MissingFromTime,
    /// `E0C-68`: a `temporal.population` that names no `validity` population of the
    /// relationship's `to` dataset (VAL-2.3).
    TemporalPopulation,
    /// `E0C-69`: the population's `entity` and the relationship's `to_columns` are not the
    /// same set of columns (VAL-2.4).
    TemporalEntityKeys,
    /// `E0C-70`: `from_time`, `valid_from` and `valid_to` are not all `date`, or not all
    /// `timestamp` with the same `with_time_zone` (VAL-2.5).
    TemporalKinds,
    /// `E0C-71`: a `from_time` field that reads `CURRENT_DATE`, `CURRENT_TIME` or
    /// `CURRENT_TIMESTAMP` (VAL-2.6).
    TemporalClock,
    /// `E0C-72`: under `valid_to_bound: exclusive`, a population `valid_from` and `valid_to`
    /// that are not both `date`, or not both `timestamp` with the same `with_time_zone`
    /// (VAL-1.5).
    ExclusiveRangeKinds,
    /// `E0C-73`: a temporal relationship whose `cardinality` is not `ManyToOne` (VAL-2.1,
    /// OSS-5.3; development-line format only).
    TemporalCardinality,
    /// `E0C-74`: a window `base` that names no model metric, an expression that is not
    /// `AGG(<base>)`, or a window metric that also has `derived` or `context` (WIN-8).
    WindowBase,
    /// `E0C-75`: a window `time_dimension` that is not a time field reachable from the base
    /// (WIN-2.2, WIN-8).
    WindowTimeDimension,
    /// `E0C-76`: a window `periods` given as a number that is not a positive integer
    /// (WIN-2.4, WIN-8.1.1).
    WindowPeriods,
    /// `E0C-77`: a window `base` that is a window or context metric, or reads one through
    /// derived metrics (WIN-3.4).
    NestedWindow,
    /// `E0C-78`: a window `base` that is semi-additive, or reads a semi-additive metric
    /// through derived metrics (WIN-3.3).
    SemiAdditiveWindow,
    /// `E0C-79`: an `id` that is a string not of the form of SID-2.2 (SID-6.1.1).
    InvalidId,
    /// `E0C-80`: an `id` equal, after ASCII lower-case mapping, to an id declared before it
    /// (SID-2.4, SID-6.1.2).
    DuplicateId,
    /// `E0C-81`: a `unit` member value not of the form of BIZ-3.1 (`currency`) or BIZ-3.2
    /// (`ucum`).
    InvalidUnit,
    /// `E0C-82`: a certification `date` that is a string but not a valid date (BIZ-3.5).
    InvalidCertificationDate,
    /// `E0C-83`: a member name of `translations` that is not a language tag of BIZ-3.4.
    InvalidLanguageTag,
    /// `E0C-84`: a `synonyms` list that repeats a string (BIZ-3.6).
    RepeatedSynonym,
    /// `E0C-85`: `unit` on a field or metric whose logical type is not `integer`, `decimal` or
    /// `float` (BIZ-3.3).
    NonNumericUnit,
    /// `W0C-01`: a `COMMON` entry whose `data` is not valid JSON; kept, not interpreted.
    NotJson,
    /// `W0C-02`: an entry under the former namespace `semantic_compiler`, read as ours until
    /// 1.0.0 (CON-0.5).
    FormerNamespace,
    /// `W0C-03`: a development-line entry of ours with the deprecated `vendor_name: COMMON`
    /// instead of `MENURA`, read as ours until 2.0.0 (MDL-2.6, CON-6.2).
    DeprecatedVendor,
    /// `W0C-40`: the model has no `security_context`; it declares no roles or attributes
    /// (SCY-2.1, SCY-5.1.7).
    NoSecurityContext,
    /// `W0C-41`: a dataset has no `access`; it is inaccessible (SCY-3.0, SCY-5.1.7).
    NoAccess,
    /// `W0C-42`: two datasets read the same `source` and are protected differently (SCY-3.1a,
    /// SCY-5.1.8).
    SharedSource,
}

impl ExtensionCode {
    /// The code as the specification writes it, such as `E0C-04`.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "a flat table with one arm per specification code; splitting it would need a fallback arm for codes that cannot occur"
    )]
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Version => "E0C-01",
            Self::UnknownKey => "E0C-02",
            Self::WrongValue => "E0C-03",
            Self::SeveralEntries => "E0C-04",
            Self::WrongObject => "E0C-05",
            Self::RepeatedMember => "E0C-06",
            Self::NonAdditiveKey => "E0C-10",
            Self::MissingAdditivityKey => "E0C-11",
            Self::AdditivityTimeKind => "E0C-12",
            Self::CarryForwardKeys => "E0C-13",
            Self::SelectionPair => "E0C-14",
            Self::OverInEntity => "E0C-15",
            Self::UnreachableAdditivityField => "E0C-16",
            Self::AdditivityPopulation => "E0C-17",
            Self::DuplicatePopulation => "E0C-20",
            Self::PopulationModeKeys => "E0C-21",
            Self::MissingPopulationField => "E0C-22",
            Self::InvalidPopulationCondition => "E0C-23",
            Self::PopulationTimeKind => "E0C-24",
            Self::AggregateInFormula => "E0C-30",
            Self::FieldInFormula => "E0C-31",
            Self::UnknownInput => "E0C-32",
            Self::NoInput => "E0C-33",
            Self::DependencyCycle => "E0C-34",
            Self::MissingDivisionRule => "E0C-35",
            Self::DerivedAdditivity => "E0C-36",
            Self::AggregateOutsideDerived => "E0C-37",
            Self::AccessMode => "E0C-41",
            Self::AccessRoles => "E0C-42",
            Self::AccessKeys => "E0C-43",
            Self::InternalAccess => "E0C-44",
            Self::DuplicatePolicy => "E0C-45",
            Self::InvalidPolicyCondition => "E0C-46",
            Self::UndeclaredRole => "E0C-47",
            Self::MisplacedListAttribute => "E0C-48",
            Self::AccessFieldReference => "E0C-49",
            Self::SummaryBase => "E0C-50",
            Self::SummaryField => "E0C-51",
            Self::InvalidBaseAggregate => "E0C-52",
            Self::SummaryGrain => "E0C-53",
            Self::CoverageField => "E0C-54",
            Self::SummaryPolicies => "E0C-55",
            Self::SummaryAccess => "E0C-56",
            Self::SummaryKind => "E0C-57",
            Self::ContextBase => "E0C-60",
            Self::ContextTimeDimension => "E0C-61",
            Self::ContextOffset => "E0C-62",
            Self::RemovedFieldMissing => "E0C-63",
            Self::NestedContext => "E0C-64",
            Self::SemiAdditiveRunningTotal => "E0C-65",
            Self::InvalidOpenEnd => "E0C-66",
            Self::MissingFromTime => "E0C-67",
            Self::TemporalPopulation => "E0C-68",
            Self::TemporalEntityKeys => "E0C-69",
            Self::TemporalKinds => "E0C-70",
            Self::TemporalClock => "E0C-71",
            Self::ExclusiveRangeKinds => "E0C-72",
            Self::TemporalCardinality => "E0C-73",
            Self::WindowBase => "E0C-74",
            Self::WindowTimeDimension => "E0C-75",
            Self::WindowPeriods => "E0C-76",
            Self::NestedWindow => "E0C-77",
            Self::SemiAdditiveWindow => "E0C-78",
            Self::InvalidId => "E0C-79",
            Self::DuplicateId => "E0C-80",
            Self::InvalidUnit => "E0C-81",
            Self::InvalidCertificationDate => "E0C-82",
            Self::InvalidLanguageTag => "E0C-83",
            Self::RepeatedSynonym => "E0C-84",
            Self::NonNumericUnit => "E0C-85",
            Self::NotJson => "W0C-01",
            Self::FormerNamespace => "W0C-02",
            Self::DeprecatedVendor => "W0C-03",
            Self::NoSecurityContext => "W0C-40",
            Self::NoAccess => "W0C-41",
            Self::SharedSource => "W0C-42",
        }
    }

    /// The load warning that `E0C-37` is reported as: the metric is unusable (E0-4 table).
    pub(crate) const UNUSABLE_WARNING: &'static str = "W0G-01";

    /// Whether the code is a load warning: `W0C-01`, `W0C-02`, `W0C-03`, `W0C-40`, `W0C-41`,
    /// `W0C-42`, and `E0C-37`, which
    /// makes its metric unusable. Every other code rejects the model (E0-4.1).
    #[must_use]
    pub(crate) fn is_warning(self) -> bool {
        matches!(
            self,
            Self::NotJson
                | Self::FormerNamespace
                | Self::DeprecatedVendor
                | Self::NoSecurityContext
                | Self::NoAccess
                | Self::SharedSource
                | Self::AggregateOutsideDerived
        )
    }

    /// The code the load reports: [`Self::UNUSABLE_WARNING`] for `E0C-37`, whose own code is
    /// then the query error of the metric (E0-4.1), and the code itself otherwise.
    #[must_use]
    pub(crate) fn load_code(self) -> &'static str {
        match self {
            Self::AggregateOutsideDerived => Self::UNUSABLE_WARNING,
            code => code.as_str(),
        }
    }
}

impl fmt::Display for ExtensionCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// One common extension diagnostic: its code, the node it is about and a description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExtensionDiagnostic {
    /// The specification code.
    pub code: ExtensionCode,
    /// The JSON Pointer of the node (E0B-3.6): the `data` member of the entry, or the entry
    /// itself for `E0C-04`. A problem inside `data` cannot be located deeper, because `data` is a
    /// JSON text.
    pub pointer: JsonPointer,
    /// Where that node starts in the document text.
    pub location: Location,
    /// What the problem is, in English, for diagnostics.
    pub message: String,
}

impl fmt::Display for ExtensionDiagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let load_code = self.code.load_code();
        if load_code == self.code.as_str() {
            write!(formatter, "{load_code}")?;
        } else {
            write!(formatter, "{load_code} ({})", self.code)?;
        }
        write!(
            formatter,
            " at `{}` (line {}, column {}): {}",
            self.pointer, self.location.line, self.location.column, self.message
        )
    }
}

impl std::error::Error for ExtensionDiagnostic {}
