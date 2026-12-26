//! The bound parameters of a statement, numbered in order of first appearance (E6-4.2). Each
//! binding returns the position of its parameter; the dialect writes its placeholder (E6-4.2c,
//! E6-7.3).

use std::collections::BTreeMap;

use menura_contracts::types::common::{LogicalType, Parameter};
use menura_contracts::types::descriptions::{
    Binding, BoundParameter, CheckParameter, TextLogicalType,
};
use menura_model::expression::Expression;
use menura_representations::origin::Origin;
use serde_json::Value;

use crate::comparison_trace::{ComparisonTrace, FilterBindings};

/// A value bound once and referenced wherever it appears: the query time zone, the reference
/// date and time, an attribute, or a slot of a check.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum SharedValue {
    /// The query `time_zone` (E6-5.2, E6-7.6), or the `time_zone` slot of a check (CHK-7.3).
    TimeZone,
    /// The `period_from` slot of a summary check or build query (CHK-7.4).
    PeriodFrom,
    /// The `period_to` slot of a summary check or build query (CHK-7.4).
    PeriodTo,
    /// The reference date, the value of `CURRENT_DATE` (E0F-2.3).
    ReferenceDate,
    /// The reference time as an instant, read by `CURRENT_TIME` and `CURRENT_TIMESTAMP`.
    ReferenceInstant,
    /// `USER_ATTRIBUTE('name')`.
    Attribute(String),
}

/// The query element a node comes from: its JSON Pointer and, for an element of a text such as
/// the SQL of the SQL form, whose elements all share the pointer `/sql`, its line and column in
/// that text.
type Element = (String, Option<(usize, usize)>);

/// One literal occurrence of the query: the query element a node comes from, and the position
/// of the literal among the literals of that node, from 0. Every copy of a query element in the
/// plan, in another branch or node, has the same occurrences (E6-4.2).
type Occurrence = (Element, usize);

/// The parameters of a statement being written.
#[derive(Debug, Default)]
pub(crate) struct Parameters {
    bound: Vec<Parameter>,
    slots: Vec<BoundParameter>,
    shared: BTreeMap<SharedValue, u64>,
    occurrences: BTreeMap<Occurrence, u64>,
    node_element: Option<Element>,
    node_literals: usize,
    trace: ComparisonTrace,
}

impl Parameters {
    /// Binds a new parameter and returns its position.
    fn bind_new(&mut self, logical_type: LogicalType, value: Value) -> u64 {
        let position = self.next_position();
        self.bound
            .push(Parameter::new(position, logical_type, value));
        self.used(position)
    }

    /// The position of `shared`, bound to `logical_type` and `value` at its first
    /// appearance and reused afterwards.
    pub(crate) fn bind_shared(
        &mut self,
        shared: SharedValue,
        logical_type: LogicalType,
        value: Value,
    ) -> u64 {
        if let Some(position) = self.shared.get(&shared).copied() {
            return self.used(position);
        }
        self.shared.insert(shared, self.next_position());
        self.bind_new(logical_type, value)
    }

    /// The position of the slot `binding`, a `text` value the pipeline binds at run time
    /// (CHK-7.1, CHK-7.2): a new position at its first appearance, reused afterwards.
    pub(crate) fn bind_slot(&mut self, binding: Binding) -> u64 {
        let shared = match binding {
            Binding::TimeZone => SharedValue::TimeZone,
            Binding::PeriodFrom => SharedValue::PeriodFrom,
            Binding::PeriodTo | _ => SharedValue::PeriodTo,
        };
        if let Some(position) = self.shared.get(&shared).copied() {
            return self.used(position);
        }
        let position = self.next_position();
        self.shared.insert(shared, position);
        self.slots.push(BoundParameter::new(
            position,
            TextLogicalType::new(),
            binding,
        ));
        self.used(position)
    }

    /// Starts the literals of a node that comes from `origin`: the next literal bound with
    /// [`Parameters::bind`] is its first.
    pub(crate) fn start_node(&mut self, origin: &Origin) {
        self.node_element = match origin {
            Origin::Query(location) => Some((
                location.pointer().to_owned(),
                location
                    .position()
                    .map(|position| (position.line(), position.column())),
            )),
            Origin::Model(_) => None,
        };
        self.node_literals = 0;
    }

    /// The position of the next query literal of the current node, of
    /// `logical_type` and `value`: the parameter of the same occurrence when an earlier node
    /// bound it to the same value, a new parameter otherwise (E6-4.2).
    pub(crate) fn bind(&mut self, logical_type: LogicalType, value: Value) -> u64 {
        let ordinal = self.node_literals;
        self.node_literals = self.node_literals.saturating_add(1);
        let Some(element) = self.node_element.clone() else {
            return self.bind_new(logical_type, value);
        };
        let occurrence = (element, ordinal);
        if let Some(position) = self.occurrences.get(&occurrence).copied() {
            let same = self.bound.iter().any(|parameter| {
                parameter.position == position
                    && parameter.logical_type == logical_type
                    && parameter.value == value
            });
            if same {
                return self.used(position);
            }
        }
        self.occurrences.insert(occurrence, self.next_position());
        self.bind_new(logical_type, value)
    }

    /// Starts recording what each comparison of `predicate`, the predicate of a `Filter` from
    /// the query element `origin`, binds (PLN-9.3).
    pub(crate) fn start_trace(&mut self, origin: &Origin, predicate: &Expression) {
        if let Origin::Query(location) = origin {
            self.trace.start(location, predicate);
        }
    }

    /// Ends the recording started by [`Parameters::start_trace`].
    pub(crate) fn finish_trace(&mut self) {
        self.trace.finish();
    }

    /// Notes that `expression` is being written; returns what to pass to
    /// [`Parameters::leave_expression`].
    pub(crate) fn enter_expression(&mut self, expression: &Expression) -> bool {
        self.trace.enter(expression)
    }

    /// Notes that the expression whose [`Parameters::enter_expression`] returned `comparison`
    /// is written.
    pub(crate) fn leave_expression(&mut self, comparison: bool) {
        self.trace.leave(comparison);
    }

    /// Notes that the SQL writes a literal (E6-4.11).
    pub(crate) fn note_inlined(&mut self) {
        self.trace.note_inlined();
    }

    /// What the comparisons of each recorded query-filter predicate bind, in the order
    /// written (PLN-9.3).
    pub(crate) fn take_filter_bindings(&mut self) -> Vec<FilterBindings> {
        self.trace.take_finished()
    }

    /// The parameters with a value, by position. A query binds no slot.
    pub(crate) fn into_list(self) -> Vec<Parameter> {
        self.bound
    }

    /// Every parameter of an integrity check, fixed values and slots, by position (CHK-7.1).
    pub(crate) fn into_check_list(self) -> Vec<CheckParameter> {
        let mut parameters: Vec<CheckParameter> = self
            .bound
            .into_iter()
            .map(CheckParameter::Fixed)
            .chain(self.slots.into_iter().map(CheckParameter::Bound))
            .collect();
        parameters.sort_by_key(|parameter| match parameter {
            CheckParameter::Fixed(fixed) => fixed.position,
            CheckParameter::Bound(slot) => slot.position,
            _ => u64::MAX,
        });
        parameters
    }

    /// `position`, noted as read by the expression being written.
    fn used(&mut self, position: u64) -> u64 {
        self.trace.note_position(position);
        position
    }

    fn next_position(&self) -> u64 {
        u64::try_from(self.bound.len().saturating_add(self.slots.len()))
            .map_or(u64::MAX, |count| count.saturating_add(1))
    }
}
